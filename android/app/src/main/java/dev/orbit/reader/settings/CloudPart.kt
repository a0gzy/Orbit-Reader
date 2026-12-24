package dev.orbit.reader.settings

import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.dropboxBeginLogin
import dev.orbit.reader.core.dropboxFinishLogin
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.stats.NBSP
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Dropbox: signing in, how the exchange goes, what is exchanged. On a wide screen the words stand beside the picture, elsewhere under it. */
@Composable
internal fun CloudPart(cloud: Cloud, library: OrbitLibrary) {
    val entry = rememberEntry(cloud)
    val devices = rememberDevices(library, cloud.shelfVersion)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val beside = maxWidth >= 620.dp
        val wide = if (beside) (maxWidth - GAP) / 2 else maxWidth
        val picture: @Composable () -> Unit = { CloudOrbit(cloud, devices, wide, if (beside) 252.dp else 196.dp) }
        val words: @Composable () -> Unit = {
            when {
                // The code may be asked for anew while the old sign-in is still there, but no longer good.
                entry.pending -> CodeWords(entry, beside)
                cloud.signedIn -> SignedInWords(cloud, entry, beside)
                else -> SignInWords(entry, beside)
            }
        }
        if (beside) Row(horizontalArrangement = Arrangement.spacedBy(GAP)) {
            Column(Modifier.weight(1f)) { words() }
            Column(Modifier.weight(1f)) {
                picture()
                Spacer(Modifier.height(14.dp))
                JournalLines(cloud)
            }
        } else Column {
            picture()
            Spacer(Modifier.height(8.dp))
            words()
            if (!entry.pending) Journal(cloud)
        }
    }
}

private val GAP = 40.dp

/** What the picture is about, in the serif, and what goes with it. */
@Composable
private fun Hero(title: String, about: String, beside: Boolean, content: @Composable ColumnScope.() -> Unit) {
    val side = if (beside) TextAlign.Start else TextAlign.Center
    Column(Modifier.fillMaxWidth(), horizontalAlignment = if (beside) Alignment.Start else Alignment.CenterHorizontally) {
        // Under the large heading of a wide screen a second one in the same light would be too much.
        Words(title, titleLetters(if (beside) 27f else 25f), align = side, maxLines = 3) { if (beside) text else this.title }
        Words(about, sayLetters(15f, FontWeight.Medium), Modifier.padding(top = 5.dp, bottom = 18.dp), align = side, maxLines = 4) { quiet }
        content()
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SignedInWords(cloud: Cloud, entry: Entry, beside: Boolean) {
    var leaving by remember { mutableStateOf(false) }
    val wrong = exchangeWrong(cloud.failed, cloud.status)
    val title = if (cloud.refused) "Dropbox просит войти заново" else if (cloud.syncing) "Идёт обмен…" else cloud.status ?: "Подключён"
    val why = when {
        !wrong || cloud.refused || cloud.syncing -> null
        // The journal knows more, but not of a round nobody asked for: there it is still at something older.
        cloud.failed -> cloud.log.firstOrNull()?.let { journalLine(it).second }
        cloud.autoSync -> "Программа попробует ещё раз сама"
        else -> null
    }
    Hero(title, why ?: "Папка ${cloud.root}", beside) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (cloud.refused) LampButton("Войти заново", high = 48.dp, large = false) { entry.begin() }
            else LampButton("Синхронизировать", high = 48.dp, large = false, enabled = !cloud.syncing) { cloud.syncNow() }
            PlainButton("Выйти", colour = { quiet }) { leaving = true }
        }
        Trouble(entry.error)
        Spacer(Modifier.height(if (beside) 18.dp else 24.dp))
        Toggle("Синхронизировать автоматически", cloud.autoSync, hint = "Когда открываете и закрываете книгу и${NBSP}когда${NBSP}гаснет${NBSP}экран") { cloud.setAuto(it) }
        Spacer(Modifier.height(6.dp))
        Toggle("Moon+ Reader", cloud.moonSync, hint = "Место в книге общее и с ним") { cloud.setMoon(it) }
    }
    if (leaving) Question("Выйти из Dropbox?", "Выйти", {
        leaving = false
        cloud.signOut()
    }, { leaving = false }) {
        Words("Книги, места и закладки на этом устройстве останутся. Чтобы войти снова, понадобится код со страницы Dropbox.", sayLetters(16f, FontWeight.Medium))
    }
}

