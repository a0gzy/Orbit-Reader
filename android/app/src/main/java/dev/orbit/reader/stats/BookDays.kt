package dev.orbit.reader.stats

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.say.grouped
import dev.orbit.reader.say.t

/** All days of a book by whole weeks, Monday first; also those without reading. A place counts days from that Monday. */
internal class BookSpan(days: List<DayTotal>, last: Int) {
    val monday: Int = boundsOf(Span.Week, days.first().date.toInt()).first
    val weeks: Int = daysBetween(monday, last).coerceAtLeast(0) / 7 + 1
    /** Where the first day stands, and the last one that is shown. */
    val first: Int = daysBetween(monday, days.first().date.toInt())
    val last: Int = daysBetween(monday, last).coerceAtLeast(first)
    private val totals = arrayOfNulls<DayTotal>(weeks * 7)

    init {
        for (day in days) index(day.date.toInt()).let { if (it in totals.indices) totals[it] = day }
    }

    fun index(date: Int): Int = daysBetween(monday, date)
    fun date(index: Int): Int = addDays(monday, index)
    operator fun get(index: Int): DayTotal? = totals.getOrNull(index)
    fun read(index: Int): Boolean = (get(index)?.seconds ?: 0.0) > 0
    fun week(week: Int): List<DayTotal> = (week * 7 until week * 7 + 7).mapNotNull { totals.getOrNull(it) }
    /** The last day of a week with reading, null when there was none in it. */
    fun lastRead(week: Int): Int? = (week * 7 + 6 downTo week * 7).firstOrNull(::read)

    /** The nearest day with reading, the later one when two are as near. */
    fun nearest(index: Int): Int? = totals.indices.firstNotNullOfOrNull { step ->
        if (read(index + step)) index + step else if (read(index - step)) index - step else null
    }
}

/** Until when the days of a book are shown: a pause is a part of the picture, but not a whole empty year. */
internal fun lastBookDay(days: List<DayTotal>, today: Int, finished: Boolean): Int {
    val last = days.last().date.toInt()
    val pause = daysBetween(last, today)
    return if (finished || pause > maxOf(14, days.size)) last else maxOf(last, today)
}

/**
 * The days of a book. Above all of them, or their weeks when there are many: a finger leafs through them.
 * The chosen week stands in the light, and the light falls on its page in the diary below: its days with
 * their hours, the chosen one opened.
 */
@Composable
internal fun BookDays(
    span: BookSpan,
    today: Int,
    /** The chosen day. */
    day: Int,
    pick: (Int) -> Unit,
    byWords: Boolean,
    showWords: (Boolean) -> Unit,
    /** Seconds by weekday and hour in the week of [day]; null while they are being loaded. */
    hours: List<Double>?,
    /** The chapters read on a day, "главы 7–9"; empty when nobody can tell. */
    chapters: (Int) -> String,
    modifier: Modifier = Modifier,
    /** Leads to everything that was read on a day; null when there is no such page to go to. */
    openDay: ((Int) -> Unit)? = null,
) {
    val tones = rememberTones()
    val chosen = span.index(day)
    val week = chosen.floorDiv(7).coerceIn(0, span.weeks - 1)
    Section(t("app.charts.book.days"), modifier, aside = { UnitSwitch(byWords, show = showWords) }) {
        if (span.weeks > 1) BookDaysAbove(span, chosen, byWords, tones, pick)
        BookWeekTitle(span, week, today, byWords, tones, pick)
        // The fullest hour of the week is the highest column; a few minutes are not blown up to an hour.
        val most = remember(hours) { (hours?.max() ?: 0.0).coerceAtLeast(20 * 60.0) }
        val rows = remember(hours) { hours?.chunked(24) }
        // The diary begins with the first day of the book and ends with the last: lines around them would say nothing.
        for (index in 0..6) {
            val at = week * 7 + index
            if (at !in span.first..span.last) continue
            val date = span.date(at)
            val open = at == chosen
            BookDayRow(date, span[at], rows?.get(index), most, open, today, byWords, if (open) chapters(date) else "", tones, openDay, pick)
        }
        BookHourNames(tones, openDay != null)
    }
}

