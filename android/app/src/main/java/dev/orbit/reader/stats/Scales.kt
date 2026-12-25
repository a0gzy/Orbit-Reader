package dev.orbit.reader.stats

import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.t
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow

// Arithmetic of the charts: round axes, labels that fit, steps of colour. No Android here.

/** Grid lines of a chart: the values from zero up and the label of each. */
data class Axis(val ticks: List<Double>, val labels: List<String>) {
    val top: Double get() = ticks.last()
}

private val MINUTE_STEPS = listOf(1, 2, 5, 10, 15, 30, 60, 120, 180, 300, 600, 1200, 3000, 6000, 12000, 30000)

/** An axis of time for values in seconds: two to four steps of round minutes or hours. */
fun timeAxis(maximum: Double): Axis {
    val minutes = maximum / 60
    val step = MINUTE_STEPS.firstOrNull { minutes <= it * 4 } ?: (ceil(minutes / 60 / 4 / 1000) * 60_000).toInt()
    val count = ceil(minutes / step - 1e-9).toInt().coerceIn(1, 4)
    val ticks = (0..count).map { it * step }
    // One unit on the whole axis: hours as soon as the top reaches one.
    val hours = ticks.last() >= 60 && step >= 30
    return Axis(
        ticks.map { it * 60.0 },
        ticks.map {
            when {
                it == 0 -> "0"
                hours -> t("ui.h", "h" to decimal(it / 60.0))
                else -> t("ui.m", "m" to it)
            }
        }
    )
}

/** An axis of words: steps of 1, 2 or 5 with zeros. */
fun wordsAxis(maximum: Double): Axis {
    val raw = maximum.coerceAtLeast(4.0) / 4
    val power = 10.0.pow(floor(log10(raw) + 1e-9))
    val step = (listOf(1.0, 2.0, 5.0, 10.0).first { raw <= it * power * (1 + 1e-9) } * power).coerceAtLeast(1.0)
    val count = ceil(maximum / step - 1e-9).toInt().coerceIn(1, 4)
    val ticks = (0..count).map { it * step }
    val top = ticks.last()
    return Axis(ticks, ticks.map { value ->
        when {
            value == 0.0 -> "0"
            top >= million -> t("ui.million.short", "n" to decimal(value / million))
            top >= 10_000 -> t("ui.thousand.short", "n" to decimal(value / thousand))
            else -> grouped(value.toLong())
        }
    })
}

/**
 * Which labels under a chart are drawn. Every label has a rank, 0 for the ones to keep
 * longest; the finest rank that fits without collisions wins. `always` (today) is drawn
 * in any case and pushes its neighbours out. Returns the indices to draw.
 */
fun fittingLabels(
    centers: List<Float>, widths: List<Float>, ranks: List<Int>, gap: Float, always: Int = -1,
): List<Int> {
    fun hits(a: Int, b: Int) = centers[b] - widths[b] / 2 < centers[a] + widths[a] / 2 + gap &&
        centers[a] - widths[a] / 2 < centers[b] + widths[b] / 2 + gap

    val levels = ranks.distinct().sortedDescending()
    for (level in levels) {
        val chosen = centers.indices.filter { ranks[it] <= level && widths[it] > 0 }
        if (chosen.zipWithNext().none { (a, b) -> hits(a, b) }) {
            return chosen.filter { it == always || always < 0 || !hits(it, always) } +
                listOfNotNull(always.takeIf { it >= 0 && it !in chosen })
        }
    }
    // Not even the main ones fit side by side: take them from the left while there is room.
    val kept = ArrayList<Int>()
    if (always >= 0) kept += always
    for (index in centers.indices) {
        if (ranks[index] == (levels.lastOrNull() ?: 0) && widths[index] > 0 && kept.none { hits(it, index) }) kept += index
    }
    return kept
}

/** Keeps a label inside of its chart, `most` is the last place where it fits. One that is wider than the chart begins at the left edge. */
internal fun Float.within(most: Float): Float = coerceAtMost(most).coerceAtLeast(0f)

/** Words in a minute, by the rule of the core: whole ones, and none for less than a minute. */
fun speedOf(seconds: Double, words: Long): Int = if (seconds < 60) 0 else (words / (seconds / 60)).toInt()

/** The speed as it is told: 0, which says nothing, before ten minutes. Whoever leafs through a few pages has no speed of 1 800 words. */
fun toldSpeed(seconds: Double, speed: Int): Int = if (seconds < 600) 0 else speed

/** 0 for nothing (less than a minute), 1..4 for the shades. */
fun heatLevel(seconds: Double, scale: List<Int>): Int =
    if (seconds < 60) 0 else 1 + scale.count { seconds / 60 >= it }

/** The hours of the day with the most reading in a row: start and length, null without reading. */
fun peakHours(hours: List<Double>, length: Int = 3): Pair<Int, Int>? {
    if (hours.size != 24 || hours.sum() < 60) return null
    val best = (0 until 24).maxBy { start -> (0 until length).sumOf { hours[(start + it) % 24] } }
    var from = best
    var count = length
    // Empty edges are not a habit: 21-22 and not 19-22 when only one hour was read.
    while (count > 1 && hours[from % 24] < 60) { from++; count-- }
    while (count > 1 && hours[(from + count - 1) % 24] < 60) count--
    return from % 24 to count
}
