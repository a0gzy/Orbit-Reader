package dev.orbit.reader.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import kotlin.math.floor

// The sizes of everything that is written about the open book. The buttons always stand at the same place, everything else grows upwards from
// there, and the name takes what is left above.

/** The smallest phones held upright: there everything is a little smaller, and groups and order of the shelf are in a drawer. */
internal val Frame.small: Boolean get() = scene == Scene.Phone && tools.height == 0f

/** The letters of the words in one frame. */
@Immutable
internal class SkyLetters(
    val origin: Float, val line: Float, val figure: Float, val about: Float,
    /** Height of the lamp button, and how far it stands above the foot of the box. */ val button: Float, val lift: Float,
    /** Distances: under the name, under the origin, under the chapter, above the buttons. */ val gaps: FloatArray,
    /** Origin and chapter may take so many lines each. */ val lines: Int,
    /** The numbers stand above their words, because side by side there is no room for both. */ val stacked: Boolean,
    /** Heights of the chapter and of the numbers under it. Both keep them whatever stands there, or everything above would jump from chapter to chapter. */
    val chapterHigh: Float, val factsHigh: Float,
    /** The origin has no room. */ val short: Boolean,
    /** Width for the name, and its letters from the largest to the smallest with the lines it may take in them. */ val wide: Float, val names: List<Pair<Float, Int>>,
    /** What stands beside the lamp button has room for words; otherwise its sign has to do. */ val aboutFits: Boolean, val homeFits: Boolean, val percentFits: Boolean,
    /** Beside "Добавить книгу" in an empty sky: room for the name of the clouds, or at least for their sign. */ val cloudsFit: Boolean, val cloudFits: Boolean,
    /** On the smallest phones that lie the lamp button has one word, and only the end of the book is told. */ val narrow: Boolean,
)

/** What the system makes of letters: the height of a style and the width of words, in dp. */
internal class Ruler(private val measurer: TextMeasurer, private val density: Density) {
    fun high(style: TextStyle, lines: Int = 1): Float = measurer.measure(List(lines) { "Ëy" }.joinToString("\n"), style, maxLines = lines).size.height / density.density
    fun wide(text: String, style: TextStyle): Float = measurer.measure(text, style, softWrap = false, maxLines = 1).size.width / density.density
}

/** Between two numbers side by side. */
internal const val SPACE = 18f

/** Between the lamp button and what stands beside it. */
internal const val BESIDE = 4f

/** The smallest letters of a name. */
private const val LEAST = 14f

internal fun chapterLetters(size: Float): TextStyle = titleLetters(size, FontWeight.Normal, size * 1.25f)

/** Very large letters stand close together, small ones need more air between their lines. */
internal fun nameLetters(size: Float): TextStyle = titleLetters(size, line = size * if (size >= 40f) 1.03f else if (size >= 27f) 1.1f else 1.16f)