/** All days as columns; the chosen week is lit and throws its light down. */
@Composable
private fun BookDaysAbove(span: BookSpan, chosen: Int, byWords: Boolean, tones: BookTones, pick: (Int) -> Unit) {
    val measurer = rememberTextMeasurer(24)
    val style = axisStyle().copy(color = tones.quiet)
    val density = LocalDensity.current
    BoxWithConstraints {
        val room = constraints.maxWidth.toFloat()
        val painter = remember(span, byWords, tones, room, density, measurer, style) {
            BookDaysPainter(span, byWords, tones, room, density, measurer, style)
        }
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(with(density) { painter.height.toDp() })
                .graphicsLayer()
                .semantics { contentDescription = if (painter.byWeek) t("app.charts.book.weeks.spoken") else t("app.charts.book.days.spoken") }
                .scrubPieces(chosen, at = { painter.dayAt(it.x) ?: -1 }) { day, _ -> pick(span.date(day)) }
        ) { with(painter) { paint(chosen) } }
    }
}

/** Draws the columns above the diary. What does not depend on the chosen day is made once. */
private class BookDaysPainter(
    private val span: BookSpan, byWords: Boolean, private val tones: BookTones, room: Float,
    density: Density, measurer: TextMeasurer, style: TextStyle,
) : Density by density {
    /** Too many days for columns of their own: then a column is a week. */
    val byWeek: Boolean = room / (span.weeks * 7) < 5.dp.toPx()
    private val count = if (byWeek) span.weeks else span.weeks * 7
    private val pitch = minOf(room / count, 30.dp.toPx())
    private val values = FloatArray(count) { slot ->
        val days = if (byWeek) span.week(slot) else listOfNotNull(span[slot])
        (if (byWords) days.sumOf { it.words.toDouble() } else days.sumOf { it.seconds }).toFloat()
    }
    private val axis = values.max().toDouble().let { if (byWords) wordsAxis(it) else timeAxis(it) }
    private val names = axis.labels.map { measurer.measure(it, style, maxLines = 1) }
    /** Months by the column in which they begin. */
    private val months = (0 until span.weeks * 7).filter { it == 0 || span.date(it) % 100 == 1 }
        .map { (if (byWeek) it / 7 else it) to measurer.measure(monthShort(span.date(it) / 100 % 100), style, maxLines = 1) }

    private val line = names[0].size.height.toFloat()
    private val high = 92.dp.toPx()
    private val top = line * 0.6f
    private val floor = top + high
    val height: Float = floor + line + 16.dp.toPx()
    private val gap = if (pitch > 6.dp.toPx()) 2.dp.toPx() else 1.dp.toPx()
    private val wide = (pitch - gap).coerceAtMost(20.dp.toPx())
    private val light = Brush.verticalGradient(listOf(tones.edge.copy(alpha = 0.5f), tones.edge.copy(alpha = 0.06f)), floor, height)
    /** The columns of the open week, and all others a step back. */
    private val near = arrayOfNulls<Brush>(count)
    private val far = arrayOfNulls<Brush>(count)
    private val beam = Path()

    /** The day meant by a finger: in a week its last one with reading; an empty day gives way to its neighbour. */
    fun dayAt(x: Float): Int? {
        val slot = (x / pitch).toInt().coerceIn(0, count - 1)
        return if (byWeek) span.lastRead(slot) ?: span.nearest(slot * 7 + 6) else span.nearest(slot)
    }

    fun DrawScope.paint(chosen: Int) {
        val week = chosen.floorDiv(7).coerceIn(0, span.weeks - 1)
        val lamp = if (byWeek) week * pitch else week * 7 * pitch
        // The scale is written away from the open week: over a lit column it would be taken for its number.
        val left = lamp > size.width / 2
        axis.ticks.forEachIndexed { index, value ->
            val y = floor - high * (value / axis.top).toFloat()
            drawLine(if (index == 0) tones.quiet.copy(alpha = 0.6f) else tones.grid, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
            if (index > 0 && (index == axis.ticks.lastIndex || axis.ticks.size < 4)) {
                drawText(names[index], topLeft = Offset(if (left) 0f else size.width - names[index].size.width, y - line - 1.dp.toPx()))
            }
        }
        light(lamp, if (byWeek) pitch else 7 * pitch)
        for (slot in 0 until count) {
            if (values[slot] <= 0) continue
            val mine = if (byWeek) slot == week else slot / 7 == week
            val lit = if (byWeek) mine else slot == chosen
            val tall = (high * values[slot] / axis.top.toFloat()).coerceAtLeast(2.dp.toPx())
            val x = pitch * (slot + 0.5f) - wide / 2
            // On e-ink the open week is black, the others are outlines, and a point says which day is open.
            if (tones.eink || lit) drawBlock(Rect(x, floor - tall, x + wide, floor), Ink(tones.glow, if (tones.eink && !mine) Fill.Outline else Fill.Solid), PIECE_ROUND.toPx())
            else {
                val all = if (mine) near else far
                val brush = all[slot] ?: tones.column(floor - tall, floor, back = !mine).also { all[slot] = it }
                drawRect(brush, Offset(x, floor - tall), Size(wide, tall))
            }
            if (tones.eink && lit && !byWeek) drawCircle(tones.text, 2.dp.toPx(), Offset(x + wide / 2, floor + 4.dp.toPx()))
        }
        var free = -1f
        // A month that only lends its last days to the first week leaves the place to the one that was read in.
        val first = if (months.size > 1 && months[1].first * pitch < months[0].second.size.width + 14.dp.toPx()) 1 else 0
        for ((slot, text) in months.drop(first)) {
            val x = slot * pitch
            if (x < free || x + text.size.width + 4.dp.toPx() > size.width) continue
            if (slot > 0) drawLine(tones.quiet.copy(alpha = 0.6f), Offset(x, floor), Offset(x, floor + 5.dp.toPx()), 1.dp.toPx())
            drawText(text, topLeft = Offset(x + if (slot > 0) 4.dp.toPx() else 0f, floor + 4.dp.toPx()))
            free = x + text.size.width + 14.dp.toPx()
        }
    }

    /** The open week, and its light over the whole width of the page below. */
    private fun DrawScope.light(from: Float, width: Float) {
        if (tones.eink) {
            drawLine(tones.text, Offset(from, floor), Offset(0f, height), 1.dp.toPx())
            drawLine(tones.text, Offset(from + width, floor), Offset(size.width, height), 1.dp.toPx())
            return
        }
        drawRect(tones.band, Offset(from, top), Size(width, high))
        beam.rewind()
        beam.moveTo(from, floor)
        beam.lineTo(from + width, floor)
        beam.lineTo(size.width, height)
        beam.lineTo(0f, height)
        beam.close()
        drawPath(beam, light)
    }
}

/** The dates of the open page and its sum, between the arrows to its neighbours. */
@Composable
private fun BookWeekTitle(span: BookSpan, week: Int, today: Int, byWords: Boolean, tones: BookTones, pick: (Int) -> Unit) {
    val from = span.date(week * 7)
    val days = span.week(week)
    val sum = if (byWords) words(days.sumOf { it.words.toLong() }) else duration(days.sumOf { it.seconds })
    // To the nearest week with reading, or the page would open on nothing.
    val move = { step: Int ->
        generateSequence(week + step) { it + step }.takeWhile { it in 0 until span.weeks }
            .firstNotNullOfOrNull { span.lastRead(it) }?.let { { pick(span.date(it)) } }
    }
    val alone = span.weeks == 1
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        if (!alone) Step(-1, t("app.charts.book.week.before.spoken"), Modifier.offset(x = (-14).dp), move(-1))
        Text(
            buildAnnotatedString {
                val dates = range(from, addDays(from, 6), today)
                append(saidTogether(listOf(dates, sum)))
                addStyle(SpanStyle(color = tones.quiet, fontWeight = FontWeight.Medium), dates.length, length)
            },
            Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, maxLines = 2,
            textAlign = if (alone) TextAlign.Start else TextAlign.Center
        )
        if (!alone) Step(1, t("app.charts.book.week.after.spoken"), Modifier.offset(x = 14.dp), move(1))
    }
}

