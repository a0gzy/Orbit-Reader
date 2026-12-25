package dev.orbit.reader.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.tied
import kotlin.math.floor
import kotlin.math.roundToInt

// The name of a book in the largest letters for which its place has room: large in the sky, small beside a neighbour. The system tears a word
// that is wider than its line in the middle and tells nobody. So every piece of a name in which no line may end is measured here first.

/** Holds both halves of a word with a hyphen together, or lets a line end between them: some systems do the one by themselves, some the other. Nobody sees these signs. */
private const val JOINER = "\u2060"
private const val PARTER = "\u200B"
private val HYPHEN = Regex("(?<=\\p{L})-(?=\\p{L})")
private val AFTER_SPACE = Regex("(?<= )")
private val AFTER_BOTH = Regex("(?<= )|(?<=\\p{L}-)(?=\\p{L})")
private val DASH = Regex(" ([—–]) ")

/** For the sake of its hyphens a name may lose so much of its size, not more. */
private const val WORTH = 0.8f

/** Kerning and rounding: what was reckoned piece by piece is a little wider as a line. */
private const val SPARE = 0.993f

/** Small words stay with the one they belong to, and no line begins with a dash. */
internal fun bound(name: String): String = tied(name.trim()).replace(DASH, "$NBSP$1 ")

/** The pieces between which a line may end, each with the space behind it. `whole`: also a word with a hyphen is one piece. */
internal fun clumps(text: String, whole: Boolean): List<String> = text.split(if (whole) AFTER_SPACE else AFTER_BOTH).filter { it.isNotBlank() }

/** A name as it goes into its place: in `text` is what keeps its words whole, `size` is that of its letters, `lines` how many it may take. `cut`: something of it is missing. */
@Immutable
internal data class Written(val text: String, val size: Float, val lines: Int, val cut: Boolean = false)

/**
 * `sizes`: letters from the largest to the smallest, with the lines a name may take in them. `width` measures a piece in letters of a size, in the unit
 * of `room`. The last size takes any name, a too long one ends in dots; a word that is too wide even then is cut short, for dots are seen and a torn word is only strange.
 */
internal fun written(name: String, room: Float, sizes: List<Pair<Float, Int>>, width: (String, Float) -> Float): Written {
    val text = bound(name)
    val spared = room * SPARE
    fun lines(clumps: List<String>, size: Float): Int {
        val space = width(" ", size)
        var count = 1
        var x = 0f
        for (clump in clumps) {
            val wide = width(clump.trimEnd(' '), size)
            if (wide > spared) return Int.MAX_VALUE
            if (x > 0f && x + wide > spared) {
                count++
                x = 0f
            }
            x += wide + if (clump.endsWith(' ')) space else 0f
        }
        return count
    }
    fun largest(clumps: List<String>) = sizes.firstOrNull { (size, most) -> lines(clumps, size) <= most }
    val whole = clumps(text, whole = true)
    val parts = clumps(text, whole = false)
    val held = largest(whole)
    val free = if (parts.size == whole.size) held else largest(parts)
    if (held != null && held.first >= free!!.first * WORTH) return Written(text.replace(HYPHEN, "-$JOINER"), held.first, held.second)
    if (free != null) return Written(text.replace(HYPHEN, "-$PARTER"), free.first, free.second)
    val (least, most) = sizes.last()
    fun cut(clump: String): String {
        val word = clump.trimEnd(' ')
        if (width(word, least) <= spared) return clump
        var long = word.length - 1
        while (long > 1 && width(word.take(long) + "…", least) > spared) long--
        return word.take(long) + "…" + if (clump.endsWith(' ')) " " else ""
    }
    return Written(parts.joinToString("", transform = ::cut).replace(HYPHEN, "-$PARTER"), least, most, cut = true)
}

/** Whether a line that ends here ends within a word. */
internal fun tears(text: String, end: Int): Boolean =
    end in 1 until text.length && text[end - 1].let { it.isLetterOrDigit() || it == '’' } && text[end].let { it.isLetterOrDigit() || it == '’' }

private fun TextLayoutResult.isTorn(text: String): Boolean = (0 until lineCount - 1).any { tears(text, getLineEnd(it)) }

/** Measures every piece once, in large letters; other sizes are reckoned from that. The larger ones are of a lighter cut, so they have widths of their own. */
private class Scale(private val measurer: TextMeasurer, private val density: Density) {
    private val known = HashMap<Pair<String, FontWeight?>, Float>()
    fun wide(text: String, style: TextStyle): Float {
        val em = known.getOrPut(text to style.fontWeight) {
            val large = style.copy(fontSize = LARGE.sp, lineHeight = LARGE.sp)
            fun wide(text: String) = measurer.measure(text, large, softWrap = false, maxLines = 1).size.width.toFloat()
            // A space on its own is measured as nothing.
            (if (text == " ") wide("n${NBSP}n") - wide("nn") else wide(text)) / with(density) { LARGE.sp.toPx() }
        }
        return em * with(density) { style.fontSize.toPx() }
    }
}

private const val LARGE = 100f

/**
 * A name as it is laid out: `extra` is what Compose adds above the first and below the last line. `wide` is the length of its longest line and `air` what is empty
 * above its capitals, both in dp: a finger there means nothing. `cut`: it ends in dots.
 */
@Immutable
internal class Named(
    val text: String, val style: TextStyle, val lines: Int, val extra: Int = 0, val wide: Float = 0f, val air: Float = 0f, val cut: Boolean = false,
)

/** How high the capitals of the serif letters are, as a part of their size. */
private const val CAPITALS = 0.66f

/** `room` in dp; `sizes` as [written] takes them. */
@Composable
internal fun rememberNamed(name: String, room: Float, sizes: List<Pair<Float, Int>>, letters: (Float) -> TextStyle): Named {
    val measurer = rememberTextMeasurer(1)
    val density = LocalDensity.current
    return remember(name, room, sizes, density) {
        val scale = Scale(measurer, density)
        val wide = with(density) { room.dp.toPx() }
        fun laid(text: String, size: Float, lines: Int) = measurer.measure(text, letters(size), constraints = Constraints(maxWidth = floor(wide).toInt().coerceAtLeast(1)), maxLines = lines)
        var name = written(name, wide, sizes) { text, size -> scale.wide(text, letters(size)) }
        var laid = laid(name.text, name.size, name.lines)
        // What the system makes of it has the last word.
        for (smaller in sizes.filter { it.first < name.size }.take(8)) {
            if (!laid.hasVisualOverflow && !laid.isTorn(name.text)) break
            name = name.copy(size = smaller.first, lines = smaller.second)
            laid = laid(name.text, name.size, name.lines)
        }
        val style = letters(name.size)
        val extra = measurer.measure("Ë", style).size.height - with(density) { style.lineHeight.toPx() }
        val longest = (0 until laid.lineCount).maxOf { laid.getLineRight(it) - laid.getLineLeft(it) }
        val air = (laid.firstBaseline - CAPITALS * with(density) { style.fontSize.toPx() }).coerceAtLeast(0f)
        Named(name.text, style, name.lines, extra.roundToInt().coerceAtLeast(0), longest / density.density, air / density.density, name.cut || laid.hasVisualOverflow)
    }
}
