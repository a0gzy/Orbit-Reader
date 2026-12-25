package dev.orbit.reader.stats

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.say.t
import kotlin.math.abs

/**
 * The way through the book: which chapter the reader had reached on every day, pauses included, and where
 * the present tempo leads. The chosen day is the one that is open in the diary.
 */
@Composable
internal fun BookWay(
    days: List<DayTotal>,
    /** The share of the book before the first day and by the end of each, see [wayOf]. */
    way: FloatArray,
    scale: ChapterScale,
    names: List<ChapterName>,
    today: Int,
    /** Days until the end in the present tempo, 0 when there is none. */
    wait: Int,
    day: Int,
    pick: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tones = rememberTones()
    val measurer = rememberTextMeasurer(16)
    val style = axisStyle().copy(color = tones.quiet)
    val density = LocalDensity.current
    // The point of a day is its evening; the way begins on the morning of the first.
    val chosen = (daysBetween(days.first().date.toInt(), day) + 1).coerceIn(1, way.lastIndex)
    val name = names[scale.chapter(scale.place(way[chosen]) - 0.001f)]
    val chapter = if (name.number.isEmpty()) name.name else t("app.charts.chapter.in", "n" to name.number)
    val said = t("app.charts.way.day", "day" to dayMonth(day, today), "chapter" to chapter, "percent" to t("ui.percent", "n" to progress(way[chosen])))
    Section(t("app.charts.way"), modifier) {
        Facts(said, maxLines = 1)
        Spacer(Modifier.height(10.dp))
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val width = constraints.maxWidth.toFloat()
            val painter = remember(days, way, scale, names, today, wait, tones, width, density, measurer, style) {
                BookWayPainter(days, way, scale, names, today, wait, tones, width, density, measurer, style)
            }
            Canvas(
                Modifier
                    .fillMaxWidth()
                    .height(with(density) { painter.height.toDp() })
                    .graphicsLayer()
                    .semantics { contentDescription = t("app.charts.way.spoken", "said" to unmarked(said)) }
                    .scrubPieces(chosen - 1, at = { painter.dayAt(it.x) }) { index, _ -> pick(days[index].date.toInt()) }
            ) { with(painter) { paint(chosen) } }
        }
    }
}