/** Room for the name of the day on the left and for the numbers on the right of the hours. */
@Composable
private fun daySides(leads: Boolean): Pair<Dp, Dp> {
    val scale = LocalDensity.current.fontScale.coerceIn(1f, 1.5f)
    // On a wide page the numbers are set larger than the 12 sp of a phone.
    val letters = MaterialTheme.typography.labelSmall.fontSize.value / 12f
    return 48.dp * scale to 84.dp * scale * letters + if (leads) 12.dp else 0.dp
}

/** A line of the diary: the day, when it was read, how long. The open one is taller and tells more. */
@Composable
private fun BookDayRow(
    date: Int, total: DayTotal?, hours: List<Double>?, most: Double, open: Boolean, today: Int, byWords: Boolean, chapters: String,
    tones: BookTones, openDay: ((Int) -> Unit)?, pick: (Int) -> Unit,
) {
    val (left, right) = daySides(openDay != null)
    val read = (total?.seconds ?: 0.0) > 0
    val scale = LocalDensity.current.fontScale.coerceIn(1f, 1.6f)
    val height = animateDpAsState((if (open) 66.dp else 36.dp) * scale, if (tones.eink) snap() else changing(), label = "row")
    // The hour that was tapped in the open row.
    var hour by remember(date, open) { mutableIntStateOf(-1) }
    val said = if (total == null || !read) t("app.charts.book.not.read.in")
    else saidTogether(listOf(duration(total.seconds), words(total.words.toLong()), bookHoursInWords(hours), chapters))
    val shape = RoundedCornerShape(TOUCH_ROUND)
    Row(
        Modifier
            .fillMaxWidth()
            .growing(height)
            .clip(shape)
            .then(
                if (!open) Modifier
                else if (tones.eink) Modifier.border(1.5f.dp, tones.text, shape)
                else Modifier.background(tones.band)
            )
            .then(if (read && !open) Modifier.clickable(role = Role.Button) { pick(date) } else Modifier)
            .clearAndSetSemantics {
                contentDescription = t("app.charts.said.spoken", "what" to fullDay(date, today), "said" to said)
                selected = open
                if (open && openDay != null) customActions = listOf(CustomAccessibilityAction(t("app.charts.book.day.whole.spoken")) { openDay(date); true })
            },
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            shortDayName(date), Modifier.width(left).padding(start = 8.dp), maxLines = 1, softWrap = false,
            style = MaterialTheme.typography.labelMedium, fontWeight = if (open) FontWeight.Bold else FontWeight.SemiBold,
            color = if (open || date == today) tones.text else if (read || tones.eink) tones.quiet else tones.quiet.copy(alpha = 0.6f)
        )
        BookHourBars(hours, most, read, open, hour, tones, Modifier.weight(1f).fillMaxHeight()) { hour = if (it == hour) -1 else it }
        Box(Modifier.width(right).fillMaxHeight(), contentAlignment = Alignment.CenterEnd) {
            if (total != null && read) BookDayNumbers(total, hours, hour, open, byWords, chapters, tones, openDay?.let { { it(date) } })
        }
    }
}

