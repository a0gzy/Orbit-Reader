package dev.orbit.reader.stats

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.say.pick
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.ceil

/** Air between the weeks of a month. */
private val WEEK_AIR = 5.dp

/** Lower than this the longest day is no column any more. */
private val LOWEST = 84.dp
/** Over the numbers of the columns, under the columns, and under the names of the days. */
private val CHART_AIR = 26.dp
/** Between the covers of a week and its columns. */
private val COVER_AIR = 4.dp
/** A column is as wide as its cover: with large letters a little wider, for its number shall stand between the edges of the pale one behind it. */
private fun widest(letters: Float): Dp = 56.dp * letters.coerceIn(1f, 1.25f)
/** On a low screen the covers are smaller, for it is the columns that tell something: so much of both is the part of the covers at most. */
private const val COVERS_PART = 0.4f

/** So high the days have to be at least in a given width, with everything that belongs to them. */
@Composable
internal fun leastDays(week: Boolean): (Dp) -> Dp {
    val density = LocalDensity.current
    val line = with(density) { axisStyle().lineHeight.toDp() }
    if (!week) return { CHART_AIR + line * 2.2f + LOWEST }
    return { wide ->
        // Close to each other the days are named in two lines, and still closer their numbers take two as well.
        val more = (if (wide / 7 > ONE_LINE) 0 else 1) + if (wide / 7 > TOLD_AIR + 63.dp * density.fontScale) 0 else 1
        CHART_AIR + line * (2.2f + more) + LOWEST / (1 - COVERS_PART) + COVER_AIR
    }
}

/** The days of a report as places from left to right, the same for the columns and for the ribbon below them. */
internal fun daySlots(days: List<Int>, width: Dp, density: Density): Slots = with(density) {
    Slots(days.size, weekday(days.first()), width.toPx(), if (days.size <= 7) 0f else WEEK_AIR.toPx())
}

/** One day: what was read in it. */
private class Column(
    /** From the foot up, book and value; a lit book lies at the foot, so that its days can be compared. */
    val pieces: List<Pair<Int, Double>>,
    /** The number the column carries: of all books, or of the lit one. */
    val told: Double,
    /** The same a week before. */
    val before: Double,
) {
    val value: Double = pieces.sumOf { it.second }
    /** The book most read. */
    val main: Int? = pieces.maxByOrNull { it.second }?.first
    /** A day without the lit book still has its own number. */
    val named: Double get() = if (told > 0) told else value
}

private fun columns(report: ReadingReport, before: ReadingReport?, byWords: Boolean, week: Boolean, lit: String?): List<Column> {
    fun read(bar: ReportBar) = bar.books.indices.map { it to if (byWords) bar.bookWords[it].toDouble() else bar.books[it] }.filter { it.second > 0 }
    fun told(pieces: List<Pair<Int, Double>>, of: ReadingReport) =
        pieces.sumOf { (book, value) -> if (lit == null || of.books[book].id == lit) value else 0.0 }
    return report.bars.mapIndexed { index, bar ->
        // In a week a column stands on the cover of its book; in a month the same book lies at the foot of all of them.
        val pieces = read(bar).let { if (week) it.sortedByDescending { (_, value) -> value } else it }
        Column(
            if (lit == null) pieces else pieces.sortedBy { (book, _) -> report.books[book].id != lit },
            told(pieces, report), before?.bars?.getOrNull(index)?.let { told(read(it), before) } ?: 0.0
        )
    }
}

/** How a day stands in the chart: heights over the ground, in pixels. */
private class Standing(column: Column, number: TextLayoutResult?, scale: Float, air: Float) {
    val top: Float = (column.value * scale).toFloat()
    /** The column of the week before, behind this one. */
    val pale: Float = (column.before * scale).toFloat()
    /** The foot of the number: on its column, or on the piece of the lit book. */
    val foot: Float = if (number == null) 0f
    else clearOf((column.told * scale).toFloat() + air, number.size.height.toFloat(), air, listOf(top, pale))
    /** How high the day reaches together with its number, without the pale column. */
    val reach: Float = maxOf(top, if (number == null) 0f else foot + number.size.height)
}

