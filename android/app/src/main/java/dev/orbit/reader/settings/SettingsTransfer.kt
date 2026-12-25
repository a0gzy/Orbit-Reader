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
import dev.orbit.reader.data.cloudsName
import dev.orbit.reader.data.named
import dev.orbit.reader.data.told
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
import dev.orbit.reader.say.Say
import dev.orbit.reader.say.t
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
    Group(t("app.settings.transfer")) { SettingsTransfer(settings, cloud, connect) }
    Spacer(Modifier.height(34.dp))
    Group(t("app.settings.updates")) { UpdateControls(settings, updates) }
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
            layers.say(failure.message ?: t("app.settings.transfer.file.wrong"))
        }
    }

    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        try {
            context.contentResolver.openOutputStream(uri, "wt")?.use { it.write(written().toByteArray(Charsets.UTF_8)) }
            layers.say(t("app.settings.transfer.file.saved"))
        } catch (failure: Exception) {
            layers.say(t("app.settings.transfer.file.saved.not", "why" to (failure.message ?: failure)))
        }
    }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val text = try {
            // Settings are small; anything big is not a settings file.
            context.contentResolver.openInputStream(uri)?.use { input -> String(input.readNBytesCompat(1_000_000), Charsets.UTF_8) }
        } catch (failure: Exception) {
            layers.say(t("app.settings.transfer.file.unread", "why" to (failure.message ?: failure)))
            null
        }
        if (text != null) offer(text)
    }

    Column {
        Way(Signs.PAPER, t("app.settings.transfer.file"), t("app.settings.transfer.file.hint"), { save.launch("orbit-settings-${SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(Date())}.json") }) {
            open.launch(arrayOf("application/json", "text/*", "application/octet-stream"))
        }
        Between()
        for ((at, kind) in cloud.connected.map { it.kind }.withIndex()) {
            if (at > 0) Between()
            Way(Signs.CLOUD, cloudsName(listOf(kind)), t("app.settings.transfer.cloud.hint"), {
                busy = true
                cloud.saveSettings(kind, written()) { error ->
                    busy = false
                    layers.say(if (error == null) t("app.cloud.journal.settings", *named(kind)) else t("app.settings.transfer.cloud.failed", "why" to error, *named(kind)))
                }
            }, enabled = !busy) {
                busy = true
                cloud.loadSettings(kind) { result ->
                    busy = false
                    result.onSuccess { text -> if (text == null) layers.say(t("app.settings.transfer.cloud.empty", *named(kind))) else offer(text) }
                        .onFailure { layers.say(t("app.settings.transfer.cloud.failed", "why" to told(it), *named(kind))) }
                }
            }
        }
        if (!cloud.signedIn) Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
            Sign(Signs.CLOUD)
            Spacer(Modifier.width(14.dp))
            Words(t("cloud.none"), sayLetters(16f), Modifier.weight(1f)) { quiet }
            if (connect != null) SoftButton(t("app.settings.transfer.connect.button"), action = connect)
        }
    }

    pending?.let { exported ->
        val saved = if (exported.saved > 0) DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT, dates()).format(Date(exported.saved)) else null
        val device = exported.device.ifBlank { null }
        val from = when {
            saved != null && device != null -> t("app.settings.transfer.ask.from", "when" to saved, "device" to device)
            device != null -> t("app.settings.transfer.ask.from.no.time", "device" to device)
            saved != null -> t("app.settings.transfer.ask.from.no.device", "when" to saved)
            else -> t("app.settings.transfer.ask.from.nowhere")
        }
        Question(t("app.settings.transfer.ask"), t("app.settings.transfer.load.button"), {
            settings.applyExport(exported) { key -> File(key.removePrefix("file:")).exists() }
            pending = null
            layers.say(t("app.settings.transfer.loaded"))
        }, { pending = null }) {
            Words(from, sayLetters(16f, FontWeight.Medium))
            Spacer(Modifier.height(8.dp))
            Words(t("app.settings.transfer.ask.about"), sayLetters(16f, FontWeight.Medium)) { quiet }
        }
    }
}

/** Dates speak the language of the app; where that is the one of the device, they are written as in its country. */
private fun dates(): Locale = Locale.getDefault().takeIf { it.language == Say.language.code } ?: Locale.forLanguageTag(Say.language.tag)

/** One place settings can be kept in: there and back. Where there is no room beside its words, the buttons take a line of their own. */
@Composable
private fun Way(sign: String, name: String, about: String, save: () -> Unit, enabled: Boolean = true, load: () -> Unit) = Thing(
    name, about, sign,
    {
        SoftButton(t("app.settings.transfer.load.button"), enabled = enabled, action = load)
        SoftButton(t("app.settings.transfer.save.button"), enabled = enabled, action = save)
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
        Toggle(t("app.settings.updates.check"), settings.checkUpdates, hint = t("app.settings.updates.check.hint")) { settings.checkUpdates = it }
        Between()
        val file = updates.fetched
        val (version, about) = versionTold(updates.version, latest?.version, updates.checked, file)
        Thing(version, about, null) {
            // What comes then is asked and shown in one dialog, see UpdateDialog.
            val next = when (file) {
                null -> t("app.settings.version.get.button")
                is Fetched.Coming -> t("app.settings.version.show.button")
                is Fetched.Ready -> t("app.settings.version.install.button")
                is Fetched.Failed -> t("app.settings.version.again.button")
            }
            if (latest != null) LampButton(next, high = 44.dp, large = false) {
                if (file is Fetched.Failed) updates.update()
                updates.offer()
            }
            // A newer version that was found does not take away the way to look again.
            val look = if (updates.checking) t("app.settings.version.checking.button") else if (latest == null) t("app.settings.version.check.now.button") else t("app.settings.version.check.button")
            if (file !is Fetched.Coming) SoftButton(look, enabled = !updates.checking) { updates.check(manual = true) }
            PlainButton(t("app.settings.version.all.button"), colour = { quiet }) { updates.open(null) }
        }
    }
}
