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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ShortCode
import dev.orbit.reader.core.dropboxBeginLogin
import dev.orbit.reader.core.dropboxFinishLogin
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.CloudState
import dev.orbit.reader.data.Line
import dev.orbit.reader.data.Went
import dev.orbit.reader.data.clock
import dev.orbit.reader.data.lineTold
import dev.orbit.reader.data.named
import dev.orbit.reader.data.told
import dev.orbit.reader.data.wentTold
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.NBSP
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The clouds: signing in, how the exchange goes, what is exchanged. On a wide screen the words stand beside the picture, elsewhere under it. */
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
                // A code may be asked for anew while the old sign-in is still there, but no longer good.
                cloud.google.busy || cloud.google.code != null || cloud.google.error != null -> GoogleWords(cloud, beside)
                entry.pending -> CodeWords(entry, beside)
                cloud.signedIn -> SignedInWords(cloud, entry, beside)
                else -> SignInWords(cloud, entry, beside)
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

/** Signs in to a cloud, for the first time or anew. */
private fun Entry.into(cloud: Cloud, kind: CloudKind) = if (kind == CloudKind.DROPBOX) begin() else cloud.google.begin()

/** What one cloud is known by: the folder of the books in Dropbox, the address of the account at Google. */
private fun aboutOf(cloud: Cloud, kind: CloudKind): String =
    if (kind == CloudKind.DROPBOX) t("app.cloud.folder", "folder" to cloud.root) else cloud.googleAccount.ifEmpty { t("app.cloud.drive.folder") }

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SignedInWords(cloud: Cloud, entry: Entry, beside: Boolean) {
    var leaving by remember { mutableStateOf<CloudKind?>(null) }
    var opened by remember { mutableStateOf<CloudKind?>(null) }
    var joining by remember { mutableStateOf<CloudKind?>(null) }
    val connected = cloud.connected
    val one = connected.singleOrNull()
    val worst = cloud.worst
    val wrong = exchangeWrong(cloud.failed, cloud.went)
    val title = when {
        worst?.refused == true && !(cloud.syncing && !cloud.refused) -> t("cloud.refused", *named(worst.kind))
        cloud.syncing -> t("cloud.busy")
        else -> cloud.status ?: if (one != null) t("cloud.journal.in", *named(one.kind)) else t("app.cloud.both.in")
    }
    val why = when {
        !wrong || worst?.refused == true || cloud.syncing -> null
        // The journal knows more. Without a network there is no more to know.
        cloud.failed && worst?.went?.how == Went.How.Part -> cloud.log.firstOrNull()?.let { journalLine(it).second }
        cloud.autoSync -> t("app.cloud.again")
        else -> null
    }
    Hero(title, why ?: if (one != null) aboutOf(cloud, one.kind) else t("app.cloud.both"), beside) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (worst != null && worst.refused) LampButton(t("app.cloud.sign.again"), high = 48.dp, large = false) { entry.into(cloud, worst.kind) }
            else LampButton(t("app.cloud.now"), high = 48.dp, large = false, enabled = !cloud.syncing) { cloud.syncNow() }
            if (one != null) PlainButton(t("app.cloud.out"), colour = { quiet }) { leaving = one.kind }
        }
        Trouble(entry.error)
        Spacer(Modifier.height(if (beside) 18.dp else 24.dp))
        Toggle(t("app.cloud.auto"), cloud.autoSync, hint = t("app.cloud.auto.hint")) { cloud.setAuto(it) }
        if (connected.any { it.kind == CloudKind.DROPBOX }) {
            Spacer(Modifier.height(6.dp))
            Toggle("Moon+ Reader", cloud.moonSync, hint = t("app.cloud.moon.hint")) { cloud.setMoon(it) }
        }
        if (one == null) for (account in connected) {
            Spacer(Modifier.height(6.dp))
            Doorway(t("app.cloud.name", *named(account.kind)), accountTold(account, cloud.syncing), lines = 1) { opened = account.kind }
        }
        // One is enough. Whoever has both sees the same places in both.
        cloud.offered.firstOrNull { !it.signedIn }?.let { other ->
            Spacer(Modifier.height(6.dp))
            Doorway(t("app.cloud.name", *named(other.kind)), t("app.cloud.join"), lines = 1) { joining = other.kind }
        }
        if (one?.kind == CloudKind.DRIVE) Hint(t("app.cloud.drive.how"), Modifier.padding(top = 10.dp))
    }
    opened?.let { kind ->
        Drawer(t("app.cloud.name", *named(kind)), { opened = null }) {
            Column(Modifier.padding(horizontal = 24.dp).padding(bottom = 24.dp)) {
                Words(aboutOf(cloud, kind), sayLetters(16f))
                Words(accountTold(cloud.account(kind), cloud.syncing), sayLetters(15f, FontWeight.Medium), Modifier.padding(top = 4.dp)) { quiet }
                if (kind == CloudKind.DRIVE) Hint(t("app.cloud.drive.how"), Modifier.padding(top = 14.dp))
                FlowRow(Modifier.padding(top = 18.dp), horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (cloud.account(kind).refused) LampButton(t("app.cloud.sign.again"), high = 48.dp, large = false) {
                        opened = null
                        entry.into(cloud, kind)
                    }
                    PlainButton(t("app.cloud.out"), if (cloud.account(kind).refused) Modifier else Modifier.offset(x = (-14).dp), colour = { quiet }) {
                        opened = null
                        leaving = kind
                    }
                }
            }
        }
    }
    joining?.let { kind ->
        val first = connected.firstOrNull()?.kind ?: kind
        Question(t("app.cloud.join.ask", *named(kind)), t("app.cloud.join.yes"), {
            joining = null
            entry.into(cloud, kind)
        }, { joining = null }) { Words(t("app.cloud.join.what", *named(first)), sayLetters(16f, FontWeight.Medium)) }
    }
    leaving?.let { kind ->
        Question(t("app.cloud.out.ask", *named(kind)), t("app.cloud.out"), {
            leaving = null
            cloud.signOut(kind)
        }, { leaving = null }) { Words(t("app.cloud.out.what"), sayLetters(16f, FontWeight.Medium)) }
    }
}

