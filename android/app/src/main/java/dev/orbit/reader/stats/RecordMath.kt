package dev.orbit.reader.stats

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor

// Arithmetic of the records and of the line of speed. No Android here.

/** A row of days with reading; both ends belong to it. */
data class DayRun(val from: Int, val to: Int, val days: Int)

/** The longest row of days with at least a minute, from dates without gaps; of equally long ones the last. */
fun longestDayRun(dates: List<Int>, seconds: List<Double>): DayRun? {
    var best: DayRun? = null
    var start = -1
    for (index in dates.indices) {
        if (seconds[index] < 60) {
            start = -1
            continue
        }
        if (start < 0) start = index
        val length = index - start + 1
        if (length >= (best?.days ?: 1)) best = DayRun(dates[start], dates[index], length)
    }
    return best
}

/** The hour with the most reading, null when there is hardly any. */
fun recordHour(hours: List<Double>): Int? = hours.indices.maxByOrNull { hours[it] }?.takeIf { hours[it] >= 600 }

/** Words a minute of a stretch of days, both ends included. */
data class SpeedPoint(val from: Int, val to: Int, val speed: Int, val seconds: Double)

/** Less reading than this says nothing about the speed of a week or a month: one skipped page would be a jump. */
private const val WEEK_SECONDS = 15 * 60.0
private const val MONTH_SECONDS = 60 * 60.0
/** Nobody reads so many words a minute: a book was leafed through, and one such week would flatten the whole line. */
private const val LEAFED = 1000

/** The speed week by week, or month by month over more than a year and a half; stretches with little reading are left out, and leafed ones. */
fun speedPoints(dates: List<Int>, seconds: List<Double>, words: List<Long>): List<SpeedPoint> {
    val span = if (dates.size > 550) Span.Month else Span.Week
    val least = if (span == Span.Month) MONTH_SECONDS else WEEK_SECONDS
    return dates.indices.groupBy { boundsOf(span, dates[it]).first }.values.mapNotNull { days ->
        val time = days.sumOf { seconds[it] }
        val read = days.sumOf { words[it] }
        val speed = if (time < least) 0 else Math.round(read / (time / 60)).toInt()
        if (speed in 1..<LEAFED) SpeedPoint(dates[days.first()], dates[days.last()], speed, time) else null
    }
}

/**
 * The months, by their places, whose speeds can be compared: with a good part of the usual reading, and on several days.
 * With little of it a month is fast or slow by chance.
 */
fun comparableMonths(speeds: List<Double>, seconds: List<Double>, days: List<Int>): List<Int> {
    val usual = seconds.sorted().getOrElse(seconds.size / 2) { 0.0 }
    return seconds.indices.filter { seconds[it] >= usual / 4 && days[it] >= 5 && speeds[it] < LEAFED }
}

/** Two to four round lines around these speeds; a difference of a few words must not look like a mountain. */
fun speedAxis(speeds: List<Int>): List<Int> {
    val low = speeds.min()
    val high = speeds.max()
    val step = generateSequence(10) { it * 10 }.flatMap { listOf(it, it * 2, it * 5 / 2, it * 5) }.first { (high - low).coerceAtLeast(24) <= it * 3 }
    var from = floor(low / step.toDouble()).toInt() * step
    var to = ceil(high / step.toDouble()).toInt() * step
    while (to - from < step * 2) if (from > 0 && low - from <= to - high) from -= step else to += step
    return (from..to step step).toList()
}

/** What the line tells: the last third of it against the first, by the time read and not by the number of points; between them it may still go up and down. */
fun speedSentence(points: List<SpeedPoint>): String {
    fun mean(part: List<SpeedPoint>) = part.sumOf { it.speed * it.seconds } / part.sumOf { it.seconds }
    val all = mean(points)
    val third = (points.size / 3).coerceAtLeast(1)
    val change = mean(points.takeLast(third)) / mean(points.take(third)) - 1
    val number = Math.round(all)
    val usual = "*${counted(number, "слово", "слова", "слов")}* в${NBSP}минуту"
    val low = points.minOf { it.speed }
    val high = points.maxOf { it.speed }
    return when {
        abs(change) < 0.04 && high - low < all * 0.08 -> "Ровная, около${NBSP}*${counted(number, "слова", "слов", "слов")}* в${NBSP}минуту"
        abs(change) < 0.04 -> "Обычно $usual, от${NBSP}*$low* до${NBSP}*$high*"
        change > 0 -> "Обычно $usual, под${NBSP}конец на${NBSP}*${percent(change)}* быстрее, чем в${NBSP}начале"
        else -> "Обычно $usual, под${NBSP}конец на${NBSP}*${percent(-change)}* медленнее, чем в${NBSP}начале"
    }
}

/**
 * Slopes for a smooth line through these points which never rises above or falls below the points themselves: where the
 * line turns it is level (Fritsch and Carlson).
 */
fun speedSlopes(xs: List<Float>, ys: List<Float>): List<Float> {
    val count = xs.size
    if (count < 2) return List(count) { 0f }
    val steps = (0 until count - 1).map { (ys[it + 1] - ys[it]) / (xs[it + 1] - xs[it]).coerceAtLeast(1e-6f) }
    return (0 until count).map { index ->
        val before = steps.getOrNull(index - 1)
        val after = steps.getOrNull(index)
        when {
            before == null -> after!!
            after == null -> before
            before * after <= 0 -> 0f
            // The harmonic mean leans to the flatter side, so the steeper one cannot overshoot.
            else -> 2 * before * after / (before + after)
        }
    }
}
