package dev.orbit.reader.stats

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReadingStreak
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t

/** Whether there are records at all: after a day or two everything would be one. */
fun hasRecords(all: ReadingReport): Boolean = all.activeDays >= 3u

/**
 * What was best so far. Every record stands beside a picture drawn from its own data: the week round the longest day,
 * the row of days in the calendar, the dial of the hours, the speed month by month.
 */
@Composable
internal fun Records(
    all: ReadingReport,
    streak: ReadingStreak,
    today: Int,
    onDay: (Int) -> Unit,
    /** A month as yyyymm. */
    onMonth: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!hasRecords(all)) return
    val inks = LocalInks.current
    val lines = remember(all, streak, today, inks, onDay, onMonth) {
        val dates = all.byDay.map { it.date.toInt() }
        val seconds = all.byDay.map { it.seconds }
        listOfNotNull(
            longestDay(all, dates, seconds, today, inks, onDay),
            longestRow(longestDayRun(dates, seconds), streak, today, inks, onDay),
            favouriteTime(all.hours, inks),
            fastestMonth(all, today, inks, onMonth),
        )
    }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val columns = if (maxWidth >= 560.dp && lines.size > 1) 2 else 1
        Column {
            for (row in lines.chunked(columns)) {
                Row(horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                    for (line in row) RecordRow(line, Modifier.weight(1f))
                    if (row.size < columns) Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

/** One record: the number, what it is, where it leads, and a small picture of the numbers it comes from. */
private class RecordLine(val value: String, val detail: String, val open: (() -> Unit)?, val draw: DrawScope.() -> Unit)

@Composable
private fun RecordRow(line: RecordLine, modifier: Modifier) {
    val inks = LocalInks.current
    Row(
        modifier.clip(RoundedCornerShape(TOUCH_ROUND))
            .then(if (line.open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = line.open))
            .semantics(mergeDescendants = true) {}
            .heightIn(min = 64.dp).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Spacer(Modifier.size(60.dp, 54.dp).drawWithCache { onDrawBehind { line.draw(this) } })
        Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
            Text(line.value, style = headingStyle())
            Text(line.detail, style = MaterialTheme.typography.bodyMedium, color = inks.quiet)
        }
        if (line.open != null) Chevron(inks.quiet)
    }
}

/** The longest day among the seven of its week. */
private fun longestDay(
    all: ReadingReport, dates: List<Int>, seconds: List<Double>, today: Int, inks: Inks, onDay: (Int) -> Unit,
): RecordLine? {
    val best = all.bestDay ?: return null
    val date = best.date.toInt()
    val monday = dates.indexOf(date) - weekday(date)
    val week = (0..6).map { if (it == weekday(date)) best.seconds else seconds.getOrElse(monday + it) { 0.0 } }
    val shades = inks.heat
    return RecordLine(duration(best.seconds), t("app.stats.record.day", "date" to dayMonth(date, today)), { onDay(date) }) {
        val slot = size.width / 7
        val foot = size.height - 4.dp.toPx()
        val round = CornerRadius(PIECE_ROUND.toPx())
        week.forEachIndexed { row, value ->
            val mine = row == weekday(date)
            val high = ((foot - 4.dp.toPx()) * (value / best.seconds)).toFloat().coerceAtLeast(2.dp.toPx())
            val place = Offset(slot * (row + 0.16f), foot - high)
            val area = Size(slot * 0.68f, high)
            if (inks.eink && !mine) drawRoundRect(inks.text, place, area, round, Stroke(1.dp.toPx()))
            else drawRoundRect(if (mine) shades.last() else shades[2], place, area, round)
        }
    }
}

/** The longest row of days as it lies in a calendar: weeks side by side, Monday on top. */
private fun longestRow(run: DayRun?, streak: ReadingStreak, today: Int, inks: Inks, onDay: (Int) -> Unit): RecordLine? {
    val longest = maxOf(streak.best.toInt(), run?.days ?: 0)
    if (longest < 3) return null
    // The core may remember a longer row than the days that are here; then only its length is known.
    val known = run?.takeIf { it.days == longest }
    val detail = when {
        known == null -> t("app.stats.record.row")
        daysBetween(known.to, today) <= 1 -> t("app.stats.record.row.since", "date" to dayMonth(known.from, today))
        else -> t("app.stats.record.row.dates", "from" to dayMonth(known.from, today), "to" to dayMonth(known.to, today))
    }
    val first = known?.let { weekday(it.from) } ?: 0
    val count = longest.coerceAtMost(9 * 7 - first)
    val weeks = (first + count + 6) / 7
    val shades = inks.heat
    return RecordLine(many("app.stats.row.days", longest), detail, known?.let { { onDay(it.to) } }) {
        val step = minOf(size.height / 7, size.width / weeks.coerceAtLeast(7))
        val gap = 1.2.dp.toPx()
        val left = (size.width - step * weeks) / 2
        val area = Size(step - gap, step - gap)
        for (index in 0 until weeks * 7) {
            val lit = index in first until first + count
            val place = Offset(left + index / 7 * step + gap / 2, index % 7 * step + gap / 2)
            when {
                !inks.eink -> drawRoundRect(if (lit) shades.last() else shades[0], place, area, CornerRadius(1.5.dp.toPx()))
                lit -> drawRect(inks.text, place, area)
                else -> drawCircle(inks.text, 0.6.dp.toPx(), place + Offset(area.width / 2, area.height / 2))
            }
        }
    }
}

/** The favourite hour on the dial of the day, midnight at the top. */
private fun favouriteTime(hours: List<Double>, inks: Inks): RecordLine? {
    val best = recordHour(hours) ?: return null
    val shades = inks.heat
    val share = percent(hours[best] / hours.sum())
    return RecordLine(t("app.stats.record.hour", "from" to best, "to" to best + 1), t("app.stats.record.hour.share", "share" to share), null) {
        val foot = 10.dp.toPx()
        val room = size.height / 2 - foot - 1.dp.toPx()
        val thin = 0.5.dp.toPx()
        val piece = Path()
        hours.forEachIndexed { hour, seconds ->
            if (seconds < 60) return@forEachIndexed
            val high = (seconds / hours[best] * room).toFloat().coerceAtLeast(1.5.dp.toPx())
            piece.rewind()
            piece.addRingPiece(center, foot, foot + high, hour * 15f, hour * 15f + 15, thin, thin)
            if (inks.eink && hour != best) drawPath(piece, inks.text, style = Stroke(0.75.dp.toPx()))
            else drawPath(piece, if (hour == best) shades.last() else shades[2])
        }
        drawCircle(inks.grid, foot - 2.dp.toPx(), center, style = Stroke(1.dp.toPx()))
    }
}

/** The month with the most words a minute, on the line of all months. */
private fun fastestMonth(all: ReadingReport, today: Int, inks: Inks, onMonth: (Int) -> Unit): RecordLine? {
    val read = all.bars.filter { it.seconds >= 60 && it.words > 0u }
    val days = all.byDay.filter { it.seconds >= 60 }.groupingBy { it.date / 100u }.eachCount()
    fun speed(bar: ReportBar) = bar.words.toDouble() / (bar.seconds / 60)
    val months = comparableMonths(read.map(::speed), read.map { it.seconds }, read.map { days[it.key] ?: 0 }).map { read[it] }.takeLast(24)
    if (months.size < 2) return null
    val speeds = months.map(::speed)
    val best = speeds.indices.maxBy { speeds[it] }
    val key = months[best].key.toInt()
    // Tied: no line may end in "в".
    val speed = tied(many("ui.speed", Math.round(speeds[best])))
    val low = speeds.min()
    val rise = (speeds.max() - low).coerceAtLeast(1.0)
    val shades = inks.heat
    return RecordLine(speed, t("app.stats.record.month", "month" to monthYear(key, today)), { onMonth(key) }) {
        val side = 4.dp.toPx()
        val head = 9.dp.toPx()
        fun point(index: Int) = Offset(
            side + (size.width - side * 2) * index / speeds.lastIndex,
            size.height - head - (size.height - head * 2) * ((speeds[index] - low) / rise).toFloat()
        )
        val line = Path()
        point(0).let { line.moveTo(it.x, it.y) }
        for (index in 1..speeds.lastIndex) point(index).let { line.lineTo(it.x, it.y) }
        val stroke = Stroke(2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
        drawPath(line, if (inks.eink) inks.text else shades[2], style = stroke)
        drawCircle(inks.surface, 5.5.dp.toPx(), point(best))
        drawCircle(shades.last(), 4.dp.toPx(), point(best))
    }
}
