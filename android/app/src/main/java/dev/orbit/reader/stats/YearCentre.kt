package dev.orbit.reader.stats

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.list
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t

// What stands in the middle of the ring of the year, in its corners and below it.

/**
 * The centre: the year in numbers, the lit book, or the day that is chosen or under the finger. Only this small part is
 * composed anew while the finger runs over the days.
 */
@Composable
internal fun RingCentre(
    report: ReadingReport, year: YearDays, chosen: Int, live: MutableIntState, radius: Dp, lit: String?, byWords: Boolean, large: Boolean,
    settle: (Int) -> Unit, open: (Int) -> Unit, modifier: Modifier,
) {
    val index = if (live.intValue != NO_DAY) live.intValue else chosen
    val books = remember(report) { report.books.associateBy { it.id } }
    Box(modifier.size(radius * 2), contentAlignment = Alignment.Center) {
        CappedLetters {
            if (index != NO_DAY) {
                if (large) RingShortDay(year, index, radius, byWords)
                else RingDay(year, index, radius, books[lit ?: year.books?.getOrNull(index)], lit != null, byWords, settle, open)
                return@CappedLetters
            }
            // A touch in the middle opens the lens as well: not everybody will try to hit the ring first.
            val silent = remember { MutableInteractionSource() }
            val touch = if (year.latest == NO_DAY) Modifier else Modifier.clickable(
                silent, null, onClickLabel = t("app.charts.year.day.choose.spoken"), role = Role.Button, onClick = { settle(year.latest) }
            )
            Box(Modifier.fillMaxSize().clip(CircleShape).then(touch), contentAlignment = Alignment.Center) {
                val book = books[lit]
                if (book != null) RingBook(book, year, radius, byWords) else RingTotal(report, year, radius, byWords)
            }
        }
    }
}

/** Inside the ring letters grow only a little with the setting of the system: the ring itself cannot. */
@Composable
private fun CappedLetters(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    if (density.fontScale <= 1.15f) content()
    else CompositionLocalProvider(LocalDensity provides Density(density.density, 1.15f), content = content)
}

/** The ring of a tablet: there is room for more in its centre. */
private fun wide(radius: Dp): Boolean = radius > 120.dp

/** How much larger than on a phone everything in the centre is. */
private fun grown(radius: Dp): Float = (radius / 93.dp).coerceIn(0.85f, 1.4f)

@Composable
private fun ringText(size: Float, radius: Dp, weight: FontWeight = FontWeight.Normal): TextStyle {
    val grown = size * grown(radius)
    return MaterialTheme.typography.bodyMedium.copy(
        fontSize = grown.sp, lineHeight = (grown * 1.35f).sp, letterSpacing = 0.sp, fontWeight = weight
    )
}

private fun overDays(count: Int): String = if (count == 1) t("app.charts.over.one") else many("app.charts.over.days", count)

/** The year in numbers, and round them the hours of the day when it was read; the last line says what the lit ones are. */
@Composable
private fun RingTotal(report: ReadingReport, year: YearDays, radius: Dp, byWords: Boolean) {
    val inks = LocalInks.current
    if (report.seconds < 60) {
        Text(if (report.seconds < 1) t("app.charts.year.none") else duration(report.seconds), style = headingStyle())
        return
    }
    RingHours(report.hours, year.grid.year, radius, Modifier.size(radius * 2))
    val words = report.words.toLong()
    val peak = remember(report) { peakHours(report.hours)?.let { (from, count) -> hourRange(from, count) } }
    val small = ringText(12f, radius)
    val size = if (wide(radius)) 88 else 62
    // The hours have the light of the pieces they name.
    val lit = SpanStyle(color = if (inks.eink) inks.text else inks.heat.last())
    val lines = listOf(
        listOf(AnnotatedString(if (byWords) duration(report.seconds) else briefWords(words))),
        if (peak == null) listOf(AnnotatedString(overDays(report.activeDays.toInt())))
        else listOf(litIn(t("app.charts.year.usual", "hours" to peak), peak, lit), AnnotatedString(peak, lit)),
    )
    val measurer = rememberTextMeasurer(4)
    val density = LocalDensity.current
    val choice = remember(lines, small, size, radius, density, measurer) {
        with(density) {
            linesInCircle(
                (radius * clock(radius)).toPx(), (size * TIGHT).sp.toPx(), small.lineHeight.toPx(),
                lines.map { all -> all.map { measurer.measure(it, small, maxLines = 1, softWrap = false).size.width.toFloat() } }, 5.dp.toPx()
            )
        }
    }
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        val figures = if (byWords) wordsParts(words) else durationParts(report.seconds)
        Figures(figures, size, radius * (if (wide(radius)) 0.98f else 1.14f), Modifier.onLine(size), color = inks.large)
        choice.forEachIndexed { line, at -> Text(lines[line][at], style = small, color = inks.quiet, maxLines = 1, softWrap = false) }
    }
}