private fun lettersOf(frame: Frame, ruler: Ruler, density: Density): SkyLetters {
    val box = frame.words
    val large = frame.scene == Scene.Wide && box.height >= 300f
    val small = frame.small
    val (origin, line, figure, about, button) = when (frame.scene) {
        Scene.Wide -> if (large) floatArrayOf(15.5f, 21f, 27f, 14.5f, 52f) else floatArrayOf(14.5f, 19f, 24f, 13.5f, 48f)
        Scene.Tall -> floatArrayOf(17f, 23f, 30f, 16f, 54f)
        Scene.Phone -> if (small) floatArrayOf(13f, 16f, 19f, 12.5f, 44f) else floatArrayOf(14f, 18f, 21f, 13f, 48f)
        Scene.Low -> floatArrayOf(13f, 16.5f, 21f, 13f, 46f)
    }
    val gaps = when (frame.scene) {
        Scene.Wide -> if (large) floatArrayOf(10f, 13f, 1f, 17f) else floatArrayOf(7f, 9f, 0f, 14f)
        Scene.Tall -> floatArrayOf(8f, 12f, 2f, 20f)
        Scene.Phone -> if (small) floatArrayOf(1f, 1f, -2f, 7f) else floatArrayOf(4f, 6f, -1f, 11f)
        Scene.Low -> floatArrayOf(5f, 5f, 2f, 11f)
    }
    // Under the buttons lies today with its lamp, and both need some air.
    val lift = when (frame.scene) { Scene.Wide -> 0f; Scene.Tall -> 6f; Scene.Phone -> if (small) 3f else 8f; Scene.Low -> 10f }
    val lines = if (frame.scene == Scene.Low) 2 else 1
    val figures = figureLetters(figure)
    val abouts = sayLetters(about)
    // By the longest that may come, or the words would jump from one order to the other under a running finger.
    val numbers = ruler.wide(span(59), figures) + ruler.wide(span(29 * 60 + 59), figures)
    val widest = numbers + ruler.wide(t("ui.to.chapter"), abouts) + ruler.wide(t("ui.to.book"), abouts) + 14f + SPACE
    val stacked = widest > box.width
    val facts = ruler.high(figures) + if (stacked) ruler.high(abouts) else 0f
    val chapter = ruler.high(chapterLetters(line), lines)
    fun room(short: Boolean) = box.height - button - lift - gaps.sum() - facts - chapter - if (short) 0f else ruler.high(sayLetters(origin), lines)
    // Where even a name of two lines in small letters would not fit the origin goes: the page about the book tells it.
    val short = room(false) < ruler.high(sayLetters(15f)) * 2
    val most = when (frame.scene) { Scene.Wide -> 76f; Scene.Tall -> 62f; Scene.Phone -> if (small) 38f else 42f; Scene.Low -> 46f }
    val room = room(short)
    fun linesIn(size: Float) = floor(room / with(density) { nameLetters(size).lineHeight.toDp().value } + 0.02f).toInt().coerceIn(1, 5)
    val names = generateSequence(most) { it - 0.5f }.takeWhile { it >= LEAST }.map { it to linesIn(it) }.toList()
    // What the lamp button leaves beside it with these words, its sign and its round ends.
    fun beside(words: String) = box.width - ruler.wide(words, sayLetters(if (frame.scene == Scene.Low) 15.5f else 18f, FontWeight.Bold)) - 32f - button - BESIDE
    // By the longest of the words that it may say to a book, see [actOf]: what stands beside it does not change its kind from one to the next.
    val acts = listOf(t("ui.begin"), t("ui.go.on"), t("ui.again"), t("ui.download"), t("app.library.sky.here.button"), t("app.library.sky.coming.button"))
    val free = acts.minOf { beside(it) }
    val left = free - 28f
    val first = beside(t("ui.add"))
    val percent = t("ui.percent", "n" to 99)
    val plain = sayLetters(15.5f)
    // From edge to edge of an upright tablet a long name is one thin line; in two it stands under the orbit. In half a screen the orbit is small, the words are not.
    val wide = if (frame.scene == Scene.Tall) (frame.r * 2.9f).coerceAtLeast(480f).coerceAtMost(box.width) else box.width
    return SkyLetters(
        origin, line, figure, about, button, lift, gaps, lines, stacked, chapter, facts, short, wide, names,
        ruler.wide(t("ui.about"), plain) <= left, ruler.wide(t("ui.return", "percent" to percent), plain) <= left,
        ruler.wide(percent, plain) + 27f <= left,
        maxOf(ruler.wide(t("cloud.name.dropbox"), plain), ruler.wide(t("app.cloud.all"), plain)) + 27f + 28f <= first, STEP - 4f <= first,
        narrow = free < 44f,
    )
}

@Composable
internal fun rememberSkyLetters(frame: Frame): SkyLetters {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(8)
    return remember(frame, density) { lettersOf(frame, Ruler(measurer, density), density) }
}

/** Large letters take no more height than their lines: what is added above and below them for tall signs would tear the words apart. */
internal fun Modifier.trimmed(extra: Int): Modifier = layout { measurable, constraints ->
    val words = measurable.measure(constraints.copy(minHeight = 0, maxHeight = Constraints.Infinity))
    layout(words.width, (words.height - extra).coerceAtLeast(0)) { words.place(0, -extra / 2) }
}
