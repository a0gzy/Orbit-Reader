package dev.orbit.reader.look

import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.pow
import kotlin.math.roundToInt

// What the program finds out about the picture of a cover, and which palette every book gets from it. Plain arithmetic, the same
// as in the PC program (palette.rs): one book has one colour on all devices.

/** What is seen on a cover. */
data class CoverMeasure(
    /** The strongest hue, degrees of OKLab. */
    val hue: Float,
    /** How much colour there is: 0 for a grey cover, about 80 for a strong blue one. */
    val colour: Float,
    /** Mean lightness, 0 to 1. */
    val light: Float,
    /** The busiest window of the picture, the part a spine shows: left, top and size as shares of the picture. */
    val left: Float, val top: Float, val size: Float,
) {
    /**
     * How much of the cover is seen when nothing else dims it. A light cover is a lamp of its own in a dark room: it is turned
     * down. The `open` one is the largest picture of the screen, so there a strong colour counts as light, too.
     */
    fun veil(open: Boolean): Float {
        val strong = if (open) (colour - 50f).coerceAtLeast(0f) * 0.003f else 0f
        return (1f - (light - 0.42f) * 0.9f - strong).coerceIn(0.75f, 1f)
    }

    fun write(): String = listOf(hue, colour, light, left, top, size).joinToString(" ")

    companion object {
        fun read(text: String?): CoverMeasure? {
            val n = text?.split(' ')?.map { it.toFloatOrNull() ?: return null } ?: return null
            return if (n.size == 6) CoverMeasure(n[0], n[1], n[2], n[3], n[4], n[5]) else null
        }
    }
}

/** A book that needs a palette; `measure` is null without a cover. */
class Volume(val id: String, val title: String, val series: String?, val number: Float?, val measure: CoverMeasure?)

/** The colours of a book: a row of [PALETTES], and which of the two tones of cloth its spine has. */
data class Tint(val palette: Int, val tone: Int, val measure: CoverMeasure?) {
    val night: Night get() = Night.ofBook(palette)
}

/** A cover with less colour than this has no hue of its own. */
private const val GREY = 1.2f

/** A number that a name always has: heights and faces of spines, colours of books without a cover. */
internal fun nameHash(text: String): UInt {
    var h = 2_166_136_261u
    var at = 0
    while (at < text.length) {
        val sign = text.codePointAt(at)
        h = (h xor sign.toUInt()) * 16_777_619u
        at += Character.charCount(sign)
    }
    h = h xor (h shr 15)
    h *= 2_246_822_507u
    return h xor (h shr 13)
}

private fun turn(a: Float, b: Float): Float = (abs(a - b) % 360f).let { minOf(it, 360f - it) }

/** Palettes from the best to the worst for one book; without a cover its name decides. */
private fun order(book: Volume): List<Int> {
    val seen = book.measure ?: return listOf((nameHash(book.series ?: book.title) % HUES.toUInt()).toInt()) + (0 until HUES)
    val greys = (HUES until PALETTES.size).toList()
    if (seen.colour < GREY) return if (seen.light >= 0.45f) greys else greys.reversed()
    return (0 until HUES).sortedBy { turn(PALETTES[it].hue!!, seen.hue) }
}

/**
 * Gives every book its palette. A volume takes the best one that the previous two volumes of its series did not take; when that
 * one would be more than 60 degrees away, only the previous volume counts. So no two neighbours on the shelf look the same.
 */
internal fun givePalettes(books: List<Volume>): Map<String, Int> {
    val given = HashMap<String, Int>()
    for (book in books) if (book.series.isNullOrEmpty()) given[book.id] = order(book)[0]
    for (series in books.filter { !it.series.isNullOrEmpty() }.groupBy { it.series }.values) {
        val last = ArrayList<Int>()
        for (book in series.sortedBy { it.number ?: 0f }) {
            val order = order(book)
            val recent = last.takeLast(2)
            fun near(palette: Int): Boolean {
                val hue = PALETTES[palette].hue ?: return true
                return book.measure == null || turn(hue, book.measure.hue) <= 60f
            }
            val choice = order.firstOrNull { it !in recent && near(it) } ?: order.firstOrNull { it != last.lastOrNull() } ?: order[0]
            given[book.id] = choice
            last += choice
        }
    }
    return given
}

/** Which tone a spine takes: odd volumes the first, even ones the second, a book without a number by its title. */
internal fun clothTone(title: String, number: Float?): Int = if (number != null) (number.toInt() + 1).mod(2) else (nameHash(title) % 2u).toInt()