/** A line in which one part has a style of its own, wherever the language puts it. */
private fun litIn(line: String, part: String, style: SpanStyle): AnnotatedString = buildAnnotatedString {
    append(line)
    line.indexOf(part).let { if (it >= 0) addStyle(style, it, it + part.length) }
}

/** The circle on which the hours stand, against the radius of the middle. */
private fun clock(radius: Dp): Float = if (wide(radius)) 0.6f else 0.68f

/** The hours of the day as a small dial, midnight at the top; the three hours with the most reading are lit. */
@Composable
private fun RingHours(hours: List<Double>, year: Int, radius: Dp, modifier: Modifier) {
    val inks = LocalInks.current
    val wide = wide(radius)
    val measurer = rememberTextMeasurer(8)
    val base = axisStyle()
    // On a phone more than midnight and noon would be too small to be read.
    val names = remember(measurer, base, wide) { (0..23 step if (wide) 3 else 12).map { it to measurer.measure("$it", base, maxLines = 1) } }
    val peak = remember(hours) {
        peakHours(hours)?.let { (from, count) -> (0 until count).map { (from + it) % 24 }.toSet() }.orEmpty()
    }
    // Against the ring round it: two dials that turn into place.
    val turn = rememberRingTurn(year)
    Spacer(modifier.graphicsLayer { rotationZ = 40f * (1 - turn.value); alpha = turn.value }.drawWithCache {
        val center = Offset(size.width / 2, size.height / 2)
        val foot = size.width / 2 * clock(radius)
        val room = size.width / 2 * (if (wide) 0.25f else 0.12f)
        val low = foot + 2.dp.toPx()
        val most = hours.max().coerceAtLeast(1.0)
        val rest = Path()
        val lit = Path()
        val tall = hours.map { if (it < 60) 0f else (it / most * room).toFloat().coerceAtLeast(1.5.dp.toPx()) }
        tall.forEachIndexed { hour, high ->
            if (high <= 0f) return@forEachIndexed
            val path = if (hour in peak) lit else rest
            path.addRingPiece(center, low, low + high, hour * 15f, hour * 15f + 15, 0.8.dp.toPx(), 1.dp.toPx())
        }
        val places = names.map { (hour, text) ->
            val far = (size.width - text.size.height) / 2f
            // In a small ring a long hour reaches up to where its name would stand: then the piece is seen and not the name.
            if (low + maxOf(tall[hour], tall[(hour + 23) % 24]) > far - text.size.height * 0.4f) null
            else center + Offset(ringX(far, hour * 15f) - text.size.width / 2f, ringY(far, hour * 15f) - text.size.height / 2f)
        }
        val line = Stroke(1.dp.toPx())
        onDrawBehind {
            drawCircle(inks.grid, foot, center, style = line)
            if (inks.eink) drawPath(rest, inks.text, style = line) else drawPath(rest, inks.heat[2])
            drawPath(lit, inks.heat.last())
            names.forEachIndexed { index, (_, text) -> places[index]?.let { drawText(text, inks.quiet, it) } }
        }
    })
}

/** What the lit book had of this year. */
@Composable
private fun RingBook(book: ReportBook, year: YearDays, radius: Dp, byWords: Boolean) {
    val inks = LocalInks.current
    val glow = if (inks.eink) inks.text else LocalBookInks.current.of(book.id).glow
    Column(Modifier.width(radius * 1.6f), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            book.name, style = bookStyle((18 * grown(radius)).toInt()), textAlign = TextAlign.Center,
            maxLines = 3, overflow = TextOverflow.Ellipsis
        )
        val figures = if (byWords) wordsParts(book.words.toLong()) else durationParts(book.seconds)
        Figures(figures, if (wide(radius)) 78 else 58, radius * 1.5f, color = glow)
        Text(overDays(year.lit?.values.orEmpty().count { it.seconds >= 60 }), style = ringText(12.5f, radius), color = inks.quiet)
    }
}