/** The words of the goal: at its line, their place counted from the ground, or in the corner above the chart, where the number of a chosen day stands, too. */
private class GoalWords(val text: TextLayoutResult, val at: Offset, val onColumn: Boolean = false, val inCorner: Boolean = false)

/** Everything about the columns that does not depend on the finger: found once, then only drawn. Sizes in pixels. */
@Immutable
private class DayChart(
    val report: ReadingReport, val lit: String?, val days: List<Int>, val all: List<Column>, val slots: Slots, val standing: List<Standing>,
    /** The numbers of the columns, null when they are too wide to stand on each of them. */
    val numbers: List<TextLayoutResult?>?,
    val goal: GoalWords?,
    /** Today and the day with most reading, -1 for none; and the first day that was counted. */
    val now: Int, val best: Int, val since: Int,
    /** The line on which the columns stand, and that of the goal, null without one. */
    val ground: Float, val level: Float?,
    val broad: Float,
) {
    fun left(index: Int): Float = slots.center(index) - broad / 2

    /** The highest of the columns below something that is so wide. */
    fun crest(left: Float, wide: Int): Float =
        days.indices.filter { slots.right(it) > left && slots.left(it) < left + wide }.maxOfOrNull { standing[it].top } ?: 0f
}

/**
 * The days of a week or of a month as columns in the colours of the books. In a week every column
 * stands on the cover of the book most read that day, like a shelf with seven places, and behind it
 * stands the same day of the week before. A tap or a finger that goes sideways chooses a day; its
 * band runs down to the edge, so that [DayStrip], put right below without air, and the day form one
 * shape.
 *
 * `since` is the first day that was counted, 0 when all of them were: nobody knows about the days
 * before it, so they are only dots, not days without reading.
 */