/** The numbers of a day; in the open row those of the tapped hour, and the way to everything read on that day. */
@Composable
private fun BookDayNumbers(
    total: DayTotal, hours: List<Double>?, hour: Int, open: Boolean, byWords: Boolean, chapters: String, tones: BookTones, lead: (() -> Unit)?,
) {
    val type = MaterialTheme.typography
    val count = total.words.toLong()
    val time = duration(total.seconds)
    val seconds = hours?.getOrNull(hour)
    val lines = when {
        !open -> listOf(if (byWords) grouped(count) else time)
        seconds != null -> listOf(hourRange(hour), duration(seconds), chapters)
        byWords -> listOf(words(count), time, chapters)
        else -> listOf(time, words(count), chapters)
    }
    Row(
        if (!open || lead == null) Modifier.fillMaxHeight()
        else Modifier.fillMaxHeight().clickable(role = Role.Button, onClickLabel = t("app.charts.book.day.whole.spoken"), onClick = lead),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(horizontalAlignment = Alignment.End) {
            lines.filter { it.isNotEmpty() }.forEachIndexed { index, text ->
                Text(
                    text, style = if (index == 0) type.labelMedium else type.labelSmall,
                    fontWeight = if (index == 0 && open) FontWeight.Bold else FontWeight.SemiBold,
                    color = if (index == 0 && open) tones.text else tones.quiet, maxLines = 1, softWrap = false
                )
            }
        }
        Box(Modifier.width(if (lead == null) 8.dp else 20.dp), contentAlignment = Alignment.Center) {
            if (open && lead != null) Chevron(tones.inks.link)
        }
    }
}

