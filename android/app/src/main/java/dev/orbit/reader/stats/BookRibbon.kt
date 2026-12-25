package dev.orbit.reader.stats

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.snap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.t

/** Fewer letters than these are not the name of a book any more. */
private const val LETTERS = 5

private val LANE_AIR = 4.dp

@Composable
private fun laneHigh(): Dp = with(LocalDensity.current) { bookStyle(15).lineHeight.toDp() } + 13.dp

/** How high the ribbon of this month will be, for whoever has to share out the room before it is there. */
@Composable
internal fun ribbonHigh(report: ReadingReport): Dp {
    val lanes = remember(report) { (stretches(report.bars.map { it.books }).maxOfOrNull { it.lane } ?: -1) + 1 }
    return if (lanes == 0) 0.dp else (laneHigh() + LANE_AIR) * lanes - LANE_AIR + 12.dp
}

/** A book on the ribbon: where it lies, and the words on it. */
private class Strip(
    val stretch: Stretch, val id: String, val left: Float, val right: Float,
    /** Its name or, where that has no room, its volume; null when there is none for that either. */
    val title: TextLayoutResult?,
    /** So much of the title can be seen; the last of it fades out. */
    val seen: Float,
    /** Where the title begins when it stands beside the strip. */
    val beside: Float? = null,
)

/** Lays the books of a month out in the places of its days. */
private class StripWriter(
    private val report: ReadingReport, private val slots: Slots, private val measurer: TextMeasurer, private val style: TextStyle,
    private val hair: Float, private val eink: Boolean,
) {
    private val all = stretches(report.bars.map { it.books })

    fun strips(): List<Strip> = all.map { stretch ->
        val lane = all.filter { it.lane == stretch.lane && it !== stretch }
        // Two books that meet on one day share its place.
        val left = if (lane.any { it.to == stretch.from }) slots.center(stretch.from) + hair else slots.left(stretch.from)
        val right = if (lane.any { it.from == stretch.to }) slots.center(stretch.to) - hair else slots.right(stretch.to) - hair
        val book = report.books[stretch.book]
        val room = right - left - 11 * hair
        val title = write(book.name)
        val wide = title.size.width.toFloat()
        val beside = beside(lane, stretch, left, right, wide)
        when {
            wide <= room -> Strip(stretch, book.id, left, right, title, wide)
            room >= title.getHorizontalPosition(minOf(LETTERS, book.name.length), true) + 12 * hair ->
                Strip(stretch, book.id, left, right, if (eink) write(book.name, room) else title, room)
            beside != null -> Strip(stretch, book.id, left, right, title, wide, beside)
            else -> volume(book).let { Strip(stretch, book.id, left, right, it?.takeIf { it.size.width <= room }, room) }
        }
    }

    private fun write(text: String, room: Float? = null) = measurer.measure(
        text, style, TextOverflow.Ellipsis, softWrap = false, maxLines = 1,
        // Paper has no pale tones to fade into: there the name is cut with dots.
        constraints = if (room == null) Constraints() else Constraints(maxWidth = room.toInt().coerceAtLeast(1))
    )

    private fun volume(book: ReportBook): TextLayoutResult? {
        val number = bookName(book.title, book.series, book.number).number
        return if (number.isEmpty()) null else write(t("app.charts.books.volume.short", "n" to number))
    }

    /** A strip too narrow for its name: it may stand in the free part of the lane, on the right if there is room, else on the left. */
    private fun beside(lane: List<Stretch>, stretch: Stretch, left: Float, right: Float, wide: Float): Float? {
        val next = lane.filter { it.from > stretch.to }.minOfOrNull { slots.left(it.from) } ?: slots.right(slots.count - 1)
        val last = lane.filter { it.to < stretch.from }.maxOfOrNull { slots.right(it.to) } ?: 0f
        return when {
            right + wide + 12 * hair < next -> right + 6 * hair
            left - wide - 12 * hair > last -> left - wide - 6 * hair
            else -> null
        }
    }
}

/**
 * Which book was read when: every book is a strip from its first to its last day, exactly under the
 * columns of those days, with the days of reading marked at its lower edge. The band of the chosen
 * day runs through it down to the panel of that day. A tap takes the nearest strip; a finger that
 * goes sideways runs over the days, as it does on the columns.
 */
