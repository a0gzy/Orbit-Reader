package dev.orbit.reader.stats

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.snap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.t
import kotlin.math.abs

/** One year of columns: a place for each month, null where the report says nothing. */
@Immutable
internal class YearOfMonths(val year: Int, val bars: List<ReportBar?>) {
    val known: List<ReportBar> = bars.filterNotNull()
    val seconds: Double = known.sumOf { it.seconds }
    val words: Long = known.sumOf { it.words.toLong() }
}

/** The bars of a report as rows of twelve, the newest year first. */
internal fun yearsOfMonths(bars: List<ReportBar>): List<YearOfMonths> {
    val byMonth = bars.associateBy { it.key.toInt() }
    val years = bars.map { it.key.toInt() / 100 }.distinct().sortedDescending()
    return years.map { year -> YearOfMonths(year, (1..12).map { byMonth[year * 100 + it] }) }
}

private fun ReportBar.amount(byWords: Boolean): Double = if (byWords) words.toDouble() else seconds

/** What the figures over the columns count, as the heading of the part. */
internal fun monthsHeading(byWords: Boolean): String = if (byWords) t("app.stats.months.words") else t("app.stats.months.time")

/** The month that is open where there is room for one from the start: the best. Of several years none, it would tear their rows apart. */
internal fun bestMonth(report: ReadingReport, byWords: Boolean): Set<Int> {
    val months = report.bars.map { it.key.toInt() }
    return if (months.first() / 100 != months.last() / 100) emptySet() else setOf(report.bars.maxBy { it.amount(byWords) }.key.toInt())
}

/**
 * The months as columns in the colours of the books. Several years stand under each other on one scale, December under
 * December: so they can be compared, and nothing has to be scrolled sideways. A tap or a drag chooses a month and opens
 * it under its column, as days are opened under theirs.
 */
@Composable
internal fun MonthColumns(
    report: ReadingReport,
    lit: String?,
    byWords: Boolean,
    /** The open months, one of a year at most: so nothing moves when a finger goes on to another year. All months are yyyymm. */
    opened: Set<Int>,
    /** Another month is chosen in this year, or none. */
    onMonth: (year: Int, month: Int?) -> Unit,
    onOpenMonth: (Int) -> Unit,
    onBook: (String) -> Unit,
    modifier: Modifier = Modifier,
    /** The heading of a year leads into it, when there are several. */
    onOpenYear: ((Int) -> Unit)? = null,
) {
    if (report.bars.none { it.amount(byWords) > 0 }) return
    val rows = remember(report) { yearsOfMonths(report.bars) }
    val scale = remember(report, byWords, lit) { MonthScale(report, byWords, lit) }
    Column(modifier.fillMaxWidth()) {
        for (row in rows) {
            if (rows.size > 1) YearHead(row, byWords, onOpenYear)
            val picked = opened.firstOrNull { it / 100 == row.year }
            MonthRow(row, report, scale, picked, quiet = opened.isNotEmpty()) { month, tapped -> onMonth(row.year, month.takeUnless { tapped && it == picked }) }
            // What it showed last, for the moment of folding.
            var last by remember { mutableStateOf<ReportBar?>(null) }
            row.known.firstOrNull { it.key.toInt() == picked }?.let { last = it }
            Unfold(picked != null) {
                val bar = last ?: return@Unfold
                val month = bar.key.toInt()
                OpenPanel(
                    // September has the longest name.
                    title = PanelTitle(monthTitle(month), widest = monthTitle(row.year * 100 + 9)), detail = amounts(bar.seconds, bar.words.toLong()),
                    action = t("app.stats.month.open.button"), open = if (bar.seconds > 0) ({ onOpenMonth(month) }) else null,
                    books = remember(report, bar) { booksOf(report, bar) }, about = onBook
                )
            }
        }
    }
}