/**
 * The lens in words: the chosen day, the book it belongs to, and its week as columns, where a day is large enough for a
 * finger. `lit`: the book is not that of the day but the lit one, which may not have been opened on it at all.
 */
@Composable
private fun RingDay(
    year: YearDays, index: Int, radius: Dp, book: ReportBook?, lit: Boolean, byWords: Boolean, settle: (Int) -> Unit, open: (Int) -> Unit,
) {
    val inks = LocalInks.current
    val ink = book?.let { LocalBookInks.current.of(it.id) }
    val date = year.grid.date(index)
    val seconds = year.seconds(index)
    val read = seconds > 0
    val small = ringText(12f, radius)
    Column(Modifier.size(radius * 2), Arrangement.Center, Alignment.CenterHorizontally) {
        Column(
            Modifier.clip(RoundedCornerShape(24.dp))
                .clickable(enabled = read, onClickLabel = t("app.charts.year.day.open.button"), role = Role.Button) { open(index) }
                .padding(horizontal = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Text(weekdayName(date), style = small, color = inks.quiet)
            Text(dayMonth(date, year.today), style = ringText(15f, radius, FontWeight.Medium), color = inks.text, maxLines = 1)
            if (read) {
                DayFigures(year, index, (52 * grown(radius)).toInt(), radius * 1.45f, byWords)
                val own = year.meant(index)
                val glow = if (inks.eink || ink == null) inks.text else ink.glow
                if (ink == null || own < 60) Text(otherOf(year, index, byWords), style = small, color = inks.quiet)
                else if (lit) {
                    val amount = if (byWords) words(year.lit?.get(index)?.words?.toLong() ?: 0) else duration(own)
                    Text(t("app.charts.year.of.them", "amount" to amount), style = small, color = glow, maxLines = 1)
                }
                else Text(
                    book.name, Modifier.widthIn(max = radius * 1.6f), style = bookStyle((15 * grown(radius)).toInt(), glow),
                    maxLines = 1, overflow = TextOverflow.Ellipsis
                )
            } else {
                val room = Modifier.padding(vertical = 13.dp * grown(radius))
                Text(t("ui.not.read"), room, style = figureStyle((27 * grown(radius)).toInt(), inks.quiet))
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            RingArrow(-1, index > year.range.first) { settle(index - 1) }
            WeekStrip(year, index, grown(radius), ink.takeIf { lit }, settle)
            RingArrow(1, index < year.range.last) { settle(index + 1) }
        }
        // Without reading there is nothing inside; the place stays, or the arrows would jump.
        val accent = if (read) inks.link else Color.Transparent
        Row(
            Modifier.clip(RoundedCornerShape(18.dp)).clickable(enabled = read, role = Role.Button) { open(index) }
                .height(38.dp).padding(start = 14.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(t("app.charts.year.day.open.button"), style = ringText(13f, radius, FontWeight.Medium), color = accent)
            Chevron(accent, size = 16.dp * grown(radius))
        }
    }
}

@Composable
private fun RingArrow(direction: Int, enabled: Boolean, action: () -> Unit) {
    val inks = LocalInks.current
    Box(
        Modifier.size(42.dp, 48.dp).clip(CircleShape).clickable(enabled, role = Role.Button, onClick = action)
            .semantics { contentDescription = if (direction < 0) t("app.charts.year.day.before.spoken") else t("app.charts.year.day.after.spoken") },
        contentAlignment = Alignment.Center
    ) { Chevron(if (enabled) inks.text else inks.grid, size = 20.dp, sign = if (direction < 0) Signs.BEFORE else Signs.AFTER) }
}

/** A day in large figures, as large as the longest one allows: they do not change their size under a running finger. */
@Composable
private fun DayFigures(year: YearDays, index: Int, size: Int, room: Dp, byWords: Boolean) = Figures(
    if (byWords) wordsParts(year.words(index)) else durationParts(year.seconds(index)), size, room, widest = if (byWords) MOST_WORDS else LONGEST
)

/** What the large figures of a day leave out. */
private fun otherOf(year: YearDays, index: Int, byWords: Boolean): String = if (byWords) duration(year.seconds(index)) else words(year.words(index))

/** The week of the chosen day as columns with the letters of the weekdays; a tap chooses the nearest day. */
@Composable
private fun WeekStrip(year: YearDays, index: Int, grown: Float, ink: BookInk?, settle: (Int) -> Unit) {
    val inks = LocalInks.current
    val colours = LocalBookInks.current
    val measurer = rememberTextMeasurer(8)
    val base = MaterialTheme.typography.labelSmall
    val letters = remember(measurer, base) { list("app.charts.year.weekday.letters").map { measurer.measure(it, base, maxLines = 1) } }
    val pick by rememberUpdatedState(settle)
    val week = year.grid.week(index)
    fun colour(day: Int): Color = when {
        // Beside the colour of the lit book all others are grey.
        ink != null && !inks.eink -> if (day == index) mix(inks.surface, inks.text, 0.55f) else mix(inks.surface, inks.quiet, 0.3f)
        day == index -> inks.text
        else -> year.books?.getOrNull(day)?.let { colours.of(it).bar.copy(alpha = 0.85f) } ?: inks.heat[year.level(day).coerceAtMost(3)]
    }
    Canvas(
        Modifier.size(98.dp * grown, 46.dp * grown).pointerInput(year, week) {
            detectTapGestures { tap ->
                val row = (tap.x / size.width * 7).toInt().coerceIn(0, 6)
                pick(year.grid.indexAt(week, row).coerceIn(year.range))
            }
        }
    ) {
        val slot = size.width / 7
        val foot = size.height - letters[0].size.height
        val bottom = foot - 1.dp.toPx()
        val wide = slot * 0.62f
        val least = 2.dp.toPx()
        // The highest column stays clear of the name above it.
        val most = foot - least - 5.dp.toPx() * grown
        val round = CornerRadius(least)
        for (row in 0..6) {
            val day = year.grid.indexAt(week, row)
            val left = slot * (row + 0.5f) - wide / 2
            val letter = letters[row]
            drawText(
                letter, if (day == index) inks.text else inks.quiet,
                Offset(slot * (row + 0.5f) - letter.size.width / 2f, foot)
            )
            if (day !in year.range) continue
            val share = (year.seconds(day) / year.tall).toFloat().coerceIn(0f, 1f)
            val high = (share * most).coerceAtLeast(least)
            if (inks.eink && day != index) {
                val line = 1.dp.toPx()
                val inside = Size(wide - line, (high - line).coerceAtLeast(0f))
                drawRoundRect(inks.text, Offset(left + line / 2, bottom - high + line / 2), inside, round, Stroke(line))
                continue
            }
            drawRoundRect(colour(day), Offset(left, bottom - high), Size(wide, high), round)
            // The part of the lit book from the bottom up.
            val own = year.meant(day)
            if (ink != null && !inks.eink && own >= 60) {
                val part = (high * (own / year.seconds(day)).coerceAtMost(1.0)).toFloat().coerceAtLeast(least)
                drawRoundRect(if (day == index) ink.glow else ink.bar, Offset(left, bottom - part), Size(wide, part), round)
            }
        }
    }
}

/** The date and the time alone, for large letters; the rest stands under the ring. */
@Composable
private fun RingShortDay(year: YearDays, index: Int, radius: Dp, byWords: Boolean) {
    val date = dayMonth(year.grid.date(index), year.today)
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(date, style = ringText(18f, radius, FontWeight.Medium), color = LocalInks.current.text, maxLines = 1)
        DayFigures(year, index, 60, radius * 1.6f, byWords)
    }
}

/** The chosen day in letters of the size the reader needs, under the ring. */
@Composable
internal fun RingReading(
    report: ReadingReport, year: YearDays, chosen: Int, live: MutableIntState, byWords: Boolean, settle: (Int) -> Unit, open: (Int) -> Unit,
) {
    val index = if (live.intValue != NO_DAY) live.intValue else chosen
    if (index == NO_DAY) return
    val inks = LocalInks.current
    val book = year.books?.getOrNull(index)?.let { id -> report.books.firstOrNull { it.id == id } }
    val read = year.seconds(index) > 0
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Step(-1, t("app.charts.year.day.before.spoken"), action = if (index > year.range.first) ({ settle(index - 1) }) else null)
        Column(
            Modifier.weight(1f).clip(RoundedCornerShape(TOUCH_ROUND))
                .clickable(enabled = read, role = Role.Button) { open(index) }.padding(vertical = 4.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            val type = MaterialTheme.typography
            Text(weekdayName(year.grid.date(index)), style = type.bodyMedium, color = inks.quiet)
            if (book != null) Text(
                book.name, style = bookStyle(17, if (inks.eink) inks.text else LocalBookInks.current.of(book.id).glow),
                textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis
            )
            Text(if (read) otherOf(year, index, byWords) else t("ui.not.read"), style = type.bodyMedium, color = inks.text)
            Text(t("app.charts.year.day.open.button"), style = type.labelLarge, color = if (read) inks.link else Color.Transparent)
        }
        Step(1, t("app.charts.year.day.after.spoken"), action = if (index < year.range.last) ({ settle(index + 1) }) else null)
    }
}

/** What the shades mean: four pieces of one strip, and under the edge between two of them the time that divides them. */
@Composable
internal fun RingLegend(scale: List<Int>, paint: RingPaint, modifier: Modifier) {
    val inks = LocalInks.current
    val said = t("app.charts.year.shades.spoken", "times" to saidTogether(scale.map { duration(it * 60.0) }))
    val measurer = rememberTextMeasurer(4)
    val style = axisStyle()
    val names = remember(scale, measurer, style) { scale.map { measurer.measure(legendTime(it), style, maxLines = 1, softWrap = false) } }
    val density = LocalDensity.current
    // Wide enough for the times to stand side by side.
    val piece = with(density) { maxOf(34.dp.toPx(), names.maxOf { it.size.width } + 7.dp.toPx()).toDp() }
    val high = with(density) { names[0].size.height.toDp() } + 13.dp
    Canvas(modifier.size(piece * 4, high).clearAndSetSemantics { contentDescription = said }) {
        val wide = size.width / 4
        val tall = 9.dp.toPx()
        val gap = 2.dp.toPx()
        for (level in 0..3) {
            val part = if (inks.eink) einkShare(level + 1) else 1f
            val area = Size((wide - gap) * part, tall * part)
            val corner = Offset(wide * level + (wide - area.width) / 2, (tall - area.height) / 2)
            drawRoundRect(paint.scale[level], corner, area, CornerRadius(if (inks.eink) 0f else PIECE_ROUND.toPx()))
            if (level < 3) drawText(names[level], inks.quiet, Offset(wide * (level + 1) - names[level].size.width / 2f, tall + 3.dp.toPx()))
        }
    }
}

/**
 * Notes in the corners of the sheet, when there is room for them: what the ring shows, said in numbers, of all books or of
 * the lit one. The upper right corner is left to the switch of the page.
 */
@Composable
internal fun RingCorners(year: YearDays, paint: RingPaint, modifier: Modifier, settle: (Int) -> Unit) {
    val run = remember(year) { longestDayRun(year.range.map(year.grid::date), year.range.map(year::meant)) }
    val best = remember(year) { year.range.maxByOrNull(year::meant)?.takeIf { year.meant(it) >= 60 } }
    Box(modifier) {
        if (run != null && run.days >= 3) {
            Note(Alignment.TopStart, many("app.charts.year.row", run.days), t("app.charts.year.row.longest")) { settle(year.grid.index(run.to)) }
        }
        if (best != null) {
            val date = dayMonth(year.grid.date(best), year.today)
            Note(Alignment.BottomStart, duration(year.meant(best)), t("app.charts.year.best.note", "day" to date)) { settle(best) }
        }
        RingLegend(year.scale, paint, Modifier.align(Alignment.BottomEnd).padding(bottom = 6.dp))
    }
}

/** A number, and where on the ring it is found. */
@Composable
private fun BoxScope.Note(corner: Alignment, value: String, detail: String, show: () -> Unit) {
    val inks = LocalInks.current
    Column(
        Modifier.align(corner).widthIn(max = 170.dp).clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(onClickLabel = t("app.charts.year.show.spoken"), role = Role.Button, onClick = show).padding(vertical = 4.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(value, style = headingStyle(), maxLines = 1)
            Chevron(inks.quiet, Modifier.padding(start = 2.dp))
        }
        Text(detail, style = MaterialTheme.typography.bodySmall, color = inks.quiet)
    }
}

/** The widest time and the most words a day can have. */
private val LONGEST get() = listOf(Figure("10", t("ui.unit.h")), Figure("00", t("ui.unit.m")))
private val MOST_WORDS get() = wordsParts(100_000)

/** "45 мин", "1,5 ч": as short as a legend has room for. */
internal fun legendTime(minutes: Int): String =
    if (minutes < 60) t("ui.m", "m" to minutes) else t("ui.h", "h" to decimal(Math.round(minutes / 6.0) / 10.0))