/** As high as `height` says; it is read while laying out, so a growing row is not composed for every frame. */
private fun Modifier.growing(height: State<Dp>): Modifier = layout { measurable, constraints ->
    val high = height.value.roundToPx()
    val placed = measurable.measure(constraints.copy(minHeight = high, maxHeight = high))
    layout(placed.width, high) { placed.place(0, 0) }
}

/** When a day was read, for those who hear it: "с 21 до 23 ч" for one stretch, "между 8 и 23 ч" with pauses. */
internal fun bookHoursInWords(hours: List<Double>?): String {
    val read = hours?.indices?.filter { hours[it] >= 60 }.orEmpty()
    if (read.isEmpty()) return ""
    val (from, to) = read.first() to read.last() + 1
    return if (to - from == read.size) t("app.charts.book.hours.spoken", "from" to from, "to" to to) else t("app.charts.book.hours.between.spoken", "from" to from, "to" to to)
}

/** The hours of one day: a column as high as the minutes that were read in it. */
@Composable
private fun BookHourBars(
    hours: List<Double>?, most: Double, read: Boolean, open: Boolean, hour: Int, tones: BookTones, modifier: Modifier, pick: (Int) -> Unit,
) {
    val choose by rememberUpdatedState(pick)
    Canvas(
        if (!open || hours == null) modifier else modifier.pointerInput(hours) {
            detectTapGestures { touch ->
                val at = (touch.x / size.width * 24).toInt().coerceIn(0, 23)
                fun full(hour: Int) = (hours.getOrNull(hour) ?: 0.0) >= 1
                // Columns are thinner than a finger: the nearest one with reading is meant.
                (0..2).firstNotNullOfOrNull { step -> if (full(at + step)) at + step else if (full(at - step)) at - step else null }?.let(choose)
            }
        }
    ) {
        val floor = size.height - 7.dp.toPx()
        val slot = size.width / 24
        // Lines through the whole page keep the hours of all days in step.
        for (at in 0..24 step 6) drawLine(tones.grid, Offset(slot * at, 0f), Offset(slot * at, size.height), 1.dp.toPx())
        if (read) drawLine(tones.quiet.copy(alpha = if (open) 0.7f else 0.45f), Offset(0f, floor), Offset(size.width, floor), 1.dp.toPx())
        if (hours == null) return@Canvas
        val wide = slot - 1.5f.dp.toPx()
        for (at in 0..23) {
            if (hours[at] < 1) continue
            val tall = ((floor - 5.dp.toPx()) * (hours[at] / most).coerceAtMost(1.0)).toFloat().coerceAtLeast(2.dp.toPx())
            val x = slot * at + (slot - wide) / 2
            drawBlock(Rect(x, floor - tall, x + wide, floor), Ink(if (at == hour) tones.title else if (open) tones.glow else tones.calm), PIECE_ROUND.toPx())
        }
    }
}

@Composable
private fun BookHourNames(tones: BookTones, leads: Boolean) {
    val (left, right) = daySides(leads)
    Row(Modifier.fillMaxWidth().clearAndSetSemantics { }) {
        Spacer(Modifier.width(left))
        BoxWithConstraints(Modifier.weight(1f)) {
            for (at in 0..24 step 6) {
                Box(Modifier.width(40.dp).offset(x = maxWidth * (at / 24f) - 20.dp), contentAlignment = Alignment.TopCenter) {
                    Text("$at", style = axisStyle(), color = tones.quiet, maxLines = 1)
                }
            }
        }
        Spacer(Modifier.width(right))
    }
}