/** A line of the journal: its time, and what happened. */
internal fun journalLine(line: String): Pair<String, String> =
    line.replace(" %", "$NBSP%").split(" · ", limit = 2).let { if (it.size == 2) it[0] to it[1] else "" to it[0] }

/** What happened in the last rounds, the newest first; the rest behind a press. */
@Composable
private fun JournalLines(cloud: Cloud) {
    var open by remember { mutableStateOf(false) }
    if (cloud.log.isEmpty()) return
    Heading("Журнал", Modifier.padding(bottom = 8.dp))
    for (line in cloud.log.take(3)) JournalRow(line, 2)
    if (cloud.log.size > 3) PlainButton("Весь журнал", Modifier.offset(x = (-14).dp), colour = { quiet }) { open = true }
    if (open) JournalDrawer(cloud) { open = false }
}

@Composable
private fun JournalRow(line: String, most: Int = Int.MAX_VALUE) {
    val (time, words) = journalLine(line)
    Row(Modifier.padding(vertical = 4.dp)) {
        Words(time, sayLetters(14.5f, FontWeight.Medium), Modifier.width(54.dp), maxLines = 1, softWrap = false) { quiet }
        Words(words, sayLetters(14.5f, FontWeight.Medium), Modifier.weight(1f), maxLines = most)
    }
}

/** The same behind a line that can be pressed; also without Dropbox, as it tells why the sign-in was lost. */
@Composable
private fun Journal(cloud: Cloud) {
    var open by remember { mutableStateOf(false) }
    if (cloud.log.isEmpty()) return
    Spacer(Modifier.height(18.dp))
    Doorway("Журнал", cloud.log.first(), lines = 1) { open = true }
    if (open) JournalDrawer(cloud) { open = false }
}

@Composable
private fun JournalDrawer(cloud: Cloud, close: () -> Unit) = Drawer("Журнал", close) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(bottom = 24.dp)) { for (line in cloud.log) JournalRow(line) }
}

/** A line that opens something more. */
@Composable
internal fun Doorway(title: String, about: String?, modifier: Modifier = Modifier, lines: Int = 2, open: () -> Unit) {
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).clickable(role = Role.Button, onClick = open).heightIn(min = 56.dp).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Words(title, sayLetters(16f))
            if (about != null) Words(about, sayLetters(14f, FontWeight.Medium), Modifier.padding(top = 1.dp), maxLines = lines) { quiet }
        }
        Sign(Signs.AFTER, Modifier.padding(start = 10.dp), size = 20.dp)
    }
}

/**
 * Signing in goes in two steps: a page of Dropbox tells a code, and the code is put in here. What was typed outlives the way through the browser
 * and a rotation.
 */
