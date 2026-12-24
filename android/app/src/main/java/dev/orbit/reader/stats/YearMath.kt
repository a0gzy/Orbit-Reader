package dev.orbit.reader.stats

import java.time.LocalDate
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.math.sqrt

// Arithmetic of the ring of the year: which day stands where, and which day a finger means. No Android here.

/**
 * The days of a year in columns of weeks from Monday to Sunday. The first and the last column are cut, so there are
 * 53 of them, and 54 in a leap year that begins on a Sunday.
 */
class YearGrid(val year: Int) {
    private val start: LocalDate = LocalDate.of(year, 1, 1)
    /** The weekday of 1 January, 0 for Monday. */
    val offset: Int = start.dayOfWeek.value - 1
    val days: Int = start.lengthOfYear()
    val weeks: Int = (offset + days + 6) / 7
    /** The first day of every month, and the end of the year. */
    private val starts = IntArray(13) { if (it == 12) days else LocalDate.of(year, it + 1, 1).dayOfYear - 1 }

    /** The place of a date in the year, 0 for 1 January; outside of 0 until [days] for another year. */
    fun index(date: Int): Int = daysBetween(numberOf(start), date)
    fun date(index: Int): Int = numberOf(start.plusDays(index.toLong()))
    fun week(index: Int): Int = (offset + index) / 7
    fun row(index: Int): Int = (offset + index) % 7
    /** The day in this column and row; it may lie outside of the year. */
    fun indexAt(week: Int, row: Int): Int = week * 7 + row - offset
    /** The place of the first day of a month, 1 to 12; 13 gives the end of the year. */
    fun monthStart(month: Int): Int = starts[month - 1]
    fun monthOf(index: Int): Int = (1..11).firstOrNull { index < starts[it] } ?: 12
}

/**
 * Where the pieces of the ring lie: radii in pixels from the centre, angles in degrees clockwise from the top. At the
 * top stays a gap: there the year ends and begins, and the names of the weekdays find room.
 */
class YearRingShape(val weeks: Int, val inner: Float, val outer: Float, val gap: Float = 14f) {
    val row: Float = (outer - inner) / 7
    val step: Float = (360 - gap) / weeks

    fun angle(week: Float): Float = gap / 2 + week * step

    /** How many weeks along the ring a point lies; below 0 and above [weeks] in the gap. */
    fun weekAt(dx: Float, dy: Float): Float {
        val turn = Math.toDegrees(atan2(dx, -dy).toDouble()).toFloat()
        return ((if (turn < 0) turn + 360 else turn) - gap / 2) / step
    }

    /** How many rows from the inner edge of the ring a point lies. */
    fun rowAt(dx: Float, dy: Float): Float = (hypot(dx, dy) - inner) / row
}

/** How wide a line may be inside of a circle when its farther edge lies so far from the middle. */
fun chordAt(radius: Float, far: Float): Float = if (abs(far) >= radius) 0f else 2 * sqrt(radius * radius - far * far)

/**
 * Lines under the large number in the middle of a circle, all of it centred there: the first wording of every line that keeps inside of the circle
 * with `air` on both sides, as many lines as do. `words` are the widths of the wordings by lines, the longest first; gives the choice for every line
 * that is written. A line that would cross the circle is left out, and all after it.
 */
fun linesInCircle(radius: Float, number: Float, line: Float, words: List<List<Float>>, air: Float): List<Int> {
    for (count in words.size downTo 1) {
        val top = -(number + line * count) / 2 + number
        val choice = (0 until count).map { at -> words[at].indexOfFirst { it + 2 * air <= chordAt(radius, maxOf(abs(top + line * at), abs(top + line * (at + 1)))) } }
        if (choice.none { it < 0 }) return choice
    }
    return emptyList()
}

fun ringX(radius: Float, angle: Float): Float = radius * sin(Math.toRadians(angle.toDouble())).toFloat()
fun ringY(radius: Float, angle: Float): Float = -radius * cos(Math.toRadians(angle.toDouble())).toFloat()

/** The cell under a finger, as week * 7 + row; a finger beside the ring means the nearest edge of it. */
fun ringCell(along: Float, across: Float, weeks: Int): Int =
    along.toInt().coerceIn(0, weeks - 1) * 7 + across.toInt().coerceIn(0, 6)

/**
 * The cell a moving finger means, when it was on `cell` before. It lets go of a week only when it is well inside the
 * next one, and of a weekday later still: a hand that runs along the ring wavers across it, and the weekday would
 * flicker. In the gap at the top the finger stays at the end it came from.
 */
fun followRing(cell: Int, along: Float, across: Float, weeks: Int): Int {
    val week = cell / 7
    val row = cell % 7
    val place = when {
        along < 0 && week > weeks / 2 -> weeks - 0.5f
        along > weeks && week < weeks / 2 -> 0.5f
        else -> along.coerceIn(0f, weeks - 0.01f)
    }
    val level = across.coerceIn(0f, 6.99f)
    val nextWeek = if (abs(place - (week + 0.5f)) > 0.62f) place.toInt() else week
    val nextRow = if (abs(level - (row + 0.5f)) > 1.1f) level.toInt() else row
    return nextWeek * 7 + nextRow
}

/**
 * The ring opens under a finger: weeks near `focus` grow wider at the cost of the ones around them, and further than
 * `reach` weeks away nothing moves. Takes a place along the ring in weeks and gives where it is drawn. `power` 0
 * leaves everything where it is, 1.6 makes the middle 2.6 times as wide.
 */
fun ringLens(place: Float, focus: Float, power: Float, reach: Float, weeks: Int): Float {
    val way = place - focus
    if (power <= 0f || way == 0f) return place
    // Near the ends of the year there is less room on one side; the ends themselves stay where they are.
    val room = if (way < 0) minOf(reach, focus) else minOf(reach, weeks - focus)
    if (room <= 0f || abs(way) >= room) return place
    val part = abs(way) / room
    return focus + (if (way < 0) -room else room) * (power + 1) * part / (power * part + 1)
}

private val NICE_MINUTES = listOf(1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 90, 120, 150, 180, 240, 300, 420, 600)

/**
 * Bounds in minutes between the four shades of the ring. Unlike the scale of a calendar they follow the days of this
 * year: the lightest shade is for the one day in ten that was long, or the ring would be all of one colour for a person
 * who reads a lot.
 */
fun ringScale(seconds: List<Double>): List<Int> {
    val read = seconds.filter { it >= 60 }.sorted()
    if (read.isEmpty()) return listOf(15, 30, 60)
    val bounds = ArrayList<Int>()
    for (share in listOf(0.3, 0.62, 0.9)) {
        val minutes = read[((read.size - 1) * share).toInt()] / 60
        var at = NICE_MINUTES.indices.minBy { abs(NICE_MINUTES[it] / minutes - 1).coerceAtMost(9.0) }
        // Every shade needs a stretch of its own, also when all days are alike.
        while (bounds.isNotEmpty() && NICE_MINUTES[at] <= bounds.last() && at < NICE_MINUTES.lastIndex) at++
        bounds += maxOf(NICE_MINUTES[at], (bounds.lastOrNull() ?: 0) + 1)
    }
    return bounds
}