/** How the last round with one of two clouds went. */
internal fun accountTold(account: CloudState, syncing: Boolean): String = when {
    account.refused -> t("cloud.refused", *named(account.kind))
    syncing -> t("cloud.busy")
    else -> account.went?.let { wentTold(it, account.kind) } ?: t("cloud.never")
}

/**
 * Signing in to Google: the code as large as it goes, because it is typed on another device mostly, and the page for it. Google is asked by itself
 * whether that is done.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun GoogleWords(cloud: Cloud, beside: Boolean) {
    val context = LocalContext.current
    val short = cloud.google.code
    val trouble = cloud.google.error
    val title = if (trouble != null) t("app.cloud.google.trouble") else if (short == null) t("app.cloud.google.wait") else t("app.cloud.google.code")
    Hero(title, trouble ?: if (short == null) t("app.cloud.google.wait.what") else t("app.cloud.google.how", "page" to pageOf(short)), beside) {
        if (short != null) CodeFigures(short.code)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (trouble != null) LampButton(t("app.cloud.google.again"), high = 48.dp, large = false) { cloud.google.begin() }
            else LampButton(t("app.cloud.google.open"), high = 48.dp, large = false, enabled = short != null) { if (short != null) toPage(context, short) }
            PlainButton(t("app.cloud.cancel"), colour = { quiet }) { cloud.google.stop() }
        }
        if (short != null) Hint(t("app.cloud.google.then"), Modifier.padding(top = 16.dp))
    }
}

/** "google.com/device": as short as it can be typed. */
internal fun pageOf(short: ShortCode): String = short.page.substringAfter("://").removePrefix("www.").trimEnd('/')

/** Letters that are read aloud and typed elsewhere: one line, in the largest size that has room. */
@Composable
private fun CodeFigures(code: String) = BoxWithConstraints(Modifier.fillMaxWidth().padding(bottom = 18.dp)) {
    val measurer = rememberTextMeasurer(4)
    val room = with(LocalDensity.current) { maxWidth.roundToPx() }
    val size = remember(code, room, measurer) { CODE_LETTERS.firstOrNull { measurer.measure(code, figureLetters(it), softWrap = false).size.width <= room } ?: CODE_LETTERS.last() }
    // Read letter by letter: as a word nobody could type it.
    Words(code, figureLetters(size), Modifier.fillMaxWidth().semantics { contentDescription = code.toList().joinToString(" ") }, align = TextAlign.Start, maxLines = 1, softWrap = false) { title }
}

private val CODE_LETTERS = listOf(52f, 46f, 40f, 34f, 28f, 23f)

/** The page of Google in the browser; the code goes along, ready to be pasted there. */
private fun toPage(context: Context, short: ShortCode) {
    val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    clip.setPrimaryClip(android.content.ClipData.newPlainText("Orbit Reader", short.code))
    // Without a browser the page is opened on another device: that is what the code is for.
    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(short.page))) }
}

/** A line of the journal: its time, and what happened. The sign of the percent never stands alone at the beginning of a line. */
internal fun journalLine(line: Line): Pair<String, String> = clock(line.at) to line.words.replace(" %", "$NBSP%")

