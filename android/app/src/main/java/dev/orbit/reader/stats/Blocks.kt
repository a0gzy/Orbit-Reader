package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.say.list
import dev.orbit.reader.say.pick
import dev.orbit.reader.say.sentence
import dev.orbit.reader.say.t
import kotlin.math.sqrt

// Small parts of the page that say more with a drawing than with a list.

/** The cell of the map of hours under a finger: the row is the weekday, the column the hour; the nearest one wins. */
internal fun cellAt(x: Float, y: Float, left: Float, slot: Float, row: Float): Int =
    ((y / row).toInt().coerceIn(0, 6)) * 24 + ((x - left) / slot).toInt().coerceIn(0, 23)

/** Radius of a star for its time against the longest: the area tells the time, and one minute can still be seen. */
internal fun starRadius(seconds: Double, most: Double, largest: Float, smallest: Float): Float =
    if (seconds < 60 || most <= 0) 0f else (largest * sqrt(seconds / most).toFloat()).coerceAtLeast(smallest)

/** The shade of a star, 1 to 4: against the longest one, so that every map has its bright ones. */
internal fun starLevel(seconds: Double, most: Double): Int {
    val part = seconds / most
    return if (part >= 0.72) 4 else if (part >= 0.42) 3 else if (part >= 0.16) 2 else 1
}

/**
 * When one reads: every hour of the week is a star, the larger the longer it was read. A tap or a
 * sideways drag tells a star; an upward drag scrolls the page, because this map takes a finger
 * only after it has moved sideways.
 */
@Composable
internal fun WhenYouRead(report: ReadingReport, modifier: Modifier = Modifier) {
    val inks = LocalInks.current
    val week = report.weekHours
    val measurer = rememberTextMeasurer(16)
    val style = MaterialTheme.typography.labelSmall
    val axis = axisStyle()
    val names = remember(measurer, style) { list("ui.weekdays.short").map { measurer.measure(it, style, maxLines = 1) } }
    val hours = remember(measurer, axis) { listOf(0, 3, 6, 9, 12, 15, 18, 21, 24).map { it to measurer.measure("$it", axis, maxLines = 1) } }
    val most = remember(week) { week.max() }
    var picked by remember(report.from, report.to) { mutableIntStateOf(-1) }
    val density = LocalDensity.current
    val line = with(density) { names[0].size.height.toDp() }
    val foot = with(density) { hours[0].second.size.height.toDp() }
    val left = with(density) { names.maxOf { it.size.width }.toDp() } + 8.dp
    val row = max(21.dp, line + 3.dp)
    // Bound to the period and not to its numbers, see [DayColumns].
    val grown = remember(report.from, report.to) { Animatable(if (inks.eink) 1f else 0f) }
    LaunchedEffect(grown) { grown.animateTo(1f, arriving()) }

    val habit = remember(week) { habitText(report.hours) }
    val favourite = remember(week) { if (report.activeDays >= 14u) favouriteDay(week) else null }
    Column(modifier) {
        val usual = listOfNotNull(habit ?: t("app.stats.habit.soon"), favourite).sentences()
        val hour = if (picked < 0) null else sentence(
            t(
                "app.stats.habit.hour", "weekday" to pick("ui.weekdays.short", picked / 24), "hours" to hourRange(picked % 24),
                "time" to if (week[picked] < 60) t("app.stats.day.none") else duration(week[picked])
            )
        )
        Told(usual, hour)
        Spacer(Modifier.height(12.dp))
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(row * 7 + foot + 7.dp)
                .semantics {
                    contentDescription = listOfNotNull(t("app.stats.habit.spoken"), habit?.let(::unmarked)).joinToString(" ")
                    if (hour != null) stateDescription = unmarked(hour)
                    val most = week.indices.maxBy { week[it] }
                    pieces(week.size, if (picked < 0) most else picked) { picked = it }
                    customActions = listOf(CustomAccessibilityAction(t("app.stats.habit.most.spoken")) { picked = most; true })
                }
                .scrubPieces(
                    picked,
                    at = { cellAt(it.x, it.y, left.toPx(), (size.width - left.toPx()) / 24, row.toPx()) }
                ) { cell, tapped -> picked = if (tapped && cell == picked) -1 else cell }
        ) {
            val start = left.toPx()
            val slot = (size.width - start) / 24
            val high = row.toPx()
            val largest = minOf(slot, high) * 0.47f
            val smallest = 1.4.dp.toPx()
            if (picked >= 0) {
                // The row and the column of the chosen hour, so that the eye finds its names.
                val y = high * (picked / 24)
                val x = start + slot * (picked % 24)
                drawRect(inks.band, Offset(start, y), Size(size.width - start, high), alpha = if (inks.eink) 0f else 0.7f)
                drawRect(inks.band, Offset(x, 0f), Size(slot, high * 7), alpha = if (inks.eink) 0f else 0.7f)
            }
            for (day in 0..6) {
                val name = names[day]
                drawText(name, if (picked / 24 == day && picked >= 0) inks.text else inks.quiet, Offset(0f, high * (day + 0.5f) - name.size.height / 2f))
                for (hour in 0..23) {
                    val seconds = week[day * 24 + hour]
                    val at = Offset(start + slot * (hour + 0.5f), high * (day + 0.5f))
                    val radius = starRadius(seconds, most, largest, smallest) * grown.value
                    val level = starLevel(seconds, most)
                    if (radius == 0f) drawCircle(inks.quiet, 0.6.dp.toPx(), at, alpha = 0.45f)
                    else {
                        // The hours with the most reading are lamps: they light the air around them.
                        if (level == 4 && inks.dark && !inks.eink) drawCircle(inks.heat[4], radius * 1.75f, at, alpha = 0.14f)
                        drawCircle(inks.heat[level], radius, at)
                    }
                    if (picked == day * 24 + hour) drawCircle(inks.text, maxOf(radius, 3.dp.toPx()) + 2.5.dp.toPx(), at, style = Stroke(1.5.dp.toPx()))
                }
            }
            // Hours stand between the stars, at the moment they name.
            val y = high * 7 + 6.dp.toPx()
            val step = if (hours.last().second.size.width * 2f < slot * 3) 1 else 2
            for (index in hours.indices step step) {
                val (hour, text) = hours[index]
                val half = text.size.width / 2f
                drawText(text, inks.quiet, Offset((start + slot * hour - half).within(size.width - 2 * half), y))
            }
        }
    }
}

