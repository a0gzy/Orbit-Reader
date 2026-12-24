package dev.orbit.reader.settings

import dev.orbit.reader.data.Fetched
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.TapAction
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.data.fetchedTold
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Theme
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.plural
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

// How everything is set now, told in a few words: the quiet lines under the names of the parts, and the values beside the sliders.
// Plain functions without Android.

/** The parts of the settings by what a reader wants. Their names are kept while the screen is made anew: do not rename them. */
enum class SettingsPart(val label: String, internal val sign: String, /** One sentence under its heading, where there is room for one. */ internal val about: String) {
    Look("Оформление", Signs.COLOURS, "Каким светом горит программа"),
    Page("Страница", Signs.PAPER, "На этой странице всё видно сразу"),
    Control("Управление", Signs.TOUCH, "Что делает палец и как листаются страницы"),
    Auto("Авточтение", Signs.PLAY, "Страницы идут сами, руки свободны"),
    Dropbox("Dropbox и${NBSP}Moon+", Signs.CLOUD, "Книги, места и закладки на всех ваших устройствах"),
    Goal("Цель на${NBSP}день", Signs.GOAL, "Сколько вы хотите читать каждый день"),
    Move("Перенос и${NBSP}обновления", Signs.SWAP, "Настройки для другого устройства и новые версии"),
    About("О${NBSP}программе", Signs.ABOUT, "Версия, шрифты и те, чей труд внутри"),
}

/** Stands on the ground under all parts. */
internal const val AT_ONCE = "Всё меняется сразу, сохранять${NBSP}ничего${NBSP}не${NBSP}нужно"

/** The sentence under the heading of a part, as it is set now: on e-ink nothing shines. */
internal fun aboutTold(part: SettingsPart, eink: Boolean): String = if (part == SettingsPart.Look && eink) "Чёрное и белое, без света и движения" else part.about

/** Where the colours of a light come from. `title`: the book that gives them now; `others`: more books stand below and wait to be pressed. */
internal fun lightTold(light: LightChoice, title: String?, others: Boolean): String {
    if (light != LightChoice.Book) return "Этот свет горит с любой книгой. Корешки и графики остаются в цветах своих книг"
    if (title == null) return "Цвета берутся с обложки: у каждой книги они свои"
    // The number of a volume stays beside its word.
    val shines = "Цвета берутся с обложки. Сейчас светит «${title.replace(Regex(" (?=\\d)"), NBSP)}»"
    return shines + if (others) ", а на${NBSP}горизонте ждут другие: нажмите${NBSP}на${NBSP}любую" else ", у${NBSP}другой книги они будут свои"
}

/** "Тёмная, свет книги". */
internal fun lookTold(theme: Theme): String {
    if (theme.eink) return when (theme.mode) {
        ThemeMode.Dark -> "E-ink, белым по${NBSP}чёрному"
        ThemeMode.Light -> "E-ink, чёрным по${NBSP}белому"
        ThemeMode.System -> "E-ink"
    }
    val black = theme.black && theme.mode != ThemeMode.Light
    return listOfNotNull(modeTold(theme.mode), theme.light.label.lowercase(), "чёрный фон".takeIf { black }).joinToString(", ")
}

internal fun modeTold(mode: ThemeMode): String = when (mode) {
    ThemeMode.Dark -> "Тёмная"
    ThemeMode.Light -> "Светлая"
    ThemeMode.System -> "Как в${NBSP}системе"
}

/** "Spectral 19, поля обычные". */
internal fun pageTold(font: String, size: Float, margins: Float): String = "$font$NBSP${size.roundToInt()}, поля " + when {
    margins < 0.85f -> "узкие"
    margins <= 1.2f -> "обычные"
    else -> "широкие"
}

/** "Страницы, изгиб". */
internal fun controlTold(scroll: Boolean, turn: TurnStyle): String = if (scroll) "Прокрутка" else "Страницы, " + turnTold(turn).lowercase()

internal fun turnTold(turn: TurnStyle): String = when (turn) {
    TurnStyle.Curl -> "Изгиб"
    TurnStyle.Slide -> "Сдвиг"
    TurnStyle.Fade -> "Растворение"
    TurnStyle.None -> "Сразу"
}

internal fun tapTold(action: TapAction): String = if (action == TapAction.Off) "Ничего" else action.label

internal fun lockTold(lock: ScreenLock): String = when (lock) {
    ScreenLock.Free -> "Свободно"
    ScreenLock.Portrait -> "Вертикально"
    ScreenLock.Landscape -> "Горизонтально"
}

/** "В вашем темпе", or the speed that was chosen. */
internal fun autoTold(follows: Boolean, speed: Int): String = if (follows) OWN_PACE else speedTold(speed)
internal const val OWN_PACE = "В${NBSP}вашем темпе"

/** "221 слово в минуту". */
internal fun speedTold(speed: Int): String = "$speed$NBSP${plural(speed.toLong(), "слово", "слова", "слов")} в${NBSP}минуту"

/**
 * Whether the last exchange went wrong. A quiet round says so only in its status, and after a start of the program nothing but that is left of it.
 */
internal fun exchangeWrong(failed: Boolean, status: String?): Boolean = failed || status != null && !status.startsWith("Синхронизировано")

/** How the exchange stands; the last word of it is told as it is. */
internal fun cloudTold(signedIn: Boolean, refused: Boolean, syncing: Boolean, status: String?): String = when {
    !signedIn -> "Не подключён"
    refused -> "Просит войти заново"
    syncing -> "Идёт обмен…"
    else -> status ?: "Подключён"
}

