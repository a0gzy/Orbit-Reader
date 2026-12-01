package dev.orbit.reader.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Updates

/** "Есть новая версия": open GitHub, later, or skip this version. */
@Composable
fun UpdateDialog(updates: Updates) {
    val found = updates.offered ?: return
    AlertDialog(
        onDismissRequest = { updates.later() },
        title = { Text("Доступна версия ${found.version}") },
        text = {
            Column(
                Modifier
                    .heightIn(max = 360.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text("Установлена ${updates.version}. Новую можно скачать на GitHub: файл .apk ставится поверх, книги и настройки сохраняются.")
                if (found.notes.isNotBlank()) {
                    Text(
                        found.notes.take(1500),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        },
        confirmButton = { TextButton(onClick = { updates.open(found) }) { Text("Открыть GitHub") } },
        dismissButton = {
            Row {
                TextButton(onClick = { updates.skip() }) { Text("Пропустить") }
                TextButton(onClick = { updates.later() }) { Text("Позже") }
            }
        }
    )
}

/** The switch for checking at start, a check now and the releases page. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun UpdateSettings(settings: Settings, updates: Updates) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Проверять обновления", style = MaterialTheme.typography.bodyLarge)
                Text(
                    "При запуске, не чаще двух раз в день, приложение смотрит список версий на GitHub " +
                        "и предлагает открыть страницу новой. Больше ничего не отправляется.",
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            Spacer(Modifier.width(12.dp))
            Switch(checked = settings.checkUpdates, onCheckedChange = { settings.checkUpdates = it })
        }
        updates.status?.let {
            Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            OutlinedButton(onClick = { updates.check(manual = true) }, enabled = !updates.checking) {
                Text(if (updates.checking) "Проверяю…" else "Проверить сейчас")
            }
            OutlinedButton(onClick = { updates.open() }) {
                Text(updates.latest?.let { "Скачать ${it.version}" } ?: "Все версии на GitHub")
            }
        }
    }
}