@Composable
internal fun DayColumns(
    report: ReadingReport,
    goal: Int,
    today: Int,
    lit: String?,
    byWords: Boolean,
    day: Int?,
    onDay: (Int?) -> Unit,
    modifier: Modifier = Modifier,
    since: Int = 0,
    /** The report of the week before, null when there is nothing to compare with. */
    before: ReadingReport? = null,
    /** Of the longest day, at most. */
    high: Dp = 150.dp,
    /** The whole chart is not higher than this as long as its columns can still be seen. */
    within: Dp = Dp.Unspecified,
) {
    val inks = LocalInks.current
    val books = LocalBookInks.current
    val density = LocalDensity.current
    val days = remember(report) { report.bars.map { it.key.toInt() } }
    val week = days.size <= 7
    val all = remember(report, before, byWords, week, lit) { columns(report, before, byWords, week, lit) }
    // The goal is counted in minutes: over words it has no line.
    val aim = if (byWords) 0 else goal
    val top = remember(all, aim) {
        columnsTop(all.maxOf { maxOf(it.value, it.before) }, aim * 60.0, if (byWords) maxOf(report.wordsPerMinute, 200) * 30.0 else 1800.0)
    }
    val chosen = days.indexOf(day ?: 0)
    val now = days.indexOf(today)
    val best = remember(all) { all.indices.maxByOrNull { all[it].told }?.takeIf { all[it].told > 0 } ?: -1 }

    val axis = axisStyle()
    val measurer = rememberTextMeasurer(96)
    val quiet = remember(axis, inks) { axis.copy(color = inks.quiet, textAlign = TextAlign.Center) }
    val strong = remember(axis, inks) { axis.copy(color = inks.text, textAlign = TextAlign.Center) }
    val larger = figureStyle((axis.fontSize.value + 2.5f).toInt())
    val present = remember(larger) { larger.copy(textAlign = TextAlign.Center) }
    val plain = MaterialTheme.typography.labelSmall

    BoxWithConstraints(modifier.fillMaxWidth()) {
        val slots = remember(days, maxWidth, density) { daySlots(days, maxWidth, density) }
        val slot = with(density) { slots.width.toDp() }
        val names = remember(measurer, quiet, present, days, slots, now, chosen, inks.eink) {
            with(density) { dayNames(measurer, quiet, present, days, slots, now, chosen, inks.eink) }
        }
        val line = with(density) { names.maxOf { it?.size?.height ?: 0 }.toDp() }
        val head = remember(measurer, quiet, slots, week, best < 0) { if (best < 0) 0 else with(density) { numberRoom(measurer, quiet, slots, week) } }
        // So much room is there for the columns and the covers under them.
        val both = if (within == Dp.Unspecified) Dp.Infinity else within - with(density) { head.toDp() } - line - CHART_AIR
        val cover = min(widest(density.fontScale), (both - COVER_AIR) * (COVERS_PART / 1.5f)).coerceAtLeast(36.dp)
        val width = if (week) min(slot * 0.7f, cover) else slot - if (maxWidth > 500.dp) 4.dp else 2.5.dp
        // Before the first book of a week there is no shelf of covers either.
        val covers = week && all.any { it.main != null }
        val shelf = if (covers) width * 1.5f + COVER_AIR else 0.dp
        val tall = if (within == Dp.Unspecified) high else (both - shelf).coerceIn(LOWEST, high)
        val chart = remember(measurer, quiet, plain, all, slots, aim, now, since, tall, width, head) {
            with(density) {
                val scale = (tall.toPx() / top).toFloat()
                val broad = width.toPx()
                val numbers = if (week) dayNumbers(measurer, quiet, all, byWords, slots) else null
                val standing = all.mapIndexed { index, it -> Standing(it, numbers?.get(index), scale, 3.dp.toPx()) }
                val ground = head + 8.dp.toPx() + tall.toPx()
                DayChart(
                    report, lit, days, all, slots, standing, numbers,
                    if (aim > 0) goalWords(measurer, plain, aim, standing, slots, broad, scale, best, week, inks.eink) else null,
                    now, best, since, ground, if (aim > 0) ground - aim * 60 * scale else null, broad
                )
            }
        }
        // Where there is no room for a number on every column, there is one: of the chosen day, else of the best.
        val flag = remember(chart, strong, chosen) {
            val index = if (chosen >= 0) chosen else best
            if (chart.numbers != null || index < 0) null
            else measurer.measure(flagText(days[index], all[index].named, byWords, today, since, chosen >= 0), strong, maxLines = 1)
        }
        val foot = with(density) { chart.ground.toDp() }

        // Bound to the period and not to its numbers: they may change when another device sends its news.
        val grown = remember(days.first(), week) { Animatable(if (inks.eink) 1f else 0f) }
        LaunchedEffect(grown) { grown.animateTo(1f, arriving()) }
        val glide = rememberGlide(slots, if (chosen >= 0) slots.left(chosen) else null)
        val band = remember { Band() }

        Box(
            Modifier
                .fillMaxWidth()
                .height(foot + shelf + 8.dp + line + 10.dp)
                .ownsEdge(with(density) { 150.dp.toPx() })
                .daysSemantics(report, days, today, since, chosen, best, onDay)
                .scrubPieces(chosen, at = { slots.at(it.x) }) { index, tapped ->
                    onDay(if (tapped && index == chosen) null else days[index])
                }
        ) {
            // The band moves alone, under columns that are not drawn anew for it.
            Canvas(Modifier.fillMaxSize().graphicsLayer()) {
                if (chosen < 0) return@Canvas
                // The number of the chosen day stands over its band where it does not fit into it: seen above the finger.
                with(band) { draw(glide(), slots.width, inks, if (flag == null) 0f else flag.size.height + 4.dp.toPx()) }
                if (flag == null) return@Canvas
                val x = glide() + (slots.width - flag.size.width) / 2
                drawText(flag, topLeft = Offset(x.within(size.width - flag.size.width), 0f))
            }
            // When a book is lit, or other numbers have come, the columns go over into the new ones.
            Crossfade(chart, Modifier.fillMaxSize(), if (inks.eink) snap() else changing(), label = "columns") { chart ->
                Canvas(Modifier.fillMaxSize().graphicsLayer()) {
                    val open = grown.value
                    for (index in chart.days.indices) drawBefore(chart, index, inks)
                    drawGoalLine(chart, inks)
                    for (index in chart.days.indices) {
                        if (chart.all[index].value <= 0) drawEmptyDay(chart, index, inks)
                        // One after another from the left, the last one within the time of the first.
                        else drawDay(chart, index, (open * 1.6f - 0.6f * index / chart.days.size).coerceIn(0f, 1f), chosen, books, inks)
                    }
                    if (chart.goal != null && !(chart.goal.inCorner && chosen >= 0)) drawGoalWords(chart.goal, chart.ground, inks)
                }
            }
            Canvas(Modifier.fillMaxSize().graphicsLayer()) {
                if (flag != null && chosen < 0) {
                    val left = (slots.center(best) - flag.size.width / 2f).within(slots.right(slots.count - 1) - flag.size.width)
                    val rise = chart.crest(left, flag.size.width) * grown.value
                    // The number of a lit book is in its light: it floats above the columns of all of them.
                    val color = if (lit == null || inks.eink) inks.text else books.of(lit).glow
                    drawText(flag, color, Offset(left, chart.ground - rise - flag.size.height - 3.dp.toPx()))
                }
                drawNames(chart, names, chosen, size.height - (10.dp + line).toPx(), inks)
            }
            if (covers) for (index in days.indices) {
                val book = all[index].main?.let { report.books[it] } ?: continue
                val seen by animateFloatAsState(if (lit != null && lit != book.id && !inks.eink) 0.4f else 1f, changing(), label = "cover")
                val place = Modifier.absoluteOffset(with(density) { slots.center(index).toDp() } - width / 2, foot + COVER_AIR)
                BookCover(book, width, place.graphicsLayer { alpha = seen })
            }
        }
    }
}