@Stable
private class Entry(
    private val cloud: Cloud, private val context: Context, private val scope: CoroutineScope,
    key: MutableState<String>, folder: MutableState<String>, server: MutableState<String>, private val verifier: MutableState<String?>, typed: MutableState<String>,
) {
    var appKey by key
    var root by folder
    var test by server
    var code by typed
    var error by mutableStateOf<String?>(null)
        private set
    var busy by mutableStateOf(false)
        private set
    /** The page of Dropbox was opened, its code is awaited. */
    val pending: Boolean get() = verifier.value != null

    fun begin() {
        cloud.configure(appKey, root, test)
        error = null
        scope.launch {
            val start = withContext(Dispatchers.IO) { runCatching { dropboxBeginLogin(cloud.config()) } }
            start.onSuccess {
                verifier.value = it.verifier
                try {
                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(it.url)))
                } catch (failure: Exception) {
                    error = "Не открылся браузер: ${failure.message}"
                }
            }.onFailure { error = it.message ?: it.toString() }
        }
    }

    fun finish() {
        val pending = verifier.value ?: return
        busy = true
        error = null
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { dropboxFinishLogin(cloud.config(), pending, code.trim()) } }
            busy = false
            // The Keystore may refuse to keep it: said here, and not a crash.
            result.mapCatching { token -> cloud.signedIn(token) }.onSuccess {
                leave()
                cloud.syncNow()
            }.onFailure { error = it.message ?: it.toString() }
        }
    }

    fun paste() {
        val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clip.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()?.trim()?.let { code = it }
    }

    fun leave() {
        verifier.value = null
        code = ""
        error = null
    }
}

@Composable
private fun rememberEntry(cloud: Cloud): Entry {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val key = rememberSaveable { mutableStateOf(cloud.appKey) }
    val folder = rememberSaveable { mutableStateOf(cloud.root) }
    val server = rememberSaveable { mutableStateOf(cloud.testServer) }
    val verifier = rememberSaveable { mutableStateOf<String?>(null) }
    val code = rememberSaveable { mutableStateOf("") }
    return remember(cloud, context, scope) { Entry(cloud, context, scope, key, folder, server, verifier, code) }
}

@Composable
private fun SignInWords(entry: Entry, beside: Boolean) {
    // Without a key of the app nobody can sign in: then its field has to be seen.
    var details by rememberSaveable { mutableStateOf(entry.appKey.isBlank()) }
    Hero("Одна книга на всех устройствах", "Книги, места, закладки и статистика${NBSP}– общие с компьютером, а место в книге${NBSP}– и с Moon+", beside) {
        LampButton("Войти в Dropbox", high = 50.dp, enabled = entry.appKey.isNotBlank(), large = false) { entry.begin() }
        Trouble(entry.error)
        Spacer(Modifier.height(10.dp))
        if (!details) PlainButton("Папка и ключ", if (beside) Modifier.offset(x = (-14).dp) else Modifier, sign = Signs.FOLDER, colour = { quiet }) { details = true }
        Opening(details) {
            Column(Modifier.widthIn(max = 460.dp).padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Field(entry.root, { entry.root = it }, label = "Папка книг в Dropbox")
                Field(entry.appKey, { entry.appKey = it }, label = "Ключ приложения", about = "Тот же, что на компьютере")
                if (BuildConfig.DEBUG) Field(entry.test, { entry.test = it }, label = "Тестовый сервер", hint = "http://127.0.0.1:8787", about = "Пусто${NBSP}– настоящий Dropbox")
            }
        }
    }
}

@Composable
private fun CodeWords(entry: Entry, beside: Boolean) {
    Hero("Код со страницы Dropbox", "Разрешите доступ на открывшейся странице и вставьте сюда код с неё", beside) {
        Column(Modifier.widthIn(max = 460.dp)) {
            Field(entry.code, { entry.code = it }, hint = "Код", after = { PlainButton("Вставить") { entry.paste() } })
            Trouble(entry.error)
            Row(Modifier.fillMaxWidth().padding(top = 14.dp), if (beside) Arrangement.Start else Arrangement.Center, Alignment.CenterVertically) {
                LampButton(if (entry.busy) "Входим…" else "Готово", high = 48.dp, large = false, enabled = entry.code.isNotBlank() && !entry.busy) { entry.finish() }
                PlainButton("Отмена", colour = { quiet }) { entry.leave() }
            }
        }
    }
}

@Composable
private fun Trouble(words: String?) {
    if (words != null) Words(words, sayLetters(14.5f, FontWeight.Medium), Modifier.padding(top = 12.dp)) { wrong }
}