internal const val MEASURED_WIDTH = 96
internal const val MEASURED_HEIGHT = 144

/** Looks at a cover of 96 x 144 pixels: its hue, its colour, its light and its busiest window. */
internal fun measureCover(pixels: IntArray): CoverMeasure {
    val w = MEASURED_WIDTH
    val h = MEASURED_HEIGHT
    val votes = FloatArray(72)
    var colour = 0f
    val lights = FloatArray(w * h)
    val chromas = FloatArray(w * h)
    val lab = FloatArray(3)
    for (at in 0 until w * h) {
        toLab(pixels[at], lab)
        val chroma = hypot(lab[1], lab[2])
        lights[at] = lab[0]
        chromas[at] = chroma
        if (chroma >= 0.022f && lab[0] >= 0.1f) {
            val weight = (chroma - 0.018f).pow(1.35f) * if (lab[0] > 0.25f) 1f else 0.6f
            colour += weight
            votes[((Math.toDegrees(atan2(lab[2], lab[1]).toDouble()) + 360) % 360 / 5).toInt() % 72] += weight
        }
    }
    val smooth = FloatArray(72) { i -> (-4..4).sumOf { k -> (votes[(i + k + 72) % 72] * exp(-(k * k) / 6f)).toDouble() }.toFloat() }
    var best = 0
    for (i in 1 until 72) if (smooth[i] > smooth[best]) best = i
    val count = (w * h).toFloat()
    val (left, top, size) = busiest(lights, chromas, w, h)
    return CoverMeasure(best * 5 + 2.5f, colour / count * 1000f, lights.sum() / count, left, top, size)
}

/** The window with the most to see in it: colour and edges, not empty rows, rather in the middle, and away from the title at the foot. */
private fun busiest(lights: FloatArray, chromas: FloatArray, w: Int, h: Int): Triple<Float, Float, Float> {
    val energy = FloatArray(w * h) { i ->
        val step = if (i % w > 0 && i >= w) abs(lights[i] - lights[i - 1]) + abs(lights[i] - lights[i - w]) else 0f
        chromas[i] * 1.6f + step
    }
    val mean = energy.sum() / (w * h)
    var best = -1f
    var found = Triple(0.24f, 0.24f, 0.52f)
    for (share in floatArrayOf(0.52f, 0.4f)) {
        val wide = (w * share).roundToInt()
        val high = (h * share).roundToInt()
        for (y in 20..h - 34 - high step 2) for (x in 4..w - 4 - wide step 2) {
            var sum = 0f
            var dead = 0f
            for (v in 0 until high step 2) {
                var row = 0f
                for (u in 0 until wide step 2) row += energy[(y + v) * w + x + u]
                row /= wide / 2f
                sum += minOf(row, mean * 3f)
                if (row < mean * 0.35f) dead++
            }
            val rows = high / 2f
            fun off(at: Int, size: Int, middle: Float, whole: Int) = abs(at + size / 2f - middle) / (whole / 2f)
            val score = sum / rows * (if (share > 0.5f) 1f else 0.92f) * (1f - 1.6f * dead / rows) *
                (1f - 0.25f * off(x, wide, w / 2f, w) - 0.35f * off(y, high, h * 0.47f, h))
            if (score > best) {
                best = score
                found = Triple(x / w.toFloat(), y / h.toFloat(), share)
            }
        }
    }
    return found
}

private fun toLab(argb: Int, out: FloatArray) {
    fun linear(shift: Int) = ((argb ushr shift and 255) / 255f).let { if (it <= 0.04045f) it / 12.92f else ((it + 0.055f) / 1.055f).pow(2.4f) }
    val r = linear(16)
    val g = linear(8)
    val b = linear(0)
    val l = cbrt(0.41222147f * r + 0.53633254f * g + 0.051445994f * b)
    val m = cbrt(0.2119035f * r + 0.6806995f * g + 0.10739696f * b)
    val s = cbrt(0.08830246f * r + 0.28171884f * g + 0.6299787f * b)
    out[0] = 0.21045426f * l + 0.7936178f * m - 0.004072047f * s
    out[1] = 1.9779985f * l - 2.4285922f * m + 0.4505937f * s
    out[2] = 0.025904037f * l + 0.78277177f * m - 0.80867577f * s
}

private val GREYS by lazy { ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) }) }

/** On e-ink covers are seen in greys wherever they are: nothing else has a colour there. */
fun coverFilter(eink: Boolean): ColorFilter? = if (eink) GREYS else null
