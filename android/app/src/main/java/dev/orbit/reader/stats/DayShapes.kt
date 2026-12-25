package dev.orbit.reader.stats

import dev.orbit.reader.say.pick
import dev.orbit.reader.say.t
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.asin
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot

// Arithmetic of a day and its hours: the dial, the columns, the ribbon of the month, the diary.
// Times are hours since midnight, angles are degrees clockwise from the top. No Android here.

const val HOURS = 24

/** Where a time stands on the dial: midnight at the top, six in the morning on the right. */
fun dialAngle(time: Float): Float = time / HOURS * 360f

/** The time in the direction of a point seen from the centre, from 0 up to 24. */
fun dialTime(x: Float, y: Float): Float {
    val turn = atan2(x, -y) / (2 * PI.toFloat())
    return ((if (turn < 0) turn + 1 else turn) * HOURS) % HOURS
}

/** The time to turn the hand to so that it takes the shorter way: `to`, or the same time a day earlier or later. */
fun shorterWay(from: Float, to: Float): Float {
    val ahead = (to - from).mod(24f)
    return from + if (ahead > 12f) ahead - 24f else ahead
}

/** How light it is outside, 0 at night and 1 around noon: nobody's sunrise, but everybody's idea of a day. */
fun daylight(time: Float): Float {
    val sun = cos((time - 13f) / 12f * PI.toFloat())
    val up = ((sun + 0.2f) / 0.9f).coerceIn(0f, 1f)
    return up * up * (3 - 2 * up)
}

/** How much the low sun colours a time, in the morning and in the evening: 0 to 1. */
fun twilight(time: Float): Float {
    val near = 1f - minOf(abs(time - 7f), abs(time - 19.5f)) / 2.6f
    val up = near.coerceIn(0f, 1f)
    return up * up * (3 - 2 * up)
}

/**
 * By how many degrees the edge of a sector is turned at this radius, so that the gap to its
 * neighbour stays equally wide from the centre to the rim.
 */
fun edgeTurn(gap: Float, radius: Float): Float =
    if (radius <= gap / 2) 90f else Math.toDegrees(asin(gap / 2 / radius).toDouble()).toFloat()

/**
 * Whether a finger that started at `x`, `y` (seen from the centre) and went `dx`, `dy` turns the dial.
 * Sideways it always does, along the ring too, but not straight up or down: that scrolls the page.
 */
fun turnsDial(x: Float, y: Float, dx: Float, dy: Float): Boolean {
    if (abs(dx) > abs(dy)) return true
    val way = hypot(dx, dy)
    val from = hypot(x, y)
    if (way == 0f || from == 0f) return false
    val along = abs(-y * dx + x * dy) / (way * from)
    return along > 0.87f && abs(dx) > abs(dy) * 0.47f
}

/** Hours in a row with one book, `book` by its place in the report: from 20 to 23 is "20–23 ч". */
data class Sitting(val book: Int, val from: Int, val to: Int, val seconds: Double, val words: Long)

/**
 * The day as a diary: who was read from when to when. `seconds` and `words` go by hour and then by
 * book. A book opened for less than a minute is left out, unless nothing else was read.
 */
fun sittings(seconds: List<List<Double>>, words: List<List<Long>>): List<Sitting> {
    val books = seconds.maxOfOrNull { it.size } ?: 0
    val all = ArrayList<Sitting>()
    for (book in 0 until books) {
        var from = -1
        for (hour in 0..seconds.size) {
            val read = (seconds.getOrNull(hour)?.getOrNull(book) ?: 0.0) > 0
            if (read && from < 0) from = hour
            if (!read && from >= 0) {
                all += Sitting(
                    book, from, hour, (from until hour).sumOf { seconds[it][book] },
                    (from until hour).sumOf { words.getOrNull(it)?.getOrNull(book) ?: 0L }
                )
                from = -1
            }
        }
    }
    return all.filter { it.seconds >= 60 }.ifEmpty { all }.sortedWith(compareBy({ it.from }, { it.to }, { it.book }))
}

/** What people call this time of the day. */
fun partOfDay(hour: Int): String = pick("app.charts.day.parts", if (hour < 5) 0 else if (hour < 12) 1 else if (hour < 17) 2 else 3)

/** The hours of a sitting are named after the one in its middle. */
fun Sitting.partOfDay(): String = partOfDay((from + to - 1) / 2)

/** Facts that are heard or read one after the other, "35 мин, 8 200 слов", with the comma of the language. An empty one says nothing. */
internal fun saidTogether(facts: List<String>): String =
    facts.filter { it.isNotEmpty() }.reduceOrNull { said, fact -> t("ui.list", "a" to said, "b" to fact) }.orEmpty()