@Composable
private fun YearHead(row: YearOfMonths, byWords: Boolean, open: ((Int) -> Unit)?) {
    val inks = LocalInks.current
    val touch = if (open == null) Modifier
    else Modifier.clickable(role = Role.Button, onClickLabel = t("app.stats.year.open.spoken")) { open(row.year) }
    Row(
        Modifier.clip(RoundedCornerShape(TOUCH_ROUND)).then(touch).heightIn(min = 48.dp).padding(end = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text("${row.year}", style = figureStyle(22))
        Text(
            if (byWords) briefWords(row.words) else duration(row.seconds), Modifier.padding(start = 10.dp),
            style = MaterialTheme.typography.bodyMedium, color = inks.quiet
        )
        if (open != null) Chevron(inks.quiet, Modifier.padding(start = 2.dp))
    }
}

/** "27", "2,5", "0,4" hours, or thousands of words: the figure over a column, without its unit. */
internal fun monthFigure(seconds: Double, words: Long, byWords: Boolean): String {
    val value = if (byWords) words / 1000.0 else seconds / 3600
    return when {
        value <= 0 -> ""
        value < 9.95 -> decimal(value.coerceAtLeast(0.1))
        else -> grouped(Math.round(value))
    }
}

/** What all years have in common: the measure of the columns, and what is told over them, of all books or of the lit one. */
private class MonthScale(private val report: ReadingReport, val byWords: Boolean, val lit: String?) {
    private val meant = report.books.indexOfFirst { it.id == lit }
    val most: Double = report.bars.maxOf { it.amount(byWords) }
    /** The month that speaks while none is chosen. */
    val best: Int = report.bars.maxBy(::told).key.toInt()

    fun parts(bar: ReportBar): List<Double> = if (byWords) bar.bookWords.map { it.toDouble() } else bar.books
    private fun told(bar: ReportBar): Double = if (meant < 0) bar.amount(byWords) else parts(bar).getOrElse(meant) { 0.0 }
    fun figure(bar: ReportBar): String =
        if (meant < 0) monthFigure(bar.seconds, bar.words.toLong(), byWords)
        else monthFigure(bar.books.getOrElse(meant) { 0.0 }, bar.bookWords.getOrElse(meant) { 0uL }.toLong(), byWords)

    /** The books of a month as pieces of a column so high; the lit one lies at the foot. */
    fun stack(bar: ReportBar, high: Float, least: Float): List<Layer> = stacked(parts(bar), high, least, meant)
}

/** A month in the chart: its pieces from the foot up, its figure, and how high over the ground that stands. In pixels. */
private class MonthStack(val pieces: List<Layer>, val figure: TextLayoutResult?, val foot: Float)

/** The columns of a year as they are painted, null for a month without reading. */
@Immutable
private class MonthStacks(val months: List<MonthStack?>, val fills: List<Ink>, val lit: Boolean)

@Composable
private fun MonthRow(
    row: YearOfMonths, report: ReadingReport, scale: MonthScale,
    /** The open month of this year. */
    picked: Int?,
    /** A month is open somewhere, so the best one keeps silent. */
    quiet: Boolean,
    pick: (month: Int, tapped: Boolean) -> Unit,
) {
    val inks = LocalInks.current
    val colours = LocalBookInks.current
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(40)
    val bold = axisStyle()
    val names = remember(measurer, bold) { (1..12).map { measurer.measure(monthShort(it), bold, maxLines = 1) } }
    val stacks = remember(row, report.books, scale, colours, inks, measurer, bold, density) {
        with(density) {
            val air = 4.dp.toPx()
            val months = row.bars.map { bar ->
                if (bar == null || bar.seconds <= 0) return@map null
                val high = (MONTHS_HIGH.toPx() * bar.amount(scale.byWords) / scale.most).toFloat().coerceAtLeast(2.dp.toPx())
                val pieces = scale.stack(bar, high, 3.dp.toPx())
                val figure = scale.figure(bar).ifEmpty { null }?.let { measurer.measure(it, bold, maxLines = 1) }
                // On the piece of the lit book, or on the whole column.
                val under = if (scale.lit == null) high else pieces.firstOrNull()?.high ?: 0f
                MonthStack(pieces, figure, clearOf(under + air, (figure?.size?.height ?: 0).toFloat(), air, listOf(high)))
            }
            MonthStacks(months, report.books.map { inks.shade(colours.of(it.id), it.id, scale.lit) }, scale.lit != null)
        }
    }
    // Months before the counting began and those still ahead have no column, not an empty one.
    val counted = remember(report) {
        val first = report.byDay.firstOrNull { it.seconds > 0 }?.date ?: 0u
        val last = report.byDay.lastOrNull()?.date ?: 0u
        first.toInt() / 100..last.toInt() / 100
    }
    val head = with(density) { bold.lineHeight.toDp() } + 9.dp
    val foot = with(density) { names[0].size.height.toDp() } + 14.dp
    val tall = (MONTHS_HIGH * (row.known.maxOf { it.amount(scale.byWords) } / scale.most).toFloat()).coerceAtLeast(20.dp)
    // Bound to the year and not to its numbers, see [DayColumns].
    val grown = remember(row.year) { Animatable(if (inks.eink) 1f else 0f) }
    LaunchedEffect(grown) { grown.animateTo(1f, arriving()) }

    fun key(place: Int) = row.year * 100 + place + 1
    val read = remember(row) { row.bars.indices.filter { (row.bars[it]?.seconds ?: 0.0) > 0 } }
    val said = remember(row) {
        val months = read.map { t("app.stats.months.spoken.one", "month" to monthName(it + 1), "time" to duration(row.bars[it]?.seconds ?: 0.0)) }
        t("app.stats.months.spoken", "year" to row.year, "months" to months.listed())
    }
    val chosen = if (picked == null) -1 else picked % 100 - 1
    // The column that speaks: the chosen one, or the best while none is chosen in any year.
    val loud = if (quiet) chosen else read.firstOrNull { key(it) == scale.best } ?: -1
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val slot = constraints.maxWidth / 12f
        val glide = rememberGlide(slot, if (chosen >= 0) slot * chosen else null)
        val band = remember { Band() }
        val high = head + tall + foot
        Box(
            Modifier.fillMaxWidth().height(high)
                .ownsEdge(with(density) { high.toPx() })
                .semantics {
                    contentDescription = said
                    customActions = read.map { CustomAccessibilityAction(t("app.stats.month.choose.spoken", "month" to monthName(it + 1))) { pick(key(it), false); true } }
                }
                .scrubPieces(chosen, at = { point -> read.minByOrNull { abs((it + 0.5f) * slot - point.x) } ?: -1 }) { place, tapped ->
                    pick(key(place), tapped)
                }
        ) {
            Canvas(Modifier.fillMaxSize().graphicsLayer()) { if (chosen >= 0) with(band) { draw(glide(), slot, inks) } }
            // When a book is lit, or other numbers have come, the columns go over into the new ones.
            Crossfade(stacks, Modifier.fillMaxSize(), if (inks.eink) snap() else changing(), label = "months") { stacks ->
                Canvas(Modifier.fillMaxSize().graphicsLayer()) { drawMonths(stacks, size.height - foot.toPx(), grown.value, loud, colours.of(null).ink, inks) }
            }
            Canvas(Modifier.fillMaxSize().graphicsLayer()) {
                val bottom = size.height - foot.toPx()
                for (place in 0..11) if (place !in read && key(place) in counted) {
                    val wide = monthWidth()
                    drawRect(inks.quiet, Offset(slot * (place + 0.5f) - wide / 2, bottom - 1.5.dp.toPx()), Size(wide, 1.5.dp.toPx()), alpha = 0.6f)
                }
                drawNames(names, bottom + 6.dp.toPx(), chosen, faint = { key(it) !in counted }, inks)
            }
        }
    }
}