/** "30 мин в день". */
internal fun goalTold(minutes: Int): String = if (minutes <= 0) "Без цели" else "${duration(minutes * 60.0)} в${NBSP}день"

internal fun moveTold(newer: String?, asks: Boolean): String = when {
    newer != null -> "Есть версия $newer"
    asks -> "Обновления проверяются сами"
    else -> "Обновления не${NBSP}проверяются"
}

/** The version that is installed, or a newer one and how far its `file` is: "Есть версия 0.7.0" and "Сейчас установлена 0.6.0". */
internal fun versionTold(own: String, newer: String?, status: String?, file: Fetched? = null): Pair<String, String?> = when {
    newer == null -> "Версия $own" to status
    file is Fetched.Coming -> "Версия $newer скачивается" to if (file.got == 0L) "Связываемся с${NBSP}GitHub…" else fetchedTold(file.got, file.whole)
    file is Fetched.Ready -> "Версия $newer скачана" to "Осталось её${NBSP}установить"
    file is Fetched.Failed -> "Версия $newer не${NBSP}скачалась" to file.why
    // The status names the newer version as well: said once is enough. What went wrong since then is told.
    else -> "Есть версия $newer" to if (status == null || newer in status) "Сейчас установлена $own" else status
}

/** "100 %". */
internal fun percentTold(share: Float): String = "${(share * 100).roundToInt()}$NBSP%"

/** "1,45": always as many digits, or the number would jump under a running finger. */
internal fun decimalTold(value: Float, digits: Int = 2): String = String.format(Locale.ROOT, "%.${digits}f", value).replace('.', ',')

/** Brightness as the reader sees it: percent, or how much darker than the lowest. */
fun brightnessText(value: Float): String =
    if (value >= 0f) "${(value * 100).roundToInt()}$NBSP%" else "−${(-value * 100).roundToInt()}$NBSP%"

// ---- The papers of a page, by their light: they stand in the row of their brightness, not in the order they came to the app.

internal val LIGHT_PAPERS = listOf(
    ReaderTheme.White, ReaderTheme.Paper, ReaderTheme.Day, ReaderTheme.Light, ReaderTheme.Gray, ReaderTheme.Green, ReaderTheme.Sepia, ReaderTheme.Beige,
)
internal val DARK_PAPERS = listOf(
    ReaderTheme.Slate, ReaderTheme.Graphite, ReaderTheme.Night, ReaderTheme.Forest, ReaderTheme.Blue, ReaderTheme.Brown, ReaderTheme.Black,
)

/** The name under a small picture: one short word, or a narrow phone would cut it. `book`: the light of the program is that of the open book. */
internal fun paperTold(theme: ReaderTheme, book: Boolean = true): String = when (theme) {
    ReaderTheme.App -> if (book) "Книга" else "Свет"
    ReaderTheme.Black -> "Чёрная"
    ReaderTheme.Blue -> "Синяя"
    ReaderTheme.Brown -> "Тёплая"
    ReaderTheme.Forest -> "Хвоя"
    else -> theme.label
}

// ---- Words to choose from, side by side.

/**
 * Whether `count` words stand with their signs, and with how much air at both sides of each: as much as there is room for. `words` and
 * `signs` are the widths of all together. Where even the closest order does not help, they take a second line and have their air again.
 */
internal fun pickRoom(words: Float, signs: Float, count: Int, most: Float): Pair<Boolean, Int> {
    for (air in intArrayOf(14, 11)) if (words + signs + air * 2 * count <= most) return true to air
    for (air in intArrayOf(12, 10, 8)) if (words + air * 2 * count <= most) return false to air
    return false to 12
}

// ---- Steps of the sliders.

/**
 * What a slider runs through. Under the finger the value goes from step to step, and near the usual one it falls into it, as a lamp into
 * the notch of a chapter.
 */
internal class Steps(val from: Float, val to: Float, val step: Float, /** What most people leave it at. */ val usual: Float? = null) {
    fun share(value: Float): Float = ((value - from) / (to - from)).coerceIn(0f, 1f)

    /** The value under a finger. */
    fun at(share: Float): Float {
        val free = from + (to - from) * share.coerceIn(0f, 1f)
        if (usual != null && abs(share - share(usual)) < NOTCH) return usual
        return whole((free / step).roundToInt())
    }

    /** The next step up or down, also from a value between two steps. */
    fun next(value: Float, up: Boolean): Float {
        val now = value / step
        val near = now.roundToInt()
        // A value that stands on a step up to the errors of floats goes a whole step.
        val stands = abs(now - near) < 0.01f
        val to = if (up) (if (stands) near + 1 else kotlin.math.ceil(now).toInt()) else (if (stands) near - 1 else kotlin.math.floor(now).toInt())
        return whole(to)
    }

    private fun whole(count: Int): Float = ((count * step * 1000).roundToInt() / 1000f).coerceIn(from, to)

    private companion object {
        const val NOTCH = 0.018f
    }
}

/** The name of a font under its two letters: short ones for those of the system. */
internal fun fontTold(label: String): String = when (label) {
    "С засечками" -> "Засечки"
    "Без засечек" -> "Простой"
    "Моноширинный" -> "Моно"
    "Рукописный" -> "От${NBSP}руки"
    else -> label
}