@Composable
internal fun BookRibbon(
    report: ReadingReport,
    today: Int,
    lit: String?,
    day: Int?,
    onDay: (Int?) -> Unit,
    onBook: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val inks = LocalInks.current
    val books = LocalBookInks.current
    val density = LocalDensity.current
    val days = remember(report) { report.bars.map { it.key.toInt() } }
    val style = bookStyle(15)
    val measurer = rememberTextMeasurer(40)
    val row = laneHigh()
    val high = ribbonHigh(report)
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val slots = remember(days, maxWidth, density) { daySlots(days, maxWidth, density) }
        val strips = remember(report, slots, style, measurer, inks) { StripWriter(report, slots, measurer, style, density.density, inks.eink).strips() }
        if (strips.isEmpty()) return@BoxWithConstraints
        val chosen = days.indexOf(day ?: 0)
        val glide = rememberGlide(slots, if (chosen >= 0) slots.left(chosen) else null)
        val ticks = rememberTicks()
        val told = remember { intArrayOf(-1) }
        val step = with(density) { (row + LANE_AIR).toPx() }
        val band = remember { Band() }
        Box(
            Modifier
                .fillMaxWidth()
                .height(high)
                .ownsEdge(with(density) { high.toPx() })
                .ribbonSemantics(report, strips, days, today, onBook)
                .scrub(
                    Finger(
                        tap = { at ->
                            nearest(strips, at, step)?.let {
                                ticks.firm()
                                onBook(it)
                            }
                        },
                        begin = { told[0] = chosen },
                        move = { at, _ ->
                            val index = slots.at(at.x)
                            if (index != told[0]) {
                                told[0] = index
                                ticks.light()
                                onDay(days[index])
                            }
                        },
                    )
                )
        ) {
            Canvas(Modifier.fillMaxSize().graphicsLayer()) { if (chosen >= 0) with(band) { draw(glide(), slots.width, inks, through = true) } }
            // The strips that go keep the days they lie under: the month that comes may have fewer of them.
            Crossfade(Triple(strips, slots, lit), Modifier.fillMaxSize(), if (inks.eink) snap() else changing(), label = "strips") { (strips, slots, lit) ->
                Canvas(Modifier.fillMaxSize().graphicsLayer()) {
                    for (strip in strips) drawStrip(strip, step * strip.stretch.lane, row.toPx(), slots, books.of(strip.id), lit, inks)
                }
            }
        }
    }
}

private fun DrawScope.drawStrip(strip: Strip, top: Float, high: Float, slots: Slots, ink: BookInk, lit: String?, inks: Inks) {
    val hair = 1.dp.toPx()
    val away = lit != null && lit != strip.id
    // On e-ink the lit book is a black strip with white letters.
    val ground = if (inks.eink) (if (strip.id == lit) inks.text else inks.surface) else if (away) inks.aside(ink.deep) else ink.deep
    val on = if (inks.eink) (if (strip.id == lit) inks.surface else inks.text) else if (away) inks.quiet else ink.on
    val area = Size(strip.right - strip.left, high)
    drawRoundRect(ground, Offset(strip.left, top), area, CornerRadius(3 * hair))
    if (inks.eink) drawRoundRect(inks.text, Offset(strip.left, top), area, CornerRadius(3 * hair), Stroke(hair))
    strip.title?.let { title ->
        val y = top + (high - title.size.height) / 2 - 1.5f * hair
        when {
            strip.beside != null -> drawText(title, inks.quiet, Offset(strip.beside, y))
            title.size.width <= strip.seen -> drawText(title, on, Offset(strip.left + 7 * hair, y))
            else -> {
                // The letters themselves fade out, up to the edge of the strip.
                val end = strip.seen + 4 * hair
                val fading = Brush.horizontalGradient(0f to on, 1f to on.copy(alpha = 0f), startX = end - minOf(26 * hair, end * 0.6f), endX = end)
                drawText(title, fading, Offset(strip.left + 7 * hair, y))
            }
        }
    }
    // They are all that says on which days it was read.
    drawDaysRead(strip, top + high - 3 * hair, slots, if (inks.eink) on else if (away) mix(ground, inks.quiet, 0.5f) else ink.stroke)
}

/** The days of reading at the lower edge of a strip; in a row they are one line, not a row of beads. */
private fun DrawScope.drawDaysRead(strip: Strip, top: Float, slots: Slots, color: Color) {
    var from = -1
    for (index in strip.stretch.from..strip.stretch.to + 1) {
        val read = index in strip.stretch.days
        if (read && from < 0) from = index
        if (!read && from >= 0) {
            val left = maxOf(slots.left(from), strip.left)
            drawRect(color, Offset(left, top), Size(minOf(slots.right(index - 1), strip.right) - left, 3.dp.toPx()))
            from = -1
        }
    }
}

/** The strip nearest to a finger; strips of one day are narrower than it. */
private fun nearest(strips: List<Strip>, at: Offset, step: Float): String? = strips.minByOrNull {
    val x = maxOf(it.left - at.x, at.x - it.right, 0f)
    val y = maxOf(it.stretch.lane * step - at.y, at.y - (it.stretch.lane + 1) * step, 0f)
    x * x + y * y
}?.id

private fun Modifier.ribbonSemantics(report: ReadingReport, strips: List<Strip>, days: List<Int>, today: Int, onBook: (String) -> Unit): Modifier =
    clearAndSetSemantics {
        contentDescription = (listOf(t("app.charts.books.month")) + strips.map {
            val stretch = it.stretch
            val time = if (stretch.from == stretch.to) dayMonth(days[stretch.from], today) else range(days[stretch.from], days[stretch.to], today)
            t("app.charts.said.spoken", "what" to report.books[stretch.book].title, "said" to time)
        }).joinToString(". ")
        customActions = strips.map { it.stretch.book }.distinct().map { book ->
            CustomAccessibilityAction(report.books[book].title) { onBook(report.books[book].id); true }
        }
    }