/** What happened in the last rounds, the newest first; the rest behind a press. */
@Composable
private fun JournalLines(cloud: Cloud) {
    var open by remember { mutableStateOf(false) }
    if (cloud.log.isEmpty()) return
    Heading(t("app.cloud.journal"), Modifier.padding(bottom = 8.dp))
    for (line in cloud.log.take(3)) JournalRow(line, 2)
    if (cloud.log.size > 3) PlainButton(t("app.cloud.journal.all"), Modifier.offset(x = (-14).dp), colour = { quiet }) { open = true }
    if (open) JournalDrawer(cloud) { open = false }
}

@Composable
private fun JournalRow(line: Line, most: Int = Int.MAX_VALUE) {
    val (time, words) = journalLine(line)
    Row(Modifier.padding(vertical = 4.dp)) {
        Words(time, sayLetters(14.5f, FontWeight.Medium), Modifier.width(54.dp), maxLines = 1, softWrap = false) { quiet }
        Words(words, sayLetters(14.5f, FontWeight.Medium), Modifier.weight(1f), maxLines = most)
    }
}

/** The same behind a line that can be pressed; also without a cloud, as it tells why the sign-in was lost. */
@Composable
private fun Journal(cloud: Cloud) {
    var open by remember { mutableStateOf(false) }
    if (cloud.log.isEmpty()) return
    Spacer(Modifier.height(18.dp))
    Doorway(t("app.cloud.journal"), lineTold(cloud.log.first()), lines = 1) { open = true }
    if (open) JournalDrawer(cloud) { open = false }
}

@Composable
private fun JournalDrawer(cloud: Cloud, close: () -> Unit) = Drawer(t("app.cloud.journal"), close) {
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
 * Signing in to Dropbox goes in two steps: its page tells a code, and the code is put in here. What was typed outlives the way through the browser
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
                    error = t("app.cloud.no.browser")
                }
            }.onFailure { error = told(it) }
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
            result.mapCatching { token -> cloud.enter(CloudKind.DROPBOX, token) }.onSuccess { leave() }.onFailure { error = told(it) }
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

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SignInWords(cloud: Cloud, entry: Entry, beside: Boolean) {
    // Without a key of the app nobody can sign in: then its field has to be seen.
    var details by rememberSaveable { mutableStateOf(entry.appKey.isBlank()) }
    Hero(t("app.cloud.none"), t("app.cloud.none.what"), beside) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            for (account in cloud.offered) {
                LampButton(t("app.cloud.sign.in", *named(account.kind)), high = 50.dp, enabled = account.kind != CloudKind.DROPBOX || entry.appKey.isNotBlank(), large = false) {
                    // The stand-in of a debug build is one for both.
                    cloud.configure(entry.appKey, entry.root, entry.test)
                    entry.into(cloud, account.kind)
                }
            }
        }
        if (cloud.offered.size > 1) Hint(t("app.cloud.none.either"), Modifier.padding(top = 12.dp))
        Trouble(entry.error)
        Spacer(Modifier.height(10.dp))
        if (!details) PlainButton(t("app.cloud.details"), if (beside) Modifier.offset(x = (-14).dp) else Modifier, sign = Signs.FOLDER, colour = { quiet }) { details = true }
        Opening(details) {
            Column(Modifier.widthIn(max = 460.dp).padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Field(entry.root, { entry.root = it }, label = t("app.cloud.details.folder"))
                Field(entry.appKey, { entry.appKey = it }, label = t("app.cloud.details.key"), about = t("app.cloud.details.key.about"))
                if (BuildConfig.DEBUG) Field(entry.test, { entry.test = it }, label = "Test server", hint = "http://127.0.0.1:8787", about = "Empty: the real clouds")
            }
        }
    }
}

@Composable
private fun CodeWords(entry: Entry, beside: Boolean) {
    Hero(t("app.cloud.code"), t("app.cloud.code.how"), beside) {
        Column(Modifier.widthIn(max = 460.dp)) {
            Field(entry.code, { entry.code = it }, hint = t("app.cloud.code.hint"), after = { PlainButton(t("app.cloud.code.paste")) { entry.paste() } })
            Trouble(entry.error)
            Row(Modifier.fillMaxWidth().padding(top = 14.dp), if (beside) Arrangement.Start else Arrangement.Center, Alignment.CenterVertically) {
                LampButton(if (entry.busy) t("app.cloud.code.busy") else t("app.cloud.code.done"), high = 48.dp, large = false, enabled = entry.code.isNotBlank() && !entry.busy) { entry.finish() }
                PlainButton(t("app.cloud.cancel"), colour = { quiet }) { entry.leave() }
            }
        }
    }
}

@Composable
private fun Trouble(words: String?) {
    if (words != null) Words(words, sayLetters(14.5f, FontWeight.Medium), Modifier.padding(top = 12.dp)) { wrong }
}
