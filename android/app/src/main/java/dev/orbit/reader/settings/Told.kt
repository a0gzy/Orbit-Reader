package dev.orbit.reader.settings

import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.data.Checked
import dev.orbit.reader.data.Fetched
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.data.Went
import dev.orbit.reader.data.checkedTold
import dev.orbit.reader.data.fetchedTold
import dev.orbit.reader.data.named
import dev.orbit.reader.data.wentTold
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Theme
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.grouped
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.duration
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

// How everything is set now, told in a few words: the quiet lines under the names of the parts, and the values beside the sliders.
// Plain functions without Android.

/** The parts of the settings by what a reader wants. Their names are kept while the screen is made anew: do not rename them. */
enum class SettingsPart(internal val sign: String) {
    Look(Signs.COLOURS), Page(Signs.PAPER), Control(Signs.TOUCH), Auto(Signs.PLAY), Dropbox(Signs.CLOUD), Goal(Signs.GOAL), Move(Signs.SWAP), About(Signs.ABOUT);

    val label: String
        get() = when (this) {
            Look -> t("app.settings.look")
            Page -> t("app.settings.page")
            Control -> t("app.settings.control")
            Auto -> t("app.settings.auto")
            Dropbox -> t("app.settings.cloud")
            Goal -> t("app.settings.goal")
            Move -> t("app.settings.move")
            About -> t("app.settings.about")
        }

    /** One sentence under its heading, where there is room for one. */
    internal val about: String
        get() = when (this) {
            Look -> t("app.settings.look.about")
            Page -> t("app.settings.page.about")
            Control -> t("app.settings.control.about")
            Auto -> t("app.settings.auto.about")
            Dropbox -> t("app.settings.cloud.about")
            Goal -> t("app.settings.goal.about")
            Move -> t("app.settings.move.about")
            About -> t("app.settings.about.about")
        }
}

/** Stands on the ground under all parts. */
internal fun atOnceTold(): String = t("app.settings.at.once")

/** The sentence under the heading of a part, as it is set now: on e-ink nothing shines. */
internal fun aboutTold(part: SettingsPart, eink: Boolean): String = if (part == SettingsPart.Look && eink) t("app.settings.look.about.eink") else part.about

/** Where the colours of a light come from. `title`: the book that gives them now; `others`: more books stand below and wait to be pressed. */
internal fun lightTold(light: LightChoice, title: String?, others: Boolean): String {
    if (light != LightChoice.Book) return t("app.settings.light.always")
    if (title == null) return t("app.settings.light.none")
    // The number of a volume stays beside its word.
    val name = title.replace(Regex(" (?=\\d)"), NBSP)
    return if (others) t("app.settings.light.others", "title" to name) else t("app.settings.light.alone", "title" to name)
}

/** "Тёмная, свет книги". */
internal fun lookTold(theme: Theme): String {
    if (theme.eink) return when (theme.mode) {
        ThemeMode.Dark -> t("app.settings.look.now.eink.dark")
        ThemeMode.Light -> t("app.settings.look.now.eink.light")
        ThemeMode.System -> t("app.settings.eink")
    }
    val (mode, light) = modeTold(theme.mode) to lightIn(theme.light)
    val black = theme.black && theme.mode != ThemeMode.Light
    return if (black) t("app.settings.look.now.black", "theme" to mode, "light" to light) else t("app.settings.look.now", "theme" to mode, "light" to light)
}

/** The name of a light as it stands inside of a line: "свет книги". */
private fun lightIn(light: LightChoice): String = when (light) {
    LightChoice.Book -> t("app.settings.light.book.in")
    LightChoice.Sea -> t("app.settings.light.sea.in")
    LightChoice.Forest -> t("app.settings.light.forest.in")
    LightChoice.Dusk -> t("app.settings.light.dusk.in")
    LightChoice.Lilac -> t("app.settings.light.lilac.in")
    LightChoice.Ember -> t("app.settings.light.ember.in")
    LightChoice.Moon -> t("app.settings.light.moon.in")
    LightChoice.Pearl -> t("app.settings.light.pearl.in")
}

