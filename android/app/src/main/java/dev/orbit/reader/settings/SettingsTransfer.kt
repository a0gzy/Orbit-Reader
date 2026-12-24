package dev.orbit.reader.settings

import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Fetched
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Updates
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.stats.NBSP
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.text.DateFormat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** The settings taken along to another device, and new versions of the program. */
@Composable
internal fun MovePart(settings: Settings, cloud: Cloud, updates: Updates, connect: () -> Unit) = Column(Modifier.fillMaxWidth()) {
    Group("Перенос настроек") { SettingsTransfer(settings, cloud, connect) }
    Spacer(Modifier.height(34.dp))
    Group("Обновления") { UpdateControls(settings, updates) }
}

/**
 * Settings of the reader and the shelf saved to a file or to Dropbox, and loaded back on this or another device. `connect` leads to the
 * sign-in of Dropbox where there is a way to it. `before`: something on the same page may not have been written yet, it has to be in the file.
 */
@Composable
fun SettingsTransfer(settings: Settings, cloud: Cloud, connect: (() -> Unit)? = null, before: () -> Unit = {}) {
    val context = LocalContext.current
    val layers = LocalLayers.current
    var pending by remember { mutableStateOf<Settings.Exported?>(null) }
    var busy by remember { mutableStateOf(false) }
    fun written(): String {
        before()
        return settings.exportJson(listOf(Build.MANUFACTURER, Build.MODEL).filter { it.isNotBlank() }.distinct().joinToString(" "))
    }
    fun offer(text: String) {
        try {
            pending = settings.readExport(text)
        } catch (failure: IllegalArgumentException) {
            layers.say(failure.message ?: "Файл не подходит")
        }
    }

    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        try {
            context.contentResolver.openOutputStream(uri, "wt")?.use { it.write(written().toByteArray(Charsets.UTF_8)) }
            layers.say("Настройки сохранены в файл")
        } catch (failure: Exception) {
            layers.say("Не удалось сохранить: ${failure.message}")
        }
    }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val text = try {
            // Settings are small; anything big is not a settings file.
            context.contentResolver.openInputStream(uri)?.use { input -> String(input.readNBytesCompat(1_000_000), Charsets.UTF_8) }
        } catch (failure: Exception) {
            layers.say("Не удалось прочитать файл: ${failure.message}")
            null
        }
        if (text != null) offer(text)
    }

    Column {
        Way(Signs.PAPER, "Файл", "Шрифт, цвета, поля, кнопки, имена и вид полки", { save.launch("orbit-settings-${SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(Date())}.json") }) {
            open.launch(arrayOf("application/json", "text/*", "application/octet-stream"))
        }
        Between()
        if (cloud.signedIn) Way(Signs.CLOUD, "Dropbox", "То же самое, чтобы взять на другом устройстве", {
            busy = true
            cloud.saveSettings(written()) { error ->
                busy = false
                layers.say(if (error == null) "Настройки сохранены в Dropbox" else "Dropbox: $error")
            }
        }, enabled = !busy) {
            busy = true
            cloud.loadSettings { result ->
                busy = false
                result.onSuccess { text -> if (text == null) layers.say("В Dropbox ещё нет сохранённых настроек") else offer(text) }
                    .onFailure { layers.say("Dropbox: ${it.message ?: it}") }
            }
        } else Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
            Sign(Signs.CLOUD)
            Spacer(Modifier.width(14.dp))
            Words("Dropbox не${NBSP}подключён", sayLetters(16f), Modifier.weight(1f)) { quiet }
            if (connect != null) SoftButton("Подключить", action = connect)
        }
    }

    pending?.let { exported ->
        val saved = if (exported.saved > 0) DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(exported.saved)) else "неизвестно когда"
        Question("Загрузить настройки?", "Загрузить", {
            settings.applyExport(exported) { key -> File(key.removePrefix("file:")).exists() }
            pending = null
            layers.say("Настройки загружены")
        }, { pending = null }) {
            Words("Сохранены $saved, ${exported.device.ifBlank { "устройство не указано" }}.", sayLetters(16f, FontWeight.Medium))
            Spacer(Modifier.height(8.dp))
            Words("Нынешние настройки чтения и полки заменятся этими.", sayLetters(16f, FontWeight.Medium)) { quiet }
        }
    }
}

/** One place settings can be kept in: there and back. Where there is no room beside its words, the buttons take a line of their own. */
@Composable
private fun Way(sign: String, name: String, about: String, save: () -> Unit, enabled: Boolean = true, load: () -> Unit) = Thing(
    name, about, sign,
    {
        SoftButton("Загрузить", enabled = enabled, action = load)
        SoftButton("Сохранить", enabled = enabled, action = save)
    },
)

/** A thing with a quiet line about it and its buttons at the right, or under it. */
@Composable
private fun Thing(name: String, about: String?, sign: String?, buttons: @Composable RowScope.() -> Unit) = BoxWithConstraints(Modifier.fillMaxWidth()) {
    val beside = maxWidth / LocalDensity.current.fontScale >= 560.dp
    Column {
        Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (sign != null) {
                Sign(sign)
                Spacer(Modifier.width(14.dp))
            }
            Column(Modifier.weight(1f)) {
                Words(name, sayLetters(16f))
                if (about != null) Words(about, sayLetters(14f, FontWeight.Medium), Modifier.padding(top = 1.dp)) { quiet }
            }
            if (beside) Row(Modifier.padding(start = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically, buttons)
        }
        if (!beside) Row(Modifier.padding(top = 4.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically, buttons)
    }
}

/** A thin line between two things. */
@Composable
private fun Between() = Spacer(Modifier.fillMaxWidth().padding(vertical = 6.dp).height(1.dp).ground(RectangleShape) { if (eink) text else quiet.copy(alpha = 0.16f) })

/** At most `limit` bytes of the stream (readNBytes needs API 33). */
private fun InputStream.readNBytesCompat(limit: Int): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(8192)
    while (out.size() < limit) {
        val read = read(buffer, 0, minOf(buffer.size, limit - out.size()))
        if (read < 0) break
        out.write(buffer, 0, read)
    }
    return out.toByteArray()
}

/** Looking for new versions at the start and now, how far one is that was found, and the page with all of them. */
@Composable
private fun UpdateControls(settings: Settings, updates: Updates) {
    val latest = updates.latest
    Column {
        Toggle("Проверять обновления", settings.checkUpdates, hint = "На GitHub, при запуске, до двух раз в день") { settings.checkUpdates = it }
        Between()
        val file = updates.fetched
        val (version, about) = versionTold(updates.version, latest?.version, updates.status, file)
        Thing(version, about, null) {
            // What comes then is asked and shown in one dialog, see UpdateDialog.
            if (latest != null) LampButton(when (file) { null -> "Обновить"; is Fetched.Coming -> "Показать"; is Fetched.Ready -> "Установить"; is Fetched.Failed -> "Ещё раз" }, high = 44.dp, large = false) {
                if (file is Fetched.Failed) updates.update()
                updates.offer()
            }
            // A newer version that was found does not take away the way to look again.
            if (file !is Fetched.Coming) SoftButton(if (updates.checking) "Проверяем…" else if (latest == null) "Проверить сейчас" else "Проверить", enabled = !updates.checking) {
                updates.check(manual = true)
            }
            PlainButton("Все версии", colour = { quiet }) { updates.open(null) }
        }
    }
}