/** The same day of the week before, pale behind this one: what there was to beat, and the shape of the days to come. */
private fun DrawScope.drawBefore(chart: DayChart, index: Int, inks: Inks) {
    val day = chart.standing[index]
    val left = chart.left(index)
    // On e-ink it ends where the column of this week begins, or its dashes would run through a hatched one.
    if (day.pale > day.top) drawPale(Rect(left, chart.ground - day.pale, left + chart.broad, chart.ground - if (inks.eink) day.top else 0f), inks)
}

/** A pale column. `small`: as a sign among words, where so faint a tone would not be seen. */
internal fun DrawScope.drawPale(area: Rect, inks: Inks, small: Boolean = false) {
    val round = if (small) 1.5.dp.toPx() else PIECE_ROUND.toPx()
    // In the tone of the night and not in grey: on a ground with light on it grey looks like dust.
    if (!inks.eink) return drawBlock(area, Ink(inks.pale.copy(alpha = if (small) 0.42f else 0.2f)), round)
    // Without pale tones it is the ghost of a column, not the outline of a book.
    val line = 1.dp.toPx()
    val dashes = Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(2 * line, 2 * line)))
    clipRect(area.left, area.top, area.right, area.bottom) {
        val frame = Size(area.width - line, area.height - line + if (small) 0f else round)
        drawRoundRect(inks.text, Offset(area.left + line / 2, area.top + line / 2), frame, CornerRadius(round), dashes)
    }
}

/** The line of the goal through all days, but not through a number that stands at this height. */
private fun DrawScope.drawGoalLine(chart: DayChart, inks: Inks) {
    val level = chart.level ?: return
    val hair = 1.dp.toPx()
    val high = chart.ground - level
    var from = 0f
    chart.numbers?.forEachIndexed { index, number ->
        val foot = chart.standing[index].foot
        if (number == null || high < foot || high > foot + number.size.height) return@forEachIndexed
        val half = number.size.width / 2f + 3 * hair
        val to = chart.slots.center(index) - half
        if (to > from) drawLine(inks.goal, Offset(from, level), Offset(to, level), 1.5f * hair)
        from = chart.slots.center(index) + half
    }
    if (from < size.width) drawLine(inks.goal, Offset(from, level), Offset(size.width, level), 1.5f * hair)
}

