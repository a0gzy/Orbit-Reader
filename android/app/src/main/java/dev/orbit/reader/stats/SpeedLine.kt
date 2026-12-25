package dev.orbit.reader.stats

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.CacheDrawScope
import androidx.compose.ui.draw.DrawResult
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.abs

/** Fewer points are not a line. */
private const val POINTS = 4

private fun speedOf(report: ReadingReport): List<SpeedPoint> = speedPoints(
    report.byDay.map { it.date.toInt() }, report.byDay.map { it.seconds }, report.byDay.map { it.words.toLong() }
)

/** Whether there is enough reading for a line; without it [SpeedLine] draws nothing, and needs no heading either. */
fun hasSpeed(report: ReadingReport): Boolean = speedOf(report).size >= POINTS

/**
 * Words a minute as a line, by week or, over more than a year and a half, by month. Without enough reading there is
 * nothing here at all. A tap or a drag puts the numbers of the nearest point into the sentence above.
 */
@Composable
internal fun SpeedLine(
    report: ReadingReport,
    modifier: Modifier = Modifier,
    /** Leads from the chosen point into its week or month; the date is the first day of it that was counted. */
    onOpen: ((Span, Int) -> Unit)? = null,
) {
    val points = remember(report) { speedOf(report) }
    if (points.size < POINTS) return
    val picked = remember(report) { mutableIntStateOf(-1) }
    val sentence = remember(points) { speedSentence(points) }
    Column(modifier.fillMaxWidth()) {
        SpeedWords(points, picked.intValue, sentence, onOpen)
        Spacer(Modifier.height(6.dp))
        SpeedChart(points, picked, sentence)
    }
}

/** What the line tells, or the numbers of the chosen point. */
@Composable
private fun SpeedWords(points: List<SpeedPoint>, picked: Int, sentence: String, onOpen: ((Span, Int) -> Unit)?) {
    val inks = LocalInks.current
    val style = MaterialTheme.typography.bodyMedium
    val point = points.getOrNull(picked)
    Box {
        // The sentence keeps its place, or the chart would jump away from the finger when its two lines become one.
        val hidden = if (point == null) Modifier else Modifier.alpha(0f).clearAndSetSemantics { }
        Facts(sentence, hidden)
        if (point == null) return@Box
        val span = if (daysBetween(point.from, point.to) > 7) Span.Month else Span.Week
        val touch = if (onOpen == null) Modifier else Modifier.clickable(role = Role.Button) { onOpen(span, point.from) }
        Row(Modifier.clip(RoundedCornerShape(TOUCH_ROUND)).then(touch), verticalAlignment = Alignment.CenterVertically) {
            Facts(speedText(point, points.last().to), Modifier.weight(1f, fill = false))
            if (onOpen != null) Chevron(inks.link, Modifier.padding(horizontal = 2.dp))
        }
    }
}

/** "14–20 декабря: *231 слово* в минуту". */
private fun speedText(point: SpeedPoint, today: Int): String =
    many("app.charts.speed.point", point.speed, "days" to range(point.from, point.to, today))

/** The words round the line, measured, and where its points lie: in days from the first one, so a pause is a gap. */
@Immutable
private class SpeedMarks(
    val axis: List<Int>, val levels: List<TextLayoutResult>, val last: TextLayoutResult,
    val months: List<Pair<Float, TextLayoutResult>>, val places: List<Float>, val length: Float,
    /** Room for the words on both sides, in pixels. */
    val left: Float, val right: Float,
)

@Composable
private fun rememberSpeedMarks(points: List<SpeedPoint>): SpeedMarks {
    val measurer = rememberTextMeasurer(32)
    val style = axisStyle()
    val strong = figureStyle(20)
    val density = LocalDensity.current
    return remember(points, measurer, style, strong, density) {
        fun write(text: String) = measurer.measure(text, style, maxLines = 1)
        val from = points.first().from
        val to = points.last().to
        val axis = speedAxis(points.map { it.speed })
        val levels = axis.map { write("$it") }
        val last = measurer.measure("${points.last().speed}", strong, maxLines = 1)
        val months = generateSequence(boundsOf(Span.Month, from).first) { shift(Span.Month, it, 1) }
            .takeWhile { it <= to }.filter { it >= from }
            .map { daysBetween(from, it).toFloat() to write(monthShort(it / 100 % 100)) }.toList()
        with(density) {
            SpeedMarks(
                axis, levels, last, months, points.map { (daysBetween(from, it.from) + daysBetween(from, it.to)) / 2f },
                daysBetween(from, to).coerceAtLeast(1).toFloat(),
                levels.maxOf { it.size.width } + 8.dp.toPx(), last.size.width + 10.dp.toPx()
            )
        }
    }
}

