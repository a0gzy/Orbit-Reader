package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.sentence
import dev.orbit.reader.say.t
import java.time.LocalTime

/**
 * The day in words under its circle: every sitting with a book in a row, from when to when, how
 * long and how many words. Hours in a row with the same book are one sitting, not a list of equal
 * covers. A row leads to the page of its book; while an hour is chosen, its rows stand out.
 */
@Composable
internal fun DayDiary(report: ReadingReport, hour: Int?, onBook: (String) -> Unit, modifier: Modifier = Modifier) {
    val rows = remember(report) { sittings(report.bars.map { it.books }, report.bars.map { bar -> bar.bookWords.map { it.toLong() } }) }
    // Nothing was read in the chosen hour: then no row is meant, and none is put aside.
    val meant = hour != null && rows.any { hour >= it.from && hour < it.to }
    Column(modifier.fillMaxWidth()) {
        rows.forEachIndexed { index, row ->
            // The name of a part of the day stands where it begins, as in a diary.
            val named = index == 0 || rows[index - 1].partOfDay() != row.partOfDay()
            val here = meant && hour >= row.from && hour < row.to
            SittingRow(report.books[row.book], row, named, faded = meant && !here, marked = here) { onBook(report.books[row.book].id) }
        }
    }
}

/** `faded`, `marked`: another hour is chosen, or one of this row. E-ink has no pale tones, there the time of the row stands on a pill. */
@Composable
private fun SittingRow(book: ReportBook, row: Sitting, named: Boolean, faded: Boolean, marked: Boolean, open: () -> Unit) {
    val inks = LocalInks.current
    val pill = marked && inks.eink
    val behind = if (pill) Modifier.background(inks.text, RoundedCornerShape(7.dp)).padding(horizontal = 5.dp) else Modifier
    // Large letters leave no room for a column with the time.
    val scale = LocalDensity.current.fontScale
    val large = scale > 1.3f
    val seen = animateFloatAsState(if (faded && !inks.eink) 0.38f else 1f, following(), label = "seen")
    val time = "${row.from}–${row.to}"
    val told = listOf(row.partOfDay(), hourRange(row.from, row.to - row.from)).listed()
    Row(
        Modifier
            .fillMaxWidth()
            .graphicsLayer { alpha = seen.value }
            .clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(onClickLabel = t("ui.about"), role = Role.Button, onClick = open)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (!large) Column(Modifier.width(66.dp * scale.coerceAtLeast(1f)).clearAndSetSemantics { contentDescription = told }) {
            Text(time, behind, style = figureStyle(21, if (pill) inks.surface else inks.text), maxLines = 1, softWrap = false)
            if (named) Text(row.partOfDay(), style = MaterialTheme.typography.bodySmall, color = inks.quiet, maxLines = 1, softWrap = false)
        }
        SpineCover(book, if (large) 44.dp else 34.dp)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            if (large) Text(
                sentence(told), behind,
                style = MaterialTheme.typography.bodySmall, color = if (pill) inks.surface else inks.quiet
            )
            Text(book.name, style = bookStyle(18), maxLines = 2, overflow = TextOverflow.Ellipsis)
            Facts("*${duration(row.seconds)}*$DOT${words(row.words)}", style = MaterialTheme.typography.bodySmall)
        }
        Chevron(inks.quiet, Modifier.padding(start = 4.dp))
    }
}

/**
 * The chosen day opened right under its column, before one goes inside: its hours as a strip, its
 * books and the way in. `day` is null while none is chosen; the panel folds by itself then.
 *
 * `period` is the report of the week or the month: it knows the time, the words and the books of the
 * day at once. `report` is the report of that one day, null while it is being loaded; only the
 * hours wait for it. `since`: see [DayColumns].
 */
