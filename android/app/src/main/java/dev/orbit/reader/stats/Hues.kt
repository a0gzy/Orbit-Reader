package dev.orbit.reader.stats

import kotlin.math.cbrt
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

// Which colour a book has in the charts. Its palette comes from its cover and is the same in the library, on the shelf and in the
// reader (look/Tints.kt); of the three tones of that palette it takes the first one that none of its neighbours has.
// Plain arithmetic without Android; BookInks.kt makes the inks of the page from it.

/** Lightness, chroma and hue in OKLCH, the space in which equal steps look equal. */
data class Tone(val light: Float, val chroma: Float, val hue: Float)

/**
 * A palette in the charts, on the dark and on the light ground. The cloth of a spine is too dark for a thin column, so charts have
 * tones of their own in the same hue. They were computed (at least 0.088 in OKLab between any two of the first ones, 3:1 against the
 * ground) and then looked at beside real covers; change them together, not one by one.
 */
class ChartHue(
    val name: String, private val night: Tone, private val day: Tone,
    /** Lightness of the other two tones where the usual steps would meet another palette: by night, by day. */
    private val steps: List<Pair<Float, Float>>? = null,
) {
    /**
     * `shade` 1 and 2 are for the next books of the same palette. The second tone of a light one is darker and that of a dark one
     * lighter, the third goes the other way: so all of them stay between glaring and lost.
     */
    fun bar(dark: Boolean, shade: Int): Tone {
        val tone = if (dark) night else day
        if (shade == 0) return tone
        if (steps != null) return (if (dark) steps[0] else steps[1]).let { Tone(if (shade == 1) it.first else it.second, tone.chroma, tone.hue) }
        val light = tone.light > if (dark) 0.66f else 0.575f
        val by = when {
            shade == 1 -> if (light) -0.115f else 0.105f
            // Paper swallows what is still lighter: there the third tone is always a dark one.
            dark -> if (light) 0.09f else -0.09f
            else -> if (light) -0.215f else -0.11f
        }
        return Tone(tone.light + by, tone.chroma * if (by > 0) 0.88f else 0.92f, tone.hue)
    }

    /**
     * The bar a step brighter, for figures and marks of a book that is meant. One lightness for all hues would be simpler, but in
     * the dark it turns red into pink and blue into lavender: where the eye looks first, two books would look alike.
     */
    fun glow(dark: Boolean, shade: Int): Tone =
        if (dark) bar(true, shade).let { Tone((it.light + 0.08f).coerceAtLeast(0.645f), it.chroma * 1.05f, it.hue) } else Tone(0.57f, day.chroma * 1.08f, day.hue)
}

/** In the order of the palettes, see look/PaletteTable.kt. */
val CHART_HUES = listOf(
    ChartHue("garnet", Tone(0.610f, 0.146f, 21f), Tone(0.521f, 0.149f, 21f)),
    ChartHue("brick", Tone(0.686f, 0.133f, 48f), Tone(0.610f, 0.134f, 47f)),
    ChartHue("amber", Tone(0.745f, 0.138f, 82f), Tone(0.657f, 0.135f, 81f)),
    ChartHue("olive", Tone(0.622f, 0.109f, 113f), Tone(0.545f, 0.110f, 113f)),
    ChartHue("leaf", Tone(0.694f, 0.130f, 139f), Tone(0.611f, 0.136f, 139f)),
    ChartHue("emerald", Tone(0.598f, 0.117f, 165f), Tone(0.496f, 0.111f, 165f)),
    ChartHue("sea", Tone(0.649f, 0.094f, 206f), Tone(0.556f, 0.095f, 205f)),
    ChartHue("sky", Tone(0.727f, 0.105f, 236f), Tone(0.629f, 0.110f, 236f)),
    ChartHue("cobalt", Tone(0.600f, 0.144f, 264f), Tone(0.501f, 0.150f, 264f)),
    ChartHue("violet", Tone(0.675f, 0.131f, 295f), Tone(0.595f, 0.135f, 295f)),
    ChartHue("plum", Tone(0.590f, 0.142f, 325f), Tone(0.500f, 0.140f, 325f)),
    ChartHue("raspberry", Tone(0.709f, 0.127f, 355f), Tone(0.630f, 0.130f, 355f)),
    // Grey differs from grey by its lightness alone, so these two share out the steps: the second of graphite is the lightest, that of
    // coal the darkest, and the third is each time what the other one has already.
    ChartHue("graphite", Tone(0.714f, 0.014f, 245f), Tone(0.600f, 0.018f, 245f), listOf(0.820f to 0.505f, 0.692f to 0.370f)),
    ChartHue("coal", Tone(0.599f, 0.022f, 50f), Tone(0.470f, 0.022f, 50f), listOf(0.500f to 0.800f, 0.365f to 0.690f)),
)

/** How many tones a palette has in the charts. */
const val SHADES = 3

/** The colour of a book: its palette, which of the three tones it has in charts, and which of the two its cloth has on the shelf. */
data class HueChoice(val palette: Int, val shade: Int = 0, val cloth: Int = 0)

