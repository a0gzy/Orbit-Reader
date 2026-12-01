package dev.orbit.reader.settings

import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.TapAction
import dev.orbit.reader.data.Texture
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.reader.Fonts
import dev.orbit.reader.reader.Textures
import java.util.Locale
import kotlin.math.roundToInt

/** Parts of the reader settings, as the tabs of the "Вид" sheet. */
enum class OptionsTab(val label: String) {
    Text("Текст"),
    Theme("Тема"),
    Control("Управление"),
    Other("Прочее"),
}

/** All reader settings one after another, for the settings screen. */
@Composable
fun ReaderOptions(settings: Settings) {
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        for (tab in OptionsTab.entries) {
            Text(tab.label, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
            OptionsSection(settings, tab)
        }
    }
}

/** Reader settings in tabs, for the sheet opened while reading. */
@Composable
fun ReaderOptionsTabs(settings: Settings, initial: OptionsTab, cloud: dev.orbit.reader.data.Cloud? = null) {
    var tab by remember(initial) { mutableIntStateOf(initial.ordinal) }
    Column {
        PrimaryTabRow(selectedTabIndex = tab) {
            OptionsTab.entries.forEachIndexed { index, item ->
                Tab(selected = tab == index, onClick = { tab = index }, text = { Text(item.label, maxLines = 1) })
            }
        }
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp)
                .padding(top = 16.dp, bottom = 28.dp)
        ) {
            OptionsSection(settings, OptionsTab.entries[tab], cloud)
        }
    }
}