@Composable
internal fun DayStrip(
    day: Int?,
    period: ReadingReport,
    report: ReadingReport?,
    today: Int,
    onOpen: (Int) -> Unit,
    onBook: (String) -> Unit,
    modifier: Modifier = Modifier,
    since: Int = 0,
) {
    // What it showed last, for the moment of folding.
    var last by remember { mutableStateOf(day) }
    var shown by remember { mutableStateOf(report) }
    if (day != null) {
        last = day
        // While a finger runs on, the report of the day before may still be here: it says nothing about this one.
        shown = report?.takeIf { it.from.toInt() == day }
    }
    Unfold(day != null, modifier) {
        val chosen = last ?: return@Unfold
        val bar = remember(period, chosen) { period.bars.firstOrNull { it.key.toInt() == chosen } } ?: return@Unfold
        val coming = chosen > today
        // An empty day has nothing inside.
        val inside = bar.seconds > 0
        val widest = remember(period, today) { period.bars.map { shortDay(it.key.toInt(), today) }.maxBy { it.length } }
        OpenPanel(
            title = PanelTitle(sentence(fullDay(chosen, today)), shortDay(chosen, today), widest),
            detail = when {
                inside -> amounts(bar.seconds, bar.words.toLong())
                coming -> t("app.stats.day.coming")
                chosen < since -> t("app.stats.day.uncounted")
                else -> t("app.stats.day.none")
            },
            action = t("app.stats.day.open.button"), open = if (inside) ({ onOpen(chosen) }) else null,
            books = remember(period, bar) { booksOf(period, bar) }, about = onBook
        ) { HourStrip(shown, if (chosen == today) LocalTime.now().hour else if (coming || chosen < since) -1 else HOURS, Modifier.keepsSwipe()) }
    }
}

/** The 24 hours of a day in a row: the circle of the day cut open at midnight. Hours after `now` are still to come. */
@Composable
private fun HourStrip(report: ReadingReport?, now: Int, modifier: Modifier) {
    val inks = LocalInks.current
    val books = LocalBookInks.current
    val wells = remember(inks) {
        val c = inks.night
        List(HOURS) {
            val light = daylight(it + 0.5f)
            when {
                // Midnight is as dark as the ground of the page, noon lighter than the panel.
                inks.dark -> mix(c.floor, mix(c.well, c.act, 0.4f), light)
                // On paper a shade between night and day is the colour of the panel, as if the hour were missing.
                light < 0.15f -> mix(c.well, c.quiet, 0.24f)
                light < 0.6f -> mix(c.shelf, c.glow, 0.42f)
                else -> c.shelf
            }
        }
    }
    val style = axisStyle().copy(color = inks.quiet)
    val measurer = rememberTextMeasurer(8)
    val figures = remember(measurer, style) { List(5) { measurer.measure("${it * 6}", style, maxLines = 1) } }
    val grown = remember(report?.from) { Animatable(if (inks.eink || report == null) 1f else 0f) }
    LaunchedEffect(grown) { grown.animateTo(1f, changing()) }
    Canvas(modifier.fillMaxWidth().height(stripHigh()).graphicsLayer().clearAndSetSemantics { }) {
        val hair = 1.dp.toPx()
        val slot = size.width / HOURS
        val high = STRIP.toPx()
        for (h in 0 until HOURS) {
            val left = slot * h + hair * 0.75f
            val right = left + slot - hair * 1.5f
            if (inks.eink) drawLine(inks.text, Offset(left, high), Offset(right, high), hair)
            else drawRoundRect(wells[h], Offset(left, 0f), Size(right - left, high), CornerRadius(2 * hair), alpha = if (h > now) 0.45f else 1f)
            val bar = report?.bars?.getOrNull(h) ?: continue
            var y = high
            for (index in bar.books.indices) {
                val seconds = bar.books[index]
                if (seconds <= 0) continue
                val length = (high * seconds / 3600).toFloat().coerceIn(3 * hair, maxOf(y, 3 * hair)) * grown.value
                drawBlock(left, y - length, right, y, books.of(report.books[index].id).ink, 1.5f * hair)
                y -= length + hair
            }
        }
        for (index in figures.indices) {
            val x = (slot * index * 6 - figures[index].size.width / 2f).within(size.width - figures[index].size.width)
            drawText(figures[index], topLeft = Offset(x, high + 5 * hair))
        }
    }
}

private val STRIP = 44.dp

@Composable
private fun stripHigh(): Dp = STRIP + 5.dp + with(LocalDensity.current) { axisStyle().lineHeight.toDp() }

/** The last week of September with a Sunday at its end: no day has a longer name than one of these, whatever the language. */
private val LONG_NAMES = 20290930 downTo 20290924

/** As high as the panel of a day, and nothing to be seen: whoever shares out the room of a screen asks it before any day is open. */
@Composable
internal fun DayPanelRoom() = Box(Modifier.clearAndSetSemantics { }) {
    val longest = remember { sentence(LONG_NAMES.map { fullDay(it, it) }.maxBy { it.length }) }
    OpenPanel(PanelTitle(longest), amounts(0.0, 0), t("app.stats.day.open.button"), {}, emptyList(), {}) { Spacer(Modifier.fillMaxWidth().height(stripHigh())) }
}
