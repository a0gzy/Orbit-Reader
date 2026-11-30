package dev.orbit.reader.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.TapAction
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.data.TurnStyle
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Everything about how the book looks and how pages turn; shown in the
 * "Вид" sheet of the reader and on the settings screen.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ReaderOptions(settings: Settings) {
    var names by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("Режим чтения", style = MaterialTheme.typography.bodyLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = !settings.scrollMode, onClick = { settings.scrollMode = false }, label = { Text("Страницы") })
            FilterChip(selected = settings.scrollMode, onClick = { settings.scrollMode = true }, label = { Text("Прокрутка") })
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "Размер текста", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge,
                maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis
            )
            val compact = androidx.compose.foundation.layout.PaddingValues(horizontal = 14.dp)
            OutlinedButton(onClick = { settings.fontSize -= 1f }, enabled = settings.fontSize > Settings.MIN_FONT, contentPadding = compact) { Text("А−") }
            Text(
                "${settings.fontSize.roundToInt()}", Modifier.width(40.dp), style = MaterialTheme.typography.titleMedium,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center
            )
            OutlinedButton(onClick = { settings.fontSize += 1f }, enabled = settings.fontSize < Settings.MAX_FONT, contentPadding = compact) { Text("А+") }
        }
        Slide("Межстрочный интервал", String.format(Locale.ROOT, "%.2f", settings.lineSpacing), settings.lineSpacing, 1.1f..2.2f) {
            settings.lineSpacing = it
        }
        Slide("Поля", "${(settings.margins * 100).roundToInt()} %", settings.margins, 0.3f..2.5f) { settings.margins = it }

        Text("Тема страницы", style = MaterialTheme.typography.bodyLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            for (theme in ReaderTheme.entries) Swatch(theme, settings.readerTheme == theme) { settings.readerTheme = theme }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Тема приложения", style = MaterialTheme.typography.bodyLarge)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((mode, label) in listOf(
                    ThemeMode.System to "Как в системе",
                    ThemeMode.Light to "Светлая",
                    ThemeMode.Dark to "Тёмная",
                )) {
                    FilterChip(selected = settings.theme == mode, onClick = { settings.theme = mode }, label = { Text(label) })
                }
            }
        }
        Toggle("Две страницы", "На планшете в горизонтальном положении", settings.spread) { settings.spread = it }
        Toggle("Ровный правый край", "Выравнивание по ширине с переносами слов", settings.justify) { settings.justify = it }

        Text("Листание страниц", style = MaterialTheme.typography.bodyLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (style in TurnStyle.entries) {
                FilterChip(selected = settings.turnStyle == style, onClick = { settings.turnStyle = style }, label = { Text(style.label) })
            }
        }
        if (settings.turnStyle != TurnStyle.None) {
            Slide("Скорость листания", "${(settings.turnSpeed * 100).roundToInt()} %", settings.turnSpeed, 0.4f..2.5f) {
                settings.turnSpeed = it
            }
        }
        TapChoice("Касание слева", settings.tapLeft) { settings.tapLeft = it }
        TapChoice("Касание справа", settings.tapRight) { settings.tapRight = it }
        Text(
            "Свайп листает всегда; касание в середине открывает меню, в правом верхнем углу ставит закладку.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Slide("Автолистание", "${(settings.autoTurn * 100).roundToInt()} %", settings.autoTurn, 0.3f..3f) {
            settings.autoTurn = it
        }
        Text(
            "Время на экран от вашей скорости чтения: 100 % — ровно ваш темп, больше — медленнее.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Toggle(
            "Спрашивать перед переходом",
            "Если в книге новая позиция с другого устройства или из Moon+, спросить «Перейти?»; иначе перейти сразу",
            settings.askPosition
        ) { settings.askPosition = it }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Замена имён", style = MaterialTheme.typography.bodyLarge)
                val count = parseReplacements(settings.replacements).size
                Text(
                    if (count == 0) "Например «Санни = Sunny»: слово заменяется во всех книгах" else "Замен: $count",
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            OutlinedButton(onClick = { names = true }) { Text("Изменить") }
        }
    }
    if (names) {
        var text by remember { mutableStateOf(settings.replacements) }
        AlertDialog(
            onDismissRequest = { names = false },
            title = { Text("Замена имён") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "По одной на строке: «было = стало». Заменяются целые слова, с учётом регистра; " +
                            "для других падежей добавьте свои строки (Кэсси = Cassie, Кастера = Castera).",
                        style = MaterialTheme.typography.bodySmall
                    )
                    OutlinedTextField(
                        text, { text = it },
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 160.dp),
                        textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace)
                    )
                }
            },
            confirmButton = { TextButton(onClick = { settings.replacements = text; names = false }) { Text("Сохранить") } },
            dismissButton = { TextButton(onClick = { names = false }) { Text("Отмена") } }
        )
    }
}

/** "было = стало" lines, without blanks and comments. */
fun parseReplacements(text: String): List<Pair<String, String>> =
    text.lines().mapNotNull { line ->
        val (from, to) = line.split('=', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
        val key = from.trim()
        if (key.isEmpty() || key.startsWith("#")) null else key to to.trim()
    }

@Composable
private fun Swatch(theme: ReaderTheme, selected: Boolean, choose: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val paper = if (theme == ReaderTheme.App) colors.background else Color(theme.paper)
    val ink = if (theme == ReaderTheme.App) colors.onBackground else Color(theme.ink)
    Column(
        Modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = choose)
            .padding(4.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            Modifier
                .size(width = 64.dp, height = 44.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(paper)
                .border(if (selected) 3.dp else 1.dp, if (selected) colors.primary else colors.outlineVariant, RoundedCornerShape(8.dp)),
            contentAlignment = Alignment.Center
        ) { Text("Аа", color = ink, fontFamily = FontFamily.Serif) }
        Spacer(Modifier.size(4.dp))
        Text(theme.label, style = MaterialTheme.typography.labelSmall, maxLines = 1)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TapChoice(title: String, value: TapAction, change: (TapAction) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(title, style = MaterialTheme.typography.bodyLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (action in TapAction.entries) {
                FilterChip(selected = value == action, onClick = { change(action) }, label = { Text(action.label) })
            }
        }
    }
}

@Composable
private fun Slide(title: String, shown: String, value: Float, range: ClosedFloatingPointRange<Float>, change: (Float) -> Unit) {
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
            Text(shown, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Slider(value = value, onValueChange = change, valueRange = range)
    }
}

@Composable
private fun Toggle(title: String, hint: String, checked: Boolean, change: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            Text(hint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.width(12.dp))
        Switch(checked = checked, onCheckedChange = change)
    }
}
