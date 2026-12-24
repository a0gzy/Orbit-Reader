package dev.orbit.reader.reader

import androidx.compose.runtime.Immutable
import dev.orbit.reader.look.between
import dev.orbit.reader.look.soft
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.sqrt

// The horizon under the page as arithmetic: where a chapter lies on it, how high it stands, and which place of the book is seen where.
// All in dp, no Android here. A place in the book is counted in chapters: 11.4 is two fifths into the twelfth.

/**
 * The line of the horizon: a piece of a very large circle, `low` at both ends of the book and `rise` higher in the middle. `s` is a way
 * along the book, from its left end, measured level.
 */
@Immutable
internal class Horizon(val left: Float, val width: Float, val low: Float, val rise: Float) {
    val middle: Float = left + width / 2
    val radius: Float = (width * width / 4 + rise * rise) / (2 * rise)
    val centre: Float = low - rise + radius

    /** The place in the window, so high over the line: higher ones lie further out, as on a globe. */
    fun x(s: Float, high: Float = 0f): Float = middle + (left + s - middle) * (1 + high / radius)
    fun y(s: Float, high: Float = 0f): Float {
        val away = left + s - middle
        return centre - sqrt((radius * radius - away * away).coerceAtLeast(0f)) * (1 + high / radius)
    }

    // A step of this length bows by a twentieth of a dp: nobody sees that it is straight.
    private val step = sqrt(radius * 0.4f)

    /** In how many straight steps a piece of it is drawn. */
    fun steps(from: Float, to: Float): Int = ceil((to - from) / step).toInt().coerceAtLeast(1)
}

/** Heights over the line and widths along it. A finger is wider than an arrow: more rises under it here than on the PC. */
@Immutable
internal data class Measures(
    /** How high the chapters lie, how high they rise under a finger, and how high the one stands that is read. */
    val lies: Float = 10f, val rises: Float = 36f, val stands: Float = 33f,
    /** Chapters nearer to the finger than this rise with the one under it. */
    val wave: Float = 104f,
    /** Width of an opened chapter: its number has room. */
    val open: Float = 36f,
    /** A chapter as wide as this is no step but a way of its own: a press on it goes to its place and not to its beginning. */
    val broad: Float = 150f,
    /** The size of the lamp. */
    val lamp: Float = 7f,
)

/** The way of the lamp from one height to another. */
private const val ROLL = 9f

/** How much a chapter of this width is a step: 1 for the usual ones, 0 for one so wide that it would be a wall. */
internal fun slim(width: Float, broad: Float): Float = 1f - soft(width, 80f, broad + 60f)

/** Between two chapters, as part of the width of the one before it. Hundreds of them on a phone grow together, and part under the finger. */
internal fun gapOf(width: Float, chapters: Int): Float = ((width - 1.7f) * 0.45f).coerceIn(0f, if (chapters <= 60) 2f else 1.2f)

/** Width that a number takes in the narrow letters, with a little air. */
internal fun roomFor(figures: Int, size: Float): Float = figures * size * 0.43f + 3.5f

/** The chapters as they stand on the line in one frame. [stand] reckons them anew without making anything new, and only when something has moved. */
internal class Ranks(words: IntArray, width: Float, val measures: Measures) {
    private val lens = Lens(words, width, measures.open)
    val count: Int get() = lens.count
    val width: Float get() = lens.width

    /** How high each of them stands over the line. */
    val highs = FloatArray(count)

    private val stood = Risen()
    private var finger = Float.NaN
    private var glass = Float.NaN
    private var power = Float.NaN

    /** Counts the times they were laid anew: what was reckoned from them holds as long as this stays the same. */
    var stamp = 0
        private set