@Composable
private fun OptionsSection(settings: Settings, tab: OptionsTab, cloud: dev.orbit.reader.data.Cloud? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        when (tab) {
            OptionsTab.Text -> TextOptions(settings)
            OptionsTab.Theme -> ThemeOptions(settings)
            OptionsTab.Control -> ControlOptions(settings)
            OptionsTab.Other -> OtherOptions(settings, cloud)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TextOptions(settings: Settings) {
    val context = LocalContext.current
    Text("Режим чтения", style = MaterialTheme.typography.bodyLarge)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterChip(selected = !settings.scrollMode, onClick = { settings.scrollMode = false }, label = { Text("Страницы") })
        FilterChip(selected = settings.scrollMode, onClick = { settings.scrollMode = true }, label = { Text("Прокрутка") })
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            "Размер текста", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge,
            maxLines = 1, overflow = TextOverflow.Ellipsis
        )
        val compact = androidx.compose.foundation.layout.PaddingValues(horizontal = 14.dp)
        OutlinedButton(onClick = { settings.fontSize -= 1f }, enabled = settings.fontSize > Settings.MIN_FONT, contentPadding = compact) { Text("А−") }
        Text(
            "${settings.fontSize.roundToInt()}", Modifier.width(40.dp), style = MaterialTheme.typography.titleMedium,
            textAlign = TextAlign.Center
        )
        OutlinedButton(onClick = { settings.fontSize += 1f }, enabled = settings.fontSize < Settings.MAX_FONT, contentPadding = compact) { Text("А+") }
    }

    // Fonts: the families of the system and own files (TTF, OTF).
    var fonts by remember { mutableStateOf(Fonts.added(context)) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val key = Fonts.add(context, uri)
            if (key == null) {
                Toast.makeText(context, "Это не файл шрифта (нужен TTF или OTF)", Toast.LENGTH_LONG).show()
            } else {
                settings.font = key
                fonts = Fonts.added(context)
            }
        }
    }
    Text("Шрифт", style = MaterialTheme.typography.bodyLarge)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for ((key, label) in Fonts.builtIn + fonts) {
            val family = remember(key) { FontFamily(Fonts.typeface(key)) }
            FilterChip(
                selected = settings.font == key,
                onClick = { settings.font = key },
                label = { Text(label, fontFamily = family, maxLines = 1) }
            )
        }
        FilterChip(selected = false, onClick = { pick.launch(arrayOf("*/*")) }, label = { Text("+ Из файла…") })
    }
    if (settings.font.startsWith("file:")) {
        TextButton(onClick = {
            Fonts.remove(settings.font)
            settings.font = "serif"
            fonts = Fonts.added(context)
        }) { Text("Удалить шрифт «${Fonts.label(context, settings.font)}»") }
    }

    Slide("Межстрочный интервал", String.format(Locale.ROOT, "%.2f", settings.lineSpacing), settings.lineSpacing, 1.1f..2.2f) {
        settings.lineSpacing = it
    }
    Slide(
        "Между абзацами",
        if (settings.paragraphSpacing < 0.05f) "нет" else String.format(Locale.ROOT, "%.1f строки", settings.paragraphSpacing),
        settings.paragraphSpacing, 0f..2.5f
    ) { settings.paragraphSpacing = if (it < 0.05f) 0f else it }
    Slide(
        "Отступ первой строки",
        if (settings.indent < 0.1f) "нет" else String.format(Locale.ROOT, "%.1f", settings.indent),
        settings.indent, 0f..3f
    ) { settings.indent = if (it < 0.1f) 0f else it }
    Slide("Поля по бокам", "${(settings.margins * 100).roundToInt()} %", settings.margins, 0.3f..2.5f) { settings.margins = it }
    Slide("Поле в центре (между страницами)", "${(settings.gutter * 100).roundToInt()} %", settings.gutter, 0.2f..3f) { settings.gutter = it }
    Slide("Поля сверху и снизу", "${(settings.topBottom * 100).roundToInt()} %", settings.topBottom, 0.6f..2.5f) { settings.topBottom = it }
    Toggle("Две страницы", "На планшете в горизонтальном положении", settings.spread) { settings.spread = it }
    Toggle("Ровный правый край", "Выравнивание по ширине с переносами слов", settings.justify) { settings.justify = it }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ThemeOptions(settings: Settings) {
    var editing by remember { mutableStateOf(false) }
    Text("Тема страницы", style = MaterialTheme.typography.bodyLarge)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        for (theme in ReaderTheme.entries) {
            Swatch(settings, theme, settings.readerTheme == theme && !settings.eink) {
                settings.eink = false
                settings.readerTheme = theme
                if (theme == ReaderTheme.Custom) editing = true
            }
        }
    }
    if (settings.readerTheme == ReaderTheme.Custom) {
        OutlinedButton(onClick = { editing = true }) { Text("Настроить свою тему") }
    }
    Toggle(
        "Режим электронной книги",
        "Чёрный текст на белом, без текстур, страницы меняются без анимации — для e-ink экранов",
        settings.eink
    ) { settings.eink = it }
    Toggle(
        "Тёплый свет (фильтр синего)",
        "Желтоватый фильтр поверх книги для чтения вечером",
        settings.nightFilter
    ) { settings.nightFilter = it }
    if (settings.nightFilter) {
        Slide("Сила фильтра", "${(settings.warmth * 100).roundToInt()} %", settings.warmth, 0.05f..1f) { settings.warmth = it }
    }
    Toggle(
        "Своя яркость в книге",
        "Ведите пальцем вверх-вниз у левого края страницы; ниже нуля страница ещё затемняется",
        settings.brightnessOwn
    ) { settings.brightnessOwn = it }
    if (settings.brightnessOwn) {
        Slide("Яркость", brightnessText(settings.brightness), settings.brightness, Settings.MIN_BRIGHTNESS..1f) {
            settings.brightness = it
        }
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
    if (editing) CustomThemeDialog(settings) { editing = false }
}

/** Brightness as the reader sees it: percent, or how much darker than the lowest. */
fun brightnessText(value: Float): String =
    if (value >= 0f) "${(value * 100).roundToInt()} %" else "−${(-value * 100).roundToInt()} % (затемнение)"

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ControlOptions(settings: Settings) {
    var buttons by remember { mutableStateOf(false) }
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
        "Свайп влево-вправо листает; вверх-вниз не листает, а у левого края меняет яркость. " +
            "Касание в середине открывает меню, в правом верхнем углу ставит закладку.",
        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
    )
    Slide("Автолистание", "${(settings.autoTurn * 100).roundToInt()} %", settings.autoTurn, 0.3f..3f) {
        settings.autoTurn = it
    }
    Text(
        "Время на экран от вашей скорости чтения: 100 % — ровно ваш темп, больше — медленнее.",
        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
    )
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text("Кнопки меню чтения", style = MaterialTheme.typography.bodyLarge)
            Text(
                settings.toolbar.joinToString(", ") { it.label }.ifEmpty { "Нет кнопок" },
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        OutlinedButton(onClick = { buttons = true }) { Text("Изменить") }
    }
    if (buttons) ToolbarEditor(settings) { buttons = false }
}