/** A day without reading: a line where its column would stand, and only a dot where nobody counted. */
private fun DrawScope.drawEmptyDay(chart: DayChart, index: Int, inks: Inks) {
    val hair = 1.dp.toPx()
    if (chart.days[index] < chart.since) {
        drawCircle(inks.quiet, 1.25f * hair, Offset(chart.slots.center(index), chart.ground - 1.25f * hair), alpha = 0.6f)
        return
    }
    val coming = chart.now in 0 until index
    // The pale column holds the place of a day to come.
    if (coming && chart.standing[index].pale > 0) return
    drawRect(inks.quiet, Offset(chart.left(index), chart.ground - 1.5f * hair), Size(chart.broad, 1.5f * hair), alpha = if (coming) 0.25f else 0.6f)
}

/** The column of a day, `part` of it while it rises, with its number. */
private fun DrawScope.drawDay(chart: DayChart, index: Int, part: Float, chosen: Int, books: BookInks, inks: Inks) {
    val hair = 1.dp.toPx()
    val left = chart.left(index)
    val column = chart.all[index]
    val lit = chart.lit
    val scale = chart.standing[index].top / column.value.toFloat()
    var y = chart.ground
    column.pieces.forEachIndexed { at, (book, value) ->
        val id = chart.report.books[book].id
        val length = (value * scale).toFloat().coerceAtLeast(3 * hair) * part
        val round = if (at < column.pieces.lastIndex) 0f else if (chart.numbers != null) PIECE_ROUND.toPx() else 1.5f * hair
        drawBlock(left, y - length, left + chart.broad, if (at > 0) y - 1.5f * hair else y, inks.shade(books.of(id), id, lit), round)
        y -= length
    }
    val number = chart.numbers?.get(index) ?: return
    // That of a lit book may stand on the pieces of the others, where quiet letters would be lost.
    val loud = lit != null || index == if (chosen >= 0) chosen else chart.best
    val foot = chart.ground - chart.standing[index].foot * part
    drawText(number, if (loud) inks.text else inks.quiet, Offset(chart.slots.center(index) - number.size.width / 2f, foot - number.size.height))
}

private fun DrawScope.drawGoalWords(goal: GoalWords, ground: Float, inks: Inks) {
    if (!goal.inCorner) return drawText(goal.text, if (goal.onColumn) inks.surface else inks.quiet, Offset(goal.at.x, ground + goal.at.y))
    val hair = 1.dp.toPx()
    val middle = goal.at.y + goal.text.size.height / 2f
    drawLine(inks.goal, Offset(goal.at.x - 16 * hair, middle), Offset(goal.at.x - 5 * hair, middle), 1.5f * hair)
    drawText(goal.text, inks.quiet, goal.at)
}

/** The days below the columns; today is larger and in the light of the lamp, on e-ink it stands on a pill. */
private fun DrawScope.drawNames(chart: DayChart, names: List<TextLayoutResult?>, chosen: Int, top: Float, inks: Inks) {
    val hair = 1.dp.toPx()
    // Larger figures stand on the same line as the small ones.
    val line = names.maxOf { it?.firstBaseline ?: 0f }
    for (index in chart.days.indices) {
        val name = names[index] ?: continue
        val y = top + line - name.firstBaseline
        val x = chart.slots.center(index) - name.size.width / 2f
        val high = name.size.height.toFloat()
        if (index == chart.now && inks.eink) {
            // Where every day has its number the pill keeps to its own place.
            val pad = if (chart.slots.width > name.size.width) minOf(5 * hair, (chart.slots.width - name.size.width) / 2) else 5 * hair
            drawRoundRect(inks.text, Offset(x - pad, y - hair), Size(name.size.width + 2 * pad, high + 2 * hair), CornerRadius(minOf(9 * hair, high / 2 + hair)))
        }
        // The band is only two lines on e-ink; they must not run through the figure.
        else if (index == chosen && inks.eink && chart.numbers == null) drawRect(inks.surface, Offset(x - 2 * hair, y), Size(name.size.width + 4 * hair, high))
        val color = if (index == chart.now) (if (inks.eink) inks.surface else inks.main.color) else if (index == chosen) inks.text else inks.quiet
        drawText(name, color, Offset(x, y), alpha = if (chart.days[index] < chart.since && !inks.eink) 0.5f else 1f)
    }
}