    /** See [Lens.lay]; `finger` is where the wave of raised chapters has its top. */
    fun stand(risen: Risen, finger: Float = 0f, glass: Float = 0f, power: Float = 0f) {
        // Without a glass nobody asks where it would be.
        val top = if (power > 0f) finger else 0f
        val middle = if (power > 0f) glass else 0f
        // Several ask for it in one frame: the drawing, the plate, the minutes.
        if (!stood.take(risen) && top == this.finger && middle == this.glass && power == this.power) return
        this.finger = top
        this.glass = middle
        this.power = power
        stamp++
        lens.lay(risen, middle, power)
        for (chapter in 0 until count) {
            val from = from(chapter)
            val to = to(chapter)
            val near = (1f - maxOf(from - top, top - to, 0f) / measures.wave).coerceAtLeast(0f)
            val slim = slim(to - from, measures.broad)
            val rises = (measures.rises - measures.lies) * power * near * near * (3f - 2f * near) * slim
            // One that fills half of the book is no block to stand up: it lifts itself a little.
            highs[chapter] = measures.lies + maxOf(rises, (measures.stands - measures.lies) * lens.standing(chapter) * between(0.16f, 1f, slim))
        }
    }

    fun standing(chapter: Int): Float = lens.standing(chapter)
    fun from(chapter: Int): Float = lens.edges[chapter]
    /** Its right edge, without the gap behind it. */
    fun to(chapter: Int): Float = lens.edges[chapter + 1].let { it - gapOf(it - lens.edges[chapter], count) }
    /** Its right edge with the gap: the left one of the next. */
    fun end(chapter: Int): Float = lens.edges[chapter + 1]
    fun middle(chapter: Int): Float = (from(chapter) + to(chapter)) / 2
    fun wide(chapter: Int): Float = to(chapter) - from(chapter)
    fun chapterAt(s: Float): Int = lens.chapterAt(s)

    /** Where a place of the book is seen. */
    fun s(place: Float): Float {
        val chapter = place.toInt().coerceIn(0, count - 1)
        return between(from(chapter), to(chapter), (place - chapter).coerceIn(0f, 1f))
    }

    /** The place of the book that is seen there. */
    fun place(s: Float): Float {
        val chapter = chapterAt(s)
        val wide = wide(chapter)
        return chapter + if (wide <= 0f) 0f else ((s - from(chapter)) / wide).coerceIn(0f, LAST)
    }

    /** How high the lamp stands there: it rolls up to a higher chapter and down from it, without a step. */
    fun highAt(s: Float): Float {
        var high = measures.lies
        var chapter = chapterAt(s - ROLL)
        while (chapter < count && lens.edges[chapter] <= s + ROLL) {
            val away = maxOf(lens.edges[chapter] - s, s - lens.edges[chapter + 1], 0f)
            high = maxOf(high, between(highs[chapter], measures.lies, soft(away, 0f, ROLL)))
            chapter++
        }
        return high
    }
}

/** The end of a chapter still belongs to it. */
internal const val LAST = 0.9995f

/** Every how many-th number stands below the line, as on a ruler: they stay `apart` from each other. A book of a few chapters is counted by ones or fives. */
internal fun rulerStep(chapters: Int, width: Float, apart: Float): Int =
    (if (chapters < 20) intArrayOf(1, 5, 10) else intArrayOf(10, 50, 100, 500)).firstOrNull { width / chapters.coerceAtLeast(1) * it >= apart } ?: 1000

/**
 * The middle of the way back on a book of this width: under the ring at the old place, but `beside` the percent of the lamp and not out of
 * the window. `half` is half of its width, `edge` how far it may reach over the ends of the book.
 */
internal fun wayBackAt(ring: Float, lamp: Float, width: Float, half: Float, beside: Float, edge: Float): Float {
    val low = half - edge
    val high = maxOf(width - half + edge, low)
    val near = when {
        abs(ring - lamp) >= beside -> ring
        ring < lamp -> lamp - beside
        else -> lamp + beside
    }.coerceIn(low, high)
    return when {
        abs(near - lamp) >= beside - 0.01f -> near
        // Between the lamp and the edge is no room for it.
        lamp + beside <= high -> lamp + beside
        lamp - beside >= low -> lamp - beside
        else -> if (high - lamp > lamp - low) high else low
    }
}