internal fun modeTold(mode: ThemeMode): String = when (mode) {
    ThemeMode.Dark -> t("app.settings.theme.dark")
    ThemeMode.Light -> t("app.settings.theme.light")
    ThemeMode.System -> t("app.settings.theme.system")
}

/** "Spectral 19, поля обычные". */
internal fun pageTold(font: String, size: Float, margins: Float): String = t("app.settings.page.now", "font" to font, "size" to size.roundToInt(), "margins" to marginsIn(margins))

/** The same about the living page, for somebody who hears it. */
internal fun pageSpoken(size: Float, margins: Float): String = t("app.settings.page.spoken", "size" to size.roundToInt(), "margins" to marginsIn(margins))

/** "поля обычные", inside of a line. */
private fun marginsIn(margins: Float): String = when {
    margins < 0.85f -> t("app.settings.page.now.narrow.in")
    margins <= 1.2f -> t("app.settings.page.now.usual.in")
    else -> t("app.settings.page.now.wide.in")
}

/** "Страницы, изгиб". */
internal fun controlTold(scroll: Boolean, turn: TurnStyle): String = if (scroll) t("app.settings.mode.scroll") else t("app.settings.control.now", "turn" to when (turn) {
    TurnStyle.Curl -> t("app.settings.turn.curl.in")
    TurnStyle.Slide -> t("app.settings.turn.slide.in")
    TurnStyle.Cover -> t("app.settings.turn.cover.in")
    TurnStyle.Lift -> t("app.settings.turn.lift.in")
    TurnStyle.Fade -> t("app.settings.turn.fade.in")
    TurnStyle.None -> t("app.settings.turn.none.in")
})

internal fun turnTold(turn: TurnStyle): String = when (turn) {
    TurnStyle.Curl -> t("app.settings.turn.curl")
    TurnStyle.Slide -> t("app.settings.turn.slide")
    TurnStyle.Cover -> t("app.settings.turn.cover")
    TurnStyle.Lift -> t("app.settings.turn.lift")
    TurnStyle.Fade -> t("app.settings.turn.fade")
    TurnStyle.None -> t("app.settings.turn.none")
}

internal fun lockTold(lock: ScreenLock): String = when (lock) {
    ScreenLock.Free -> t("app.settings.screen.free")
    ScreenLock.Portrait -> t("app.settings.screen.upright")
    ScreenLock.Landscape -> t("app.settings.screen.lying")
}

/** "В вашем темпе", or the speed that was chosen. */
internal fun autoTold(follows: Boolean, speed: Int): String = if (follows) t("app.settings.auto.pace") else speedTold(speed)

/** "221 слово в минуту". */
internal fun speedTold(speed: Int): String = many("ui.speed", speed)

/** A phrase in its parts, for a number that is drawn larger than its words: what stands before it, the number, what stands behind it. In some languages there is something on both sides. */
internal fun apart(phrase: String, count: Int): Triple<String, String, String> {
    val number = grouped(count.toLong())
    return Triple(phrase.substringBefore(number, "").trim(), number, phrase.substringAfter(number).trim())
}

/** Several things after each other, as this language divides them: "Главы, Закладки, Поиск". */
internal fun listed(words: List<String>): String = words.reduceOrNull { all, one -> t("ui.list", "a" to all, "b" to one) }.orEmpty()

/**
 * Whether the last exchange went wrong. After a start of the program nothing is left of it but how it `went`.
 */
internal fun exchangeWrong(failed: Boolean, went: Went?): Boolean = failed || went != null && went.wrong

/** How the exchange stands, and as long as nothing is the matter how the last one went. */
internal fun cloudTold(signedIn: Boolean, refused: Boolean, syncing: Boolean, went: Went?, cloud: CloudKind = CloudKind.DROPBOX): String = when {
    !signedIn -> t("app.settings.cloud.now.out")
    refused -> t("cloud.refused", *named(cloud))
    syncing -> t("app.settings.cloud.now.busy")
    else -> went?.let { wentTold(it, cloud) } ?: t("app.settings.cloud.now.on")
}

