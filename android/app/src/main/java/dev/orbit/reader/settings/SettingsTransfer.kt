package dev.orbit.reader.settings

import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import java.io.File
import java.text.DateFormat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Settings of the reader and the shelf saved to a file or to Dropbox, and
 * loaded back on this or another device.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsTransfer(settings: Settings, cloud: Cloud) {
    val context = LocalContext.current
    var pending by remember { mutableStateOf<Settings.Exported?>(null) }
    var busy by remember { mutableStateOf(false) }
    fun say(text: String) = Toast.makeText(context, text, Toast.LENGTH_LONG).show()
    fun device(): String = listOf(android.os.Build.MANUFACTURER, android.os.Build.MODEL)
        .filter { it.isNotBlank() }.distinct().joinToString(" ")
    fun offer(text: String) {
        try {
            pending = settings.readExport(text)
        } catch (failure: IllegalArgumentException) {
            say(failure.message ?: "Файл не подходит")
        }
    }

    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        try {
            context.contentResolver.openOutputStream(uri, "wt")?.use {
                it.write(settings.exportJson(device()).toByteArray(Charsets.UTF_8))
            }
            say("Настройки сохранены в файл")
        } catch (failure: Exception) {
            say("Не удалось сохранить: ${failure.message}")
        }
    }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val text = try {
            context.contentResolver.openInputStream(uri)?.use { input ->
                // Settings are small; anything big is not a settings file.
                String(input.readNBytesCompat(1_000_000), Charsets.UTF_8)
            }
        } catch (failure: Exception) {
            say("Не удалось прочитать файл: ${failure.message}")
            null
        }
        if (text != null) offer(text)
    }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            "Все настройки чтения и полки: шрифт, темы, поля, кнопки, жесты, замена имён. " +
                "Позиции и закладки сюда не входят — они и так синхронизируются.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            OutlinedButton(onClick = {
                val day = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).format(Date())
                save.launch("orbit-settings-$day.json")
            }) { Text("Сохранить в файл") }
            OutlinedButton(onClick = { open.launch(arrayOf("application/json", "text/*", "application/octet-stream")) }) {
                Text("Загрузить из файла")
            }
        }
        if (cloud.signedIn) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Button(enabled = !busy, onClick = {
                    busy = true
                    cloud.saveSettings(settings.exportJson(device())) { error ->
                        busy = false
                        say(if (error == null) "Настройки сохранены в Dropbox (${Settings.CLOUD_FILE})" else "Dropbox: $error")
                    }
                }) { Text("Сохранить в Dropbox") }
                OutlinedButton(enabled = !busy, onClick = {
                    busy = true
                    cloud.loadSettings { result ->
                        busy = false
                        result.onSuccess { text ->
                            if (text == null) say("В Dropbox ещё нет сохранённых настроек") else offer(text)
                        }.onFailure { say("Dropbox: ${it.message ?: it}") }
                    }
                }) { Text("Загрузить из Dropbox") }
            }
        } else {
            Text(
                "Чтобы хранить настройки в Dropbox, подключите его в разделе Dropbox.",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }

    pending?.let { exported ->
        val saved = if (exported.saved > 0) {
            DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(exported.saved))
        } else {
            "неизвестно когда"
        }
        AlertDialog(
            onDismissRequest = { pending = null },
            title = { Text("Загрузить настройки?") },
            text = {
                Text(
                    "Сохранены: ${exported.device.ifBlank { "устройство не указано" }}, $saved.\n" +
                        "Текущие настройки чтения и полки заменятся этими."
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    settings.applyExport(exported) { key -> File(key.removePrefix("file:")).exists() }
                    pending = null
                    say("Настройки загружены")
                }) { Text("Загрузить") }
            },
            dismissButton = { TextButton(onClick = { pending = null }) { Text("Отмена") } }
        )
    }
}

/** At most `limit` bytes of the stream (readNBytes needs API 33). */
private fun java.io.InputStream.readNBytesCompat(limit: Int): ByteArray {
    val out = java.io.ByteArrayOutputStream()
    val buffer = ByteArray(8192)
    while (out.size() < limit) {
        val read = read(buffer, 0, minOf(buffer.size, limit - out.size()))
        if (read < 0) break
        out.write(buffer, 0, read)
    }
    return out.toByteArray()
}