@Composable
private fun SpeedChart(points: List<SpeedPoint>, picked: MutableIntState, sentence: String) {
    val inks = LocalInks.current
    val marks = rememberSpeedMarks(points)
    val foot = with(LocalDensity.current) { marks.last.size.height.toDp() } + 9.dp
    Spacer(
        Modifier.fillMaxWidth().height(120.dp + foot)
            .semantics {
                contentDescription = t("app.charts.speed.spoken", "said" to unmarked(sentence))
                points.getOrNull(picked.intValue)?.let { stateDescription = unmarked(speedText(it, points.last().to)) }
                pieces(points.size, if (picked.intValue < 0) points.lastIndex else picked.intValue) { picked.intValue = it }
            }
            .scrubPieces(picked.intValue, at = { point ->
                val day = (point.x - marks.left) / (size.width - marks.left - marks.right) * marks.length
                marks.places.indices.minBy { abs(marks.places[it] - day) }
            }) { index, tapped -> picked.intValue = if (tapped && index == picked.intValue) -1 else index }
            .drawWithCache { speedLine(points, marks, inks, foot.toPx(), picked) }
    )
}

/** The line is reckoned once; under a finger only the mark on it moves. */
private fun CacheDrawScope.speedLine(
    points: List<SpeedPoint>, marks: SpeedMarks, inks: Inks, foot: Float, picked: MutableIntState,
): DrawResult {
    val top = marks.levels[0].size.height / 2f
    val bottom = size.height - foot
    val end = size.width - marks.right
    val rise = (marks.axis.last() - marks.axis.first()).toFloat()
    fun x(place: Float) = marks.left + (end - marks.left) * place / marks.length
    fun y(speed: Float) = bottom - (bottom - top) * (speed - marks.axis.first()) / rise
    val xs = marks.places.map(::x)
    val ys = points.map { y(it.speed.toFloat()) }
    val slopes = speedSlopes(xs, ys)
    val line = Path().apply {
        moveTo(xs[0], ys[0])
        for (index in 1..xs.lastIndex) {
            val before = index - 1
            val third = (xs[index] - xs[before]) / 3
            cubicTo(
                xs[before] + third, ys[before] + slopes[before] * third,
                xs[index] - third, ys[index] - slopes[index] * third, xs[index], ys[index]
            )
        }
    }
    // Every month has its name, or every second or third one, whatever has room.
    val months = marks.months.map { (place, text) -> x(place) to text }.filter { (at, text) -> at + text.size.width <= size.width }
    val every = (1..months.size.coerceAtLeast(1)).first { step ->
        val some = months.filterIndexed { index, _ -> index % step == 0 }
        some.zipWithNext().all { (a, b) -> a.first + a.second.size.width + 4.dp.toPx() <= b.first }
    }
    val named = months.filterIndexed { index, _ -> index % every == 0 }
        .map { (at, text) -> Offset(at, bottom + 7.dp.toPx()) to text }
    val hair = 1.dp.toPx()
    val gap = 8.dp.toPx()
    val stroke = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
    val dashes = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx()))
    val mean = y((points.sumOf { it.speed * it.seconds } / points.sumOf { it.seconds }).toFloat())
    val last = Offset(xs.last(), ys.last())
    return onDrawBehind {
        marks.axis.forEachIndexed { index, speed ->
            val level = y(speed.toFloat())
            val text = marks.levels[index]
            drawLine(inks.grid, Offset(marks.left, level), Offset(end, level), hair)
            drawText(text, inks.quiet, Offset(marks.left - gap - text.size.width, level - text.size.height / 2f))
        }
        for ((place, text) in named) drawText(text, inks.quiet, place)
        drawLine(inks.quiet.copy(alpha = 0.6f), Offset(marks.left, mean), Offset(end, mean), hair, pathEffect = dashes)
        drawPath(line, inks.calm, style = stroke)
        drawLamp(last, 4.dp.toPx(), inks.main.color, inks)
        drawText(marks.last, inks.text, Offset(last.x + 9.dp.toPx(), last.y - marks.last.size.height / 2f))
        if (picked.intValue !in points.indices) return@onDrawBehind
        val at = Offset(xs[picked.intValue], ys[picked.intValue])
        drawLine(inks.text.copy(alpha = 0.5f), Offset(at.x, top), Offset(at.x, bottom), hair)
        drawCircle(inks.surface, 7.dp.toPx(), at)
        drawCircle(inks.text, 5.dp.toPx(), at)
    }
}