private fun flagText(day: Int, value: Double, byWords: Boolean, today: Int, since: Int, named: Boolean): String {
    val name = if (named) "${shortDayName(day)}   " else ""
    return name + when {
        value > 0 -> amount(value, byWords, NBSP)
        day > today -> t("app.charts.days.ahead.short")
        day < since -> t("app.charts.days.uncounted.short")
        else -> t("ui.not.read")
    }
}

/** "пн 22". */
internal fun shortDayName(day: Int): String = t("app.charts.days.name.short", "weekday" to shortWeekday(day), "day" to day % 100)

private fun shortWeekday(day: Int): String = pick("ui.weekdays.short", weekday(day))

/** "2 ч 46 мин" or "42,9 тыс."; `between` parts hours from minutes, so that they can stand on two lines. */
private fun amount(value: Double, byWords: Boolean, between: String): String = when {
    !byWords && value < 60 -> t("app.charts.days.less.short")
    !byWords -> durationParts(value).joinToString(between) { "${it.number}$NBSP${it.unit}" }
    else -> shortWords(value.toLong(), between)
}

/** A day of a week that is wider than this has its name in one line. */
private val ONE_LINE = 80.dp
/** Between two numbers under the columns of a month; closer than that "22" and "23" are read as one number. */
private val NUMBER_AIR = 5.dp
/** So much smaller than elsewhere they may be for that. */
private const val SMALL_NUMBERS = 0.72f

private fun Density.dayNames(
    measurer: TextMeasurer, quiet: TextStyle, present: TextStyle, days: List<Int>, slots: Slots, now: Int, chosen: Int, eink: Boolean,
): List<TextLayoutResult?> {
    val hair = 1.dp.toPx()
    val week = days.size <= 7
    val oneLine = slots.width > ONE_LINE.toPx()
    fun wide(style: TextStyle) = measurer.measure("28", style).size.width.toFloat()
    // A number under every column where there is room for all, as on a tablet: as large as leaves air between them.
    val part = ((slots.width - NUMBER_AIR.toPx()) / wide(quiet)).coerceAtMost(0.9f)
    val every = !week && part >= SMALL_NUMBERS
    val small = if (every) quiet.smaller(part, this) else quiet
    // Today is larger than its neighbours and may not touch them; on e-ink its pill says enough.
    val today = when {
        !every -> present
        eink -> small.copy(color = present.color)
        else -> {
            val room = slots.width * 2 - wide(small) - NUMBER_AIR.toPx() * 1.5f
            if (room >= wide(present)) present else present.smaller(maxOf(room, wide(small)) / wide(present), this)
        }
    }
    val measured = days.mapIndexed { index, date ->
        // Else in a month the Mondays are named, and the first day when they are not near.
        val shown = week || every || index == now || index == chosen || weekday(date) == 0 || index == 0 && weekday(date) <= 3
        if (!shown) null
        else {
            val name = if (!week) "${date % 100}" else if (oneLine) shortDayName(date) else "${shortWeekday(date)}\n${date % 100}"
            measurer.measure(name, if (index == now) today else small)
        }
    }
    if (week || every) return measured
    fun close(a: Int, b: Int) =
        b >= 0 && abs(slots.center(a) - slots.center(b)) < ((measured[a]?.size?.width ?: 0) + (measured[b]?.size?.width ?: 0)) / 2f + 9 * hair
    // Today and the chosen day push their neighbours out.
    return measured.mapIndexed { index, name -> name.takeUnless { index != now && (close(index, now) || index != chosen && close(index, chosen)) } }
}

/** Between the numbers of two days that were equally long. */
private val TOLD_AIR = 7.dp

/** A number for every column: in one line where there is room, else hours over minutes; null when even that is too wide. */
private fun Density.dayNumbers(measurer: TextMeasurer, style: TextStyle, all: List<Column>, byWords: Boolean, slots: Slots): List<TextLayoutResult?>? =
    listOf(NBSP, "\n").firstNotNullOfOrNull { between ->
        all.map { if (it.told <= 0) null else measurer.measure(amount(it.told, byWords, between), style, softWrap = false) }
            .takeIf { numbers -> numbers.all { it == null || it.size.width <= slots.width - (if (between == NBSP) TOLD_AIR.toPx() else 0f) } }
    }