/** Draws the way. Everything but the chosen day is made once. */
private class BookWayPainter(
    private val days: List<DayTotal>, private val way: FloatArray, scale: ChapterScale, names: List<ChapterName>, today: Int, wait: Int,
    private val tones: BookTones, private val width: Float, density: Density, measurer: TextMeasurer, style: TextStyle,
) : Density by density {
    private val span = WaySpan(days.first().date.toInt(), way.lastIndex, today, wait)
    private val passed = span.passed
    private val ahead = span.ahead

    private val from = measurer.measure(dayMonthShort(span.first), style, maxLines = 1)
    private val to = measurer.measure(dayMonthShort(span.last), style, maxLines = 1)
    private val pad = 11.dp.toPx()
    private val top = 12.dp.toPx()
    private val floor = 132.dp.toPx()
    val height: Float = floor + from.size.height + 8.dp.toPx()

    /** Every tenth chapter or so, by the numbers of the book itself. */
    private val rungs = roundChapters(names, listOf(1, 2, 5, 10, 20, 50, 100, 200).firstOrNull { scale.count / it <= 5 } ?: 500)
        .map { y(scale.start(it)) to measurer.measure(names[it].number, style, maxLines = 1) }
        // The last one would stand in the line of the whole book.
        .filter { (y, text) -> y - top > text.size.height * 1.15f }
    private val line = Path().apply {
        moveTo(x(0), y(way[0]))
        for (day in 1..way.lastIndex) lineTo(x(day), y(way[day]))
        lineTo(x(passed), y(way.last()))
    }
    private val area = Path().apply {
        addPath(line)
        lineTo(x(passed), floor)
        lineTo(x(0), floor)
        close()
    }
    private val light = Brush.verticalGradient(listOf(tones.edge.copy(alpha = 0.55f), tones.foot.copy(alpha = 0.1f)), y(way.last()), floor)
    private val stroke = Stroke(2.5f.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
    private val dots = PathEffect.dashPathEffect(floatArrayOf(0.1f, 6.dp.toPx()))
    private val thin = 1.dp.toPx()

    private fun x(day: Int): Float = pad + (width - pad * 2) * day / (passed + ahead)
    private fun y(share: Float): Float = floor - (floor - top) * share

    /** The day with reading that is nearest to the finger. */
    fun dayAt(x: Float): Int {
        val index = ((x - pad) / (width - pad * 2) * (passed + ahead)).toInt().coerceIn(days.indices)
        return days.indices.filter { days[it].seconds > 0 }.minByOrNull { abs(it - index) } ?: index
    }

    fun DrawScope.paint(chosen: Int) {
        for ((y, text) in rungs) {
            drawLine(tones.grid, Offset(0f, y), Offset(width, y), thin)
            // At the beginning the way is still low and leaves room for the numbers.
            drawText(text, topLeft = Offset(0f, y - text.size.height))
        }
        drawLine(tones.quiet.copy(alpha = 0.6f), Offset(0f, top), Offset(width, top), thin)
        drawLine(tones.quiet.copy(alpha = 0.6f), Offset(0f, floor), Offset(width, floor), thin)
        if (!tones.eink) drawPath(area, light)
        val here = Offset(x(passed), y(way.last()))
        val end = Offset(x(passed + ahead), top)
        if (ahead > 0) drawLine(tones.glow, here, end, 2.dp.toPx(), StrokeCap.Round, dots)
        drawPath(line, tones.glow, style = stroke)
        val at = Offset(x(chosen), y(way[chosen]))
        drawLine(tones.text.copy(alpha = 0.7f), Offset(at.x, floor), at, thin)
        if (ahead > 0) drawFinish(end, 7.dp.toPx(), tones.glow, tones.inks)
        if (ahead == 0 && way.last() >= 0.99f) drawFinish(here, 7.dp.toPx(), tones.glow, tones.inks)
        else drawLamp(here, 5.dp.toPx(), tones.glow, tones.inks)
        drawCircle(tones.ground, 5.dp.toPx(), at)
        drawCircle(tones.text, 3.5f.dp.toPx(), at)
        drawText(from, topLeft = Offset(0f, floor + 6.dp.toPx()))
        if (from.size.width + to.size.width + 12.dp.toPx() < width) drawText(to, topLeft = Offset(width - to.size.width, floor + 6.dp.toPx()))
    }
}

/** At which hours this book is read. */
@Composable
internal fun BookHours(hours: List<Double>, modifier: Modifier = Modifier) {
    val tones = rememberTones()
    var picked by remember(hours) { mutableIntStateOf(-1) }
    val peak = peakHours(hours)
    val habit = remember(hours) { habitText(hours) ?: t("app.charts.hours.unknown") }
    val said = if (picked < 0) habit
    else t("app.charts.hours.hour", "hours" to hourRange(picked), "said" to if (hours[picked] >= 1) duration(hours[picked]) else t("app.charts.book.not.read.in"))
    val measurer = rememberTextMeasurer(8)
    val style = axisStyle().copy(color = tones.quiet)
    val names = remember(measurer, style) { (0..24 step 6).map { measurer.measure("$it", style, maxLines = 1) } }
    val line = with(LocalDensity.current) { names[0].size.height.toDp() }
    Section(t("app.charts.hours"), modifier) {
        Told(habit, said.takeIf { picked >= 0 })
        Spacer(Modifier.height(10.dp))
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(72.dp + line + 6.dp)
                .graphicsLayer()
                .semantics {
                    contentDescription = t("app.charts.hours.spoken", "said" to unmarked(habit))
                    if (picked >= 0) stateDescription = unmarked(said)
                    pieces(HOURS, if (picked < 0) peak?.first ?: 0 else picked) { picked = it }
                }
                .scrubPieces(picked, at = { (it.x / size.width * 24).toInt().coerceIn(0, 23) }) { hour, tapped ->
                    picked = if (tapped && hour == picked) -1 else hour
                }
        ) {
            val floor = size.height - line.toPx() - 6.dp.toPx()
            val slot = size.width / 24
            val wide = (slot - 2.dp.toPx()).coerceAtMost(26.dp.toPx())
            val most = hours.max().coerceAtLeast(1.0)
            if (picked >= 0) drawRect(tones.band, Offset(slot * picked, 0f), Size(slot, floor))
            drawLine(tones.quiet.copy(alpha = 0.6f), Offset(0f, floor), Offset(size.width, floor), 1.dp.toPx())
            for (at in 0..23) {
                if (hours[at] < 1) continue
                val tall = ((floor - 3.dp.toPx()) * hours[at] / most).toFloat().coerceAtLeast(2.dp.toPx())
                val x = slot * (at + 0.5f) - wide / 2
                val main = if (picked >= 0) at == picked else peak != null && (at - peak.first + 24) % 24 < peak.second
                val column = Ink(if (at == picked) tones.glow else if (main) tones.bar else tones.calm, if (tones.eink && !main) Fill.Outline else Fill.Solid)
                drawBlock(x, floor - tall, x + wide, floor, column, PIECE_ROUND.toPx())
            }
            names.forEachIndexed { index, text ->
                val x = (slot * index * 6 - text.size.width / 2f).within(size.width - text.size.width)
                drawText(text, topLeft = Offset(x, floor + 5.dp.toPx()))
            }
        }
    }
}

/** On which devices the book is read. */
@Composable
internal fun BookDevices(devices: List<DeviceTime>, modifier: Modifier = Modifier) = Section(t("app.charts.devices"), modifier) { DeviceShares(devices) }