/** A book on the ribbon of the month: days `from`..`to` by their place in the month, `days` are those with reading. */
data class Stretch(val book: Int, val from: Int, val to: Int, val days: List<Int>, val lane: Int)

/**
 * Which book was read when. A pause longer than `pause` days ends a stretch. Stretches lie in as few
 * lanes as possible; a book begun on the day the one before was finished goes on in the same lane.
 */
fun stretches(byDay: List<List<Double>>, pause: Int = 6): List<Stretch> {
    val books = byDay.maxOfOrNull { it.size } ?: 0
    val loose = ArrayList<Stretch>()
    for (book in 0 until books) {
        val days = byDay.indices.filter { (byDay[it].getOrNull(book) ?: 0.0) >= 60 }
        var run = ArrayList<Int>()
        for (day in days) {
            if (run.isNotEmpty() && day - run.last() > pause + 1) {
                loose += Stretch(book, run.first(), run.last(), run, 0)
                run = ArrayList()
            }
            run += day
        }
        if (run.isNotEmpty()) loose += Stretch(book, run.first(), run.last(), run, 0)
    }
    val ends = ArrayList<Int>()
    return loose.sortedWith(compareBy({ it.from }, { -it.to }, { it.book })).map { stretch ->
        // A stretch of a single day needs the whole of it, longer ones can share their edge.
        val lane = ends.indexOfFirst { it < stretch.from || (it == stretch.from && stretch.to > stretch.from) }
            .let { if (it < 0) ends.size else it }
        if (lane == ends.size) ends += stretch.to else ends[lane] = stretch.to
        stretch.copy(lane = lane)
    }
}

/**
 * Places of the days under the columns and on the ribbon: both use the same, so a book lies exactly
 * under its days. In a month a little air parts the weeks.
 */
class Slots(count: Int, firstWeekday: Int, width: Float, air: Float) {
    private val breaks = IntArray(count) { (it + firstWeekday) / 7 }
    val width: Float = (width - (breaks.lastOrNull() ?: 0) * air) / count.coerceAtLeast(1)
    private val lefts = FloatArray(count) { it * this.width + breaks[it] * air }
    val count: Int get() = lefts.size

    fun left(index: Int): Float = lefts[index]
    fun right(index: Int): Float = lefts[index] + width
    fun center(index: Int): Float = lefts[index] + width / 2

    /** The day nearest to this place. */
    fun at(x: Float): Int = lefts.indices.minByOrNull { abs(center(it) - x) } ?: 0
}

/** What the top of the columns stands for: the goal stays in sight, and four minutes do not look like a feat. */
fun columnsTop(most: Double, goal: Double, least: Double): Double = maxOf(most, goal * 1.25, least)

/** A book in a column by its place in the report, -1 for several books together, and how high it is. */
data class Layer(val book: Int, val high: Float)

/**
 * What was read of every book as the pieces of a column `high` pixels high, from the foot up. Books that would only be
 * stripes thinner than `least` lie on top together; if even together they are a stripe, the others share their place.
 * The lit book, `first`, lies at the foot, so that its columns can be compared, and is seen in any case.
 */
fun stacked(parts: List<Double>, high: Float, least: Float, first: Int = -1): List<Layer> {
    val whole = parts.sum()
    if (whole <= 0) return listOf(Layer(-1, high))
    fun tall(index: Int) = (parts[index] / whole * high).toFloat()
    val (thin, thick) = parts.indices.filter { parts[it] > 0 }.partition { it != first && tall(it) < least }
    val pieces = thick.sortedBy { it != first }.map { Layer(it, tall(it).coerceAtLeast(least)) }.toMutableList()
    val rest = thin.sumOf { tall(it).toDouble() }.toFloat()
    if (rest >= least || pieces.isEmpty()) pieces += Layer(-1, rest)
    val sum = pieces.sumOf { it.high.toDouble() }.toFloat()
    return pieces.map { it.copy(high = it.high / sum * high) }
}

/**
 * The foot of words that would like to stand at `foot`, lifted so that none of these level edges runs through them. Heights
 * over the ground; `air` is left between an edge and the words.
 */
fun clearOf(foot: Float, high: Float, air: Float, edges: List<Float>): Float =
    edges.sorted().fold(foot) { at, edge -> if (edge > at - air && edge < at + high + air) edge + air else at }

/**
 * A place for words above a line: the days, `need` in a row, whose columns stay under `limit`.
 * The latest ones win, for in the present period they are still empty. Null when there is no such place.
 */
fun quietDays(values: List<Float>, limit: Float, need: Int): Int? =
    (values.size - need downTo 0).firstOrNull { start -> (start until start + need).all { values[it] < limit } }