/** The room for a number over the longest day: the same whatever is lit and in whatever unit, or the page would move. */
private fun Density.numberRoom(measurer: TextMeasurer, style: TextStyle, slots: Slots, week: Boolean): Int {
    val (line, lines) = listOf(NBSP, "\n").map { measurer.measure(amount(36_600.0, byWords = false, it), style).size }
    return if (week && line.width > slots.width - TOLD_AIR.toPx()) lines.height else line.height
}

/** Finds a place for the words at the line of the goal where neither a column nor the edge of a pale one runs through them. */
private fun Density.goalWords(
    measurer: TextMeasurer, style: TextStyle, goal: Int, standing: List<Standing>, slots: Slots, broad: Float, scale: Float, best: Int, week: Boolean, eink: Boolean,
): GoalWords? {
    val hair = 1.dp.toPx()
    val whole = measurer.measure(t("app.charts.days.goal", "time" to duration(goal * 60.0)), style, maxLines = 1)
    val word = measurer.measure(t("app.charts.days.goal.short"), style, maxLines = 1)
    val line = goal * 60 * scale
    val over = line + whole.size.height + 3 * hair
    val y = 3 * hair - over
    // Over days that stay below the line, best over several of them.
    val need = ceil((whole.size.width + 4 * hair) / slots.width).toInt()
    quietDays(standing.map { maxOf(it.reach, it.pale) }, line, need)?.let {
        return GoalWords(whole, Offset(slots.right(it + need - 1) - whole.size.width, y))
    }
    // One word is narrow enough to stand wholly before a pale column.
    val fits = word.size.width + 4 * hair < broad
    quietDays(standing.map { if (fits && it.pale > over) it.reach else maxOf(it.reach, it.pale) }, line, 1)?.let {
        if (word.size.width < slots.width) return GoalWords(word, Offset(slots.center(it) - word.size.width / 2f, y))
    }
    // Else on a column that is high enough and has its number above; on e-ink patterns would run through it.
    if (fits && !eink) standing.indices.lastOrNull { standing[it].top > over && standing[it].foot >= over }?.let {
        return GoalWords(word, Offset(slots.center(it) - word.size.width / 2f, y), onColumn = true)
    }
    if (week) return null
    // Else in the corner above the chart that the best day leaves free.
    val right = slots.right(slots.count - 1)
    return GoalWords(whole, Offset(if (best < 0 || slots.center(best) > right / 2) 16 * hair else right - whole.size.width, 3 * hair), inCorner = true)
}

private fun Modifier.daysSemantics(
    report: ReadingReport, days: List<Int>, today: Int, since: Int, chosen: Int, best: Int, onDay: (Int?) -> Unit,
): Modifier = clearAndSetSemantics {
    fun name(index: Int): String = fullDay(days[index], today)
    fun said(index: Int): String {
        val bar = report.bars[index]
        return when {
            bar.seconds > 0 -> saidTogether(listOf(duration(bar.seconds), words(bar.words.toLong())) + bar.books.indices.filter { bar.books[it] > 0 }.map { report.books[it].title })
            days[index] > today -> t("app.charts.days.ahead.spoken")
            days[index] < since -> t("app.charts.days.uncounted.spoken")
            else -> t("app.charts.days.none.spoken")
        }
    }
    contentDescription = if (best < 0) t("app.charts.days.spoken.none") else t("app.charts.days.spoken", "day" to name(best), "said" to said(best))
    stateDescription = if (chosen < 0) t("app.charts.days.unchosen.spoken") else t("app.charts.said.spoken", "what" to name(chosen), "said" to said(chosen))
    pieces(days.size, maxOf(chosen, 0)) { onDay(days[it]) }
    if (chosen >= 0) customActions = listOf(CustomAccessibilityAction(t("app.charts.days.close.spoken")) { onDay(null); true })
}