/** The height of the best month. */
private val MONTHS_HIGH = 150.dp

/** The breadth of a column; on a chart as wide as a tablet there is more air between them. */
private fun DrawScope.monthWidth(): Float = (size.width / 12 - 5.dp.toPx()).coerceAtMost(40.dp.toPx())

/** Whether every month has room for its words. Large letters have none: then only one figure is there, and every third name. */
private fun DrawScope.fits(words: List<TextLayoutResult?>): Boolean = words.all { it == null || it.size.width < size.width / 12 - 1.dp.toPx() }

/** The columns of a year with their figures, `part` of them while they rise. */
private fun DrawScope.drawMonths(stacks: MonthStacks, bottom: Float, part: Float, loud: Int, other: Ink, inks: Inks) {
    val speak = fits(stacks.months.map { it?.figure })
    stacks.months.forEachIndexed { place, stack ->
        if (stack == null) return@forEachIndexed
        val middle = size.width / 12 * (place + 0.5f)
        drawStack(stack, middle - monthWidth() / 2, middle + monthWidth() / 2, bottom, part, stacks.fills, other)
        if (stack.figure == null || !speak && place != loud) return@forEachIndexed
        // The figure of a lit book may stand on the pieces of the others, where quiet letters would be lost.
        val color = if (place == loud || stacks.lit) inks.text else inks.quiet
        val corner = Offset(middle - stack.figure.size.width / 2f, bottom - stack.foot * part - stack.figure.size.height)
        drawText(stack.figure, color, corner, alpha = part)
    }
}

/** The books of a month on top of each other. */
private fun DrawScope.drawStack(stack: MonthStack, left: Float, right: Float, bottom: Float, part: Float, fills: List<Ink>, other: Ink) {
    val gap = 1.5.dp.toPx()
    var below = bottom
    stack.pieces.forEachIndexed { index, piece ->
        val above = below - piece.high * part
        val crown = index == stack.pieces.lastIndex
        drawBlock(left, if (crown) above else above + gap, right, below, fills.getOrElse(piece.book) { other }, if (crown) PIECE_ROUND.toPx() else 0f)
        below = above
    }
}

private fun DrawScope.drawNames(names: List<TextLayoutResult>, y: Float, chosen: Int, faint: (Int) -> Boolean, inks: Inks) {
    val all = fits(names)
    names.forEachIndexed { place, name ->
        if (!all && place != chosen && (chosen >= 0 || place % 3 != 0)) return@forEachIndexed
        val color = if (place == chosen) inks.text else if (faint(place) && !inks.eink) inks.quiet.copy(alpha = 0.45f) else inks.quiet
        drawText(name, color, Offset(size.width / 12 * (place + 0.5f) - name.size.width / 2f, y))
    }
}