/** One device with its time. Shades belong to a device by its `slot` and not by its place in a list, which changes with the period. */
internal class DeviceTime(val slot: Int, val name: String, val seconds: Double)

private val DEVICE_BAR = 34.dp

/** Time by device: one bar, every device as long as its part of the time, with its share in it; names and times under it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DeviceShares(devices: List<DeviceTime>, modifier: Modifier = Modifier, shade: ((Int) -> Ink)? = null) {
    val inks = LocalInks.current
    val total = devices.sumOf { it.seconds }.coerceAtLeast(1.0)
    fun ink(slot: Int) = shade?.invoke(slot) ?: inks.device(slot)
    val style = figureStyle(20)
    val measurer = rememberTextMeasurer(8)
    val shown = devices.filter { it.seconds > 0 }
    val shares = remember(shown, style, measurer) { shown.map { measurer.measure(percent(it.seconds / total), style, maxLines = 1, softWrap = false) } }
    val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
    Column(modifier.fillMaxWidth()) {
        Canvas(Modifier.fillMaxWidth().height(DEVICE_BAR * scale.coerceAtMost(1.5f)).clearAndSetSemantics { }) {
            val gap = 2.dp.toPx()
            val room = size.width - gap * (shown.size - 1)
            val pad = 9.dp.toPx()
            // Every piece has room for its number; what the short ones take beyond their part is missing for the long ones.
            val least = (shares.maxOfOrNull { it.size.width } ?: 0) + pad * 2
            val lengths =
                if (least * shown.size <= room) chapterWidths(shown.map { it.seconds.toInt() }, room, least)
                else FloatArray(shown.size) { (room * shown[it].seconds / total).toFloat() }
            var left = 0f
            shown.forEachIndexed { index, device ->
                val fill = ink(device.slot)
                drawBlock(left, 0f, left + lengths[index], size.height, fill, PIECE_ROUND.toPx(), PIECE_ROUND.toPx())
                val text = shares[index]
                if (text.size.width + pad * 1.4f <= lengths[index]) {
                    val at = Offset(left + pad, (size.height - text.size.height) / 2f)
                    // On e-ink a pattern lies under the number: it gets ground of its own.
                    if (inks.eink && fill.fill != Fill.Solid) drawRect(inks.surface, at - Offset(3.dp.toPx(), 0f), Size(text.size.width + 6.dp.toPx(), text.size.height.toFloat()))
                    drawText(text, if (!inks.eink) inks.on(fill.color) else if (fill.fill == Fill.Solid) inks.surface else inks.text, at)
                }
                left += lengths[index] + gap
            }
        }
        Spacer(Modifier.height(10.dp))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (device in devices) Row(Modifier.semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically) {
                Canvas(Modifier.size(9.dp)) { drawBlock(Rect(Offset.Zero, size), ink(device.slot), 2.dp.toPx(), 2.dp.toPx()) }
                Spacer(Modifier.width(7.dp))
                Facts("${device.name} *${duration(device.seconds)}*", style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

/** Which book is lit in the figure, and the way to put its light out. The figures above it tell its time. */
@Composable
internal fun LitBook(book: ReportBook, off: () -> Unit, modifier: Modifier = Modifier) {
    val ink = LocalBookInks.current.of(book.id)
    val inks = LocalInks.current
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier
            .clip(shape)
            .drawBehind { drawRect(Brush.horizontalGradient(listOf(ink.deep, ink.foot))) }
            .then(if (inks.eink) Modifier.border(1.dp, inks.text, shape) else Modifier)
            .clickable(onClickLabel = t("app.stats.book.unlight.spoken"), role = Role.Button, onClick = off)
            .heightIn(min = 40.dp)
            .padding(start = 14.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(Modifier.size(8.dp).clip(CircleShape).drawBehind { drawRect(ink.bar) })
        Spacer(Modifier.width(9.dp))
        Text(book.name, Modifier.weight(1f, fill = false), style = bookStyle(17, ink.on), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Spacer(Modifier.width(10.dp))
        Sign(Signs.CROSS, size = 18.dp, line = 2.4f) { ink.on }
    }
}

/** The way back from one book to all of them: like the switch of the unit a sign and what a tap gives. */
@Composable
internal fun AllBooks(show: () -> Unit) = SignWords(Signs.CROSS, t("app.stats.books.all.button"), Modifier.padding(end = 8.dp), show)

/** The book that is being read, in one line: for a day on which nothing was read yet. */
@Composable
internal fun ReadOnLine(book: ReportBook, about: () -> Unit, open: ((String) -> Unit)?, modifier: Modifier = Modifier) {
    val inks = LocalInks.current
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).clip(RoundedCornerShape(TOUCH_ROUND)).clickable(onClickLabel = t("ui.about"), onClick = about).padding(vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            SpineCover(book, 44.dp)
            Spacer(Modifier.width(14.dp))
            Column(Modifier.weight(1f)) {
                Text(book.name, style = bookStyle(18), maxLines = 2, overflow = TextOverflow.Ellipsis)
                Spacer(Modifier.height(6.dp))
                Canvas(Modifier.fillMaxWidth().height(4.dp)) {
                    drawBlock(Rect(Offset.Zero, size), if (inks.eink) Ink(inks.text, Fill.Outline) else Ink(inks.track), 2.dp.toPx(), 2.dp.toPx())
                    drawBlock(Rect(0f, 0f, (size.width * book.percent).coerceAtLeast(size.height), size.height), inks.main, 2.dp.toPx(), 2.dp.toPx())
                }
            }
        }
        if (book.onShelf && open != null) {
            Spacer(Modifier.width(12.dp))
            Link(t("ui.read")) { open(book.id) }
        }
    }
}