/** "30 мин в день". */
internal fun goalTold(minutes: Int): String = if (minutes <= 0) t("app.settings.goal.none.short") else t("app.settings.goal.now", "time" to duration(minutes * 60.0))

internal fun moveTold(newer: String?, asks: Boolean): String = when {
    newer != null -> t("app.settings.version.newer", "version" to newer)
    asks -> t("app.settings.move.now.checks")
    else -> t("app.settings.move.now.checks.not")
}

/** The version that is installed, or a newer one and how far its `file` is: "Вышла версия 0.7.0" and "Сейчас установлена 0.6.0". `checked`: what the last look for one has found. */
internal fun versionTold(own: String, newer: String?, checked: Checked?, file: Fetched? = null): Pair<String, String?> = when {
    newer == null -> t("app.settings.version", "version" to own) to checked?.let(::checkedTold)
    file is Fetched.Coming -> t("app.settings.version.coming", "version" to newer) to if (file.got == 0L) t("app.settings.version.coming.hint") else fetchedTold(file.got, file.whole)
    file is Fetched.Ready -> t("app.settings.version.here", "version" to newer) to t("app.settings.version.here.hint")
    file is Fetched.Failed -> t("app.settings.version.failed", "version" to newer) to file.why
    // That there is a newer one is said already: once is enough. What went wrong since then is told.
    else -> t("app.settings.version.newer", "version" to newer) to if (checked is Checked.Failed) checkedTold(checked) else t("app.settings.version.newer.hint", "version" to own)
}

/** "100 %". */
internal fun percentTold(share: Float): String = t("ui.percent", "n" to (share * 100).roundToInt())

/** "1,45": always as many digits, or the number would jump under a running finger. [decimal] leaves out the last zeros, but knows the sign of the language before the tenths. */
internal fun decimalTold(value: Float, digits: Int = 2): String = String.format(Locale.ROOT, "%.${digits}f", value).replace('.', decimal(0.5)[1])

/** Brightness as the reader sees it: percent, or how much darker than the lowest. */
fun brightnessText(value: Float): String = t("ui.percent", "n" to if (value >= 0f) "${(value * 100).roundToInt()}" else "−${(-value * 100).roundToInt()}")

// ---- The papers of a page, by their light: they stand in the row of their brightness, not in the order they came to the app.

internal val LIGHT_PAPERS = listOf(
    ReaderTheme.White, ReaderTheme.Paper, ReaderTheme.Day, ReaderTheme.Light, ReaderTheme.Gray, ReaderTheme.Green, ReaderTheme.Sepia, ReaderTheme.Beige,
)
internal val DARK_PAPERS = listOf(
    ReaderTheme.Slate, ReaderTheme.Graphite, ReaderTheme.Night, ReaderTheme.Forest, ReaderTheme.Blue, ReaderTheme.Brown, ReaderTheme.Black,
)

/** The name under a small picture: one short word, or a narrow phone would cut it. `book`: the light of the program is that of the open book. */
internal fun paperTold(theme: ReaderTheme, book: Boolean = true): String = when (theme) {
    ReaderTheme.App -> if (book) t("app.settings.paper.book.short") else t("app.settings.paper.light.short")
    ReaderTheme.Black -> t("app.settings.paper.black.short")
    ReaderTheme.Blue -> t("app.settings.paper.blue.short")
    ReaderTheme.Brown -> t("app.settings.paper.brown.short")
    ReaderTheme.Forest -> t("app.settings.paper.forest.short")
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

/** The name of a font under its two letters: short ones for those of the system, by their `key`; the others have short names already, or those of their files. */
internal fun fontTold(key: String?, label: String): String = when (key) {
    "serif" -> t("app.settings.font.serif.short")
    "sans-serif" -> t("app.settings.font.sans.short")
    "monospace" -> t("app.settings.font.mono.short")
    "casual" -> t("app.settings.font.hand.short")
    else -> label
}