@Composable
private fun OtherOptions(settings: Settings, cloud: dev.orbit.reader.data.Cloud?) {
    var names by remember { mutableStateOf(false) }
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
    if (names) NamesDialog(settings) { names = false }
    if (cloud != null) {
        Text("Перенос настроек", style = MaterialTheme.typography.bodyLarge)
        SettingsTransfer(settings, cloud)
    }
}

@Composable
fun NamesDialog(settings: Settings, close: () -> Unit) {
    var text by remember { mutableStateOf(settings.replacements) }
    AlertDialog(
        onDismissRequest = close,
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
        confirmButton = { TextButton(onClick = { settings.replacements = text; close() }) { Text("Сохранить") } },
        dismissButton = { TextButton(onClick = close) { Text("Отмена") } }
    )
}

/** "было = стало" lines, without blanks and comments. */
fun parseReplacements(text: String): List<Pair<String, String>> =
    text.lines().mapNotNull { line ->
        val (from, to) = line.split('=', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
        val key = from.trim()
        if (key.isEmpty() || key.startsWith("#")) null else key to to.trim()
    }

/** A sample of a page: its colour, its surface and a letter in its ink. */
@Composable
private fun PagePreview(paper: Color, ink: Color, texture: Texture, selected: Boolean, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    val fill = remember(paper, texture) { Textures.paint(texture, paper.toArgb()) }
    Box(
        modifier
            .clip(RoundedCornerShape(8.dp))
            .drawBehind { drawIntoCanvas { it.nativeCanvas.drawRect(0f, 0f, size.width, size.height, fill) } }
            .border(if (selected) 3.dp else 1.dp, if (selected) colors.primary else colors.outlineVariant, RoundedCornerShape(8.dp)),
        contentAlignment = Alignment.Center
    ) { Text("Аа", color = ink, fontFamily = FontFamily.Serif) }
}

@Composable
private fun Swatch(settings: Settings, theme: ReaderTheme, selected: Boolean, choose: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val (paper, ink, texture) = when (theme) {
        ReaderTheme.App -> Triple(colors.background, colors.onBackground, Texture.None)
        ReaderTheme.Custom -> Triple(Color(settings.customPaper), Color(settings.customInk), settings.customTexture)
        else -> Triple(Color(theme.paper), Color(theme.ink), theme.texture)
    }
    Column(
        Modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = choose)
            .padding(4.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        PagePreview(paper, ink, texture, selected, Modifier.size(width = 64.dp, height = 44.dp))
        Spacer(Modifier.size(4.dp))
        Text(theme.label, style = MaterialTheme.typography.labelSmall, maxLines = 1)
    }
}

/** The own theme: colours of the page and of the text, and the surface. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CustomThemeDialog(settings: Settings, close: () -> Unit) {
    var paper by remember { mutableIntStateOf(settings.customPaper) }
    var ink by remember { mutableIntStateOf(settings.customInk) }
    var texture by remember { mutableStateOf(settings.customTexture) }
    var target by remember { mutableIntStateOf(0) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text("Своя тема") },
        text = {
            Column(
                Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                PagePreview(Color(paper), Color(ink), texture, false, Modifier.fillMaxWidth().height(72.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(selected = target == 0, onClick = { target = 0 }, label = { Text("Фон") })
                    FilterChip(selected = target == 1, onClick = { target = 1 }, label = { Text("Текст") })
                }
                ColorPicker(if (target == 0) paper else ink) { if (target == 0) paper = it else ink = it }
                Text("Поверхность", style = MaterialTheme.typography.bodyLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (item in Texture.entries) {
                        FilterChip(selected = texture == item, onClick = { texture = item }, label = { Text(item.label) })
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                settings.customPaper = paper
                settings.customInk = ink
                settings.customTexture = texture
                settings.readerTheme = ReaderTheme.Custom
                close()
            }) { Text("Готово") }
        },
        dismissButton = { TextButton(onClick = close) { Text("Отмена") } }
    )
}

/** Hue, saturation and brightness sliders, ready colours and the hex code. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColorPicker(color: Int, change: (Int) -> Unit) {
    val hsv = remember(color) { FloatArray(3).also { android.graphics.Color.colorToHSV(color, it) } }
    var hex by remember(color) { mutableStateOf(String.format(Locale.ROOT, "%06X", color and 0xFFFFFF)) }
    fun set(h: Float = hsv[0], s: Float = hsv[1], v: Float = hsv[2]) =
        change(android.graphics.Color.HSVToColor(floatArrayOf(h, s, v)))
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (ready in PRESETS) {
                Box(
                    Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(Color(ready))
                        .border(1.dp, MaterialTheme.colorScheme.outline, CircleShape)
                        .clickable { change(ready.toInt()) }
                )
            }
        }
        Text("Оттенок", style = MaterialTheme.typography.bodySmall)
        Slider(value = hsv[0], onValueChange = { set(h = it) }, valueRange = 0f..360f)
        Text("Насыщенность", style = MaterialTheme.typography.bodySmall)
        Slider(value = hsv[1], onValueChange = { set(s = it) })
        Text("Яркость", style = MaterialTheme.typography.bodySmall)
        Slider(value = hsv[2], onValueChange = { set(v = it) })
        OutlinedTextField(
            hex,
            { typed ->
                hex = typed.uppercase().filter { it in "0123456789ABCDEF" }.take(6)
                if (hex.length == 6) change((0xFF000000 or hex.toLong(16)).toInt())
            },
            label = { Text("Код цвета (RRGGBB)") }, singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace)
        )
    }
}

private val PRESETS = listOf(
    0xFFFFFFFF, 0xFFF4ECD8, 0xFFE5E2DD, 0xFFD9C7A3, 0xFFCFE3D0, 0xFFD6E4F0,
    0xFF808080, 0xFF3A434A, 0xFF2A2A2A, 0xFF1B1F1C, 0xFF141B26, 0xFF000000,
    0xFFCCCCCC, 0xFFE8DCC0, 0xFFB8C9B8, 0xFF5C4630, 0xFF1A1A1A, 0xFF0F2A4A,
)

/** Which buttons the reading menu shows, and their order, as in Moon+. */
@Composable
fun ToolbarEditor(settings: Settings, close: () -> Unit) {
    val chosen = remember { settings.toolbar.toMutableList().let { androidx.compose.runtime.mutableStateListOf(*it.toTypedArray()) } }
    val order = remember {
        androidx.compose.runtime.mutableStateListOf(*(settings.toolbar + ToolButton.entries.filter { it !in settings.toolbar }).toTypedArray())
    }
    AlertDialog(
        onDismissRequest = close,
        title = { Text("Кнопки меню чтения") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(
                    "Отмеченные кнопки показываются внизу меню в этом порядке; стрелки меняют порядок. " +
                        "Остальное — в меню ⋮ вверху.",
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(8.dp))
                order.forEachIndexed { index, button ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked = button in chosen, onCheckedChange = { on ->
                            if (on) chosen.add(button) else chosen.remove(button)
                        })
                        Text(button.label, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        TextButton(onClick = {
                            if (index > 0) order.add(index - 1, order.removeAt(index))
                        }, enabled = index > 0) { Text("↑", fontWeight = FontWeight.Bold) }
                        TextButton(onClick = {
                            if (index < order.size - 1) order.add(index + 1, order.removeAt(index))
                        }, enabled = index < order.size - 1) { Text("↓", fontWeight = FontWeight.Bold) }
                    }
                    if (index < order.size - 1) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                }
                TextButton(onClick = {
                    chosen.clear()
                    chosen.addAll(Settings.DEFAULT_TOOLBAR)
                    order.clear()
                    order.addAll(Settings.DEFAULT_TOOLBAR + ToolButton.entries.filter { it !in Settings.DEFAULT_TOOLBAR })
                }) { Text("Как было") }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                settings.toolbar = order.filter { it in chosen }
                close()
            }) { Text("OK") }
        },
        dismissButton = { TextButton(onClick = close) { Text("Отмена") } }
    )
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
