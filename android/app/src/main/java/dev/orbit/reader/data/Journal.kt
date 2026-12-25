package dev.orbit.reader.data

// The journal of the exchange. Plain, without Android.

/** A line of it: what happened, and when. The moment becomes "12:40" only where the line is shown, see [clock]. */
data class Line(val at: Long, val words: String)

/** So many lines are kept, as long as the program runs. */
private const val LINES = 40

private const val MINUTE = 60_000L

/** The journal with one line more, the newest first. Two rounds within one minute have the same thing to say: that stands there once. */
internal fun noted(log: List<Line>, line: Line): List<Line> {
    val last = log.firstOrNull()
    if (last != null && last.words == line.words && last.at / MINUTE == line.at / MINUTE) return log
    return (listOf(line) + log).take(LINES)
}

/** "12:40 · Позиция отправлена": time and words where there is one line for both. */
internal fun lineTold(line: Line): String = "${clock(line.at)} · ${line.words}"