/** So many books lie between two that may look alike, or they get in each other's way in the charts. */
private const val REST = 8

/** Two colours nearer to each other than this look like one, side by side in a thin column. */
internal const val APART = 0.088f
/** So far apart they are still told from each other when something lies between them. */
private const val NEARLY = 0.07f

/** How far any two tones are from each other for the eye, by palette * [SHADES] + shade: in the light in which they are nearer. */
private val far: Array<FloatArray> by lazy {
    val (night, day) = listOf(true, false).map { dark -> CHART_HUES.flatMap { hue -> (0 until SHADES).map { rgb(hue.bar(dark, it)) } } }
    Array(night.size) { a -> FloatArray(night.size) { b -> minOf(apart(night[a], night[b]), apart(day[a], day[b])) } }
}

/**
 * Gives out the tones. `palettes` are those of all books in an order that does not change (the ones read earlier first), so
 * neighbours in the list are neighbours in the charts. A book takes the first tone of its palette that keeps apart from the books
 * shortly before it; when there is none, the one whose likeness lies farthest back. Only what came before decides: whatever is read
 * later, a book keeps its tone.
 */
fun chooseShades(palettes: List<Int>): List<Int> {
    val taken = ArrayList<Int>(palettes.size)
    for (palette in palettes) {
        // The nearest one first.
        val before = taken.takeLast(REST - 1).asReversed()
        /** How many books back the first one lies that this tone could be taken for. */
        fun alike(shade: Int, least: Float) = before.indexOfFirst { far[it][palette * SHADES + shade] < least }.let { if (it < 0) REST else it }
        val shade = (0 until SHADES).firstOrNull { alike(it, APART) == REST } ?: (0 until SHADES).maxBy { alike(it, NEARLY) }
        taken += palette * SHADES + shade
    }
    return taken.map { it % SHADES }
}

// ---- OKLab ------------------------------------------------------------------

private fun linear(channel: Int): Float {
    val c = channel / 255f
    return if (c <= 0.04045f) c / 12.92f else ((c + 0.055f) / 1.055f).pow(2.4f)
}

private fun gamma(value: Float): Float =
    if (value <= 0.0031308f) value * 12.92f else 1.055f * value.pow(1 / 2.4f) - 0.055f

/** Lightness and the two axes of colour of a packed colour, written into `out`. */
fun oklab(argb: Int, out: FloatArray) {
    val r = linear(argb shr 16 and 255)
    val g = linear(argb shr 8 and 255)
    val b = linear(argb and 255)
    val l = cbrt(0.41222146f * r + 0.53633255f * g + 0.051445995f * b)
    val m = cbrt(0.2119035f * r + 0.6806995f * g + 0.10739696f * b)
    val s = cbrt(0.08830246f * r + 0.28171885f * g + 0.6299787f * b)
    out[0] = 0.21045426f * l + 0.7936178f * m - 0.004072047f * s
    out[1] = 1.9779985f * l - 2.4285922f * m + 0.4505937f * s
    out[2] = 0.025904037f * l + 0.78277177f * m - 0.80867577f * s
}

/** How far two colours are from each other for the eye. */
fun apart(a: Int, b: Int): Float {
    val x = FloatArray(3).also { oklab(a, it) }
    val y = FloatArray(3).also { oklab(b, it) }
    return hypot(hypot(x[0] - y[0], x[1] - y[1]), x[2] - y[2])
}

/** The packed colour of a tone; what the screen cannot show loses chroma, not lightness or hue. */
fun rgb(tone: Tone): Int {
    var low = 0f
    var high = tone.chroma
    channels(tone, high)?.let { return it }
    repeat(16) {
        val middle = (low + high) / 2
        if (channels(tone, middle) != null) low = middle else high = middle
    }
    return channels(tone, low) ?: 0
}

private fun channels(tone: Tone, chroma: Float): Int? {
    val angle = Math.toRadians(tone.hue.toDouble())
    val a = chroma * cos(angle).toFloat()
    val b = chroma * sin(angle).toFloat()
    val l = (tone.light + 0.39633778f * a + 0.21580376f * b).pow(3)
    val m = (tone.light - 0.10556135f * a - 0.06385417f * b).pow(3)
    val s = (tone.light - 0.08948418f * a - 1.2914855f * b).pow(3)
    val red = 4.0767417f * l - 3.3077116f * m + 0.23096994f * s
    val green = -1.268438f * l + 2.6097574f * m - 0.34131938f * s
    val blue = -0.0041960863f * l - 0.7034186f * m + 1.7076147f * s
    if (minOf(red, green, blue) < -0.0004f || maxOf(red, green, blue) > 1.0004f) return null
    fun pack(value: Float) = (gamma(value.coerceIn(0f, 1f)) * 255f).roundToInt()
    return 255 shl 24 or (pack(red) shl 16) or (pack(green) shl 8) or pack(blue)
}
