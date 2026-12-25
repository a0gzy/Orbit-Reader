package dev.orbit.reader.stats

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.snap
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.list
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.cos
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

/** The numbers of a year by their place in it: what the ring draws and says. */
@Immutable
internal class YearDays(
    report: ReadingReport, since: Int, val today: Int, litDays: List<DayTotal>?,
    /** The book read longest on every day, null when nobody asked for it. */
    val books: List<String?>?,
    /** The day the ring points to as long as none is chosen; without one it is the last. */
    mark: Int? = null,
) {
    val grid = YearGrid(report.from.toInt() / 10000)
    private val totals = report.byDay
    /** The days that can be chosen, from the first one counted to today; empty when this year has none. */
    val range: IntRange = maxOf(0, grid.index(since))..minOf(grid.days - 1, grid.index(today), totals.lastIndex)
    val now: Int = grid.index(today)
    val rest: Int = if (range.isEmpty()) 0 else (mark?.let(grid::index) ?: range.last).coerceIn(range)
    /** The last day with reading, where a look into the year begins; -1 when there is none. */
    val latest: Int = (range.last downTo range.first).firstOrNull { totals[it].seconds >= 60 } ?: NO_DAY
    val scale: List<Int> = ringScale(totals.map { it.seconds })
    /** Reading of the lit book by place in the year, null when no book is lit. */
    val lit: Map<Int, DayTotal>? = litDays?.associateBy { grid.index(it.date.toInt()) }
    /** What fills a column of the week in the lens: a long day, not the longest one of the year. */
    val tall: Double = totals.map { it.seconds }.filter { it >= 60 }.sorted()
        .let { if (it.isEmpty()) 1.0 else it[((it.size - 1) * 0.9).toInt()] }

    fun seconds(index: Int): Double = totals.getOrNull(index)?.seconds ?: 0.0
    fun words(index: Int): Long = totals.getOrNull(index)?.words?.toLong() ?: 0
    /** What is meant now: all reading of a day, or that of the lit book. */
    fun meant(index: Int): Double = if (lit == null) seconds(index) else lit[index]?.seconds ?: 0.0
    fun level(index: Int): Int = heatLevel(seconds(index), scale)
    /** Whether any day of a month can be chosen; the others are only names round the ring. */
    fun has(month: Int): Boolean =
        !range.isEmpty() && grid.monthStart(month) <= range.last && grid.monthStart(month + 1) > range.first
}

/**
 * How the days are coloured. The shade always says how long; the hue is that of the book read longest on the day, when
 * that is known, or that of the room. A lit book keeps its colour and all others turn grey.
 */
@Immutable
internal class RingPaint(year: YearDays, inks: Inks, colours: BookInks, ink: BookInk?) {
    private val owners: List<String> =
        if (inks.eink || ink != null) emptyList() else year.books.orEmpty().filterNotNull().distinct()
    /** Five shades for days without a book of their own, then four for every book. */
    val shades: List<Color> = when {
        inks.eink -> List(5) { inks.text }
        ink != null -> grey(inks) + steps(inks, ink)
        else -> inks.heat + owners.flatMap { steps(inks, colours.of(it)) }
    }
    /** The four shades with reading, for the legend; in no colour when every book has its own. */
    val scale: List<Color> = when {
        inks.eink -> List(4) { inks.text }
        ink != null -> steps(inks, ink)
        owners.isEmpty() -> inks.heat.drop(1)
        else -> listOf(0.25f, 0.42f, 0.62f, 0.95f).map { mix(inks.surface, inks.text, it) }
    }
    /** The dot, the arc of the month and the frame of today. */
    val mark: Color = if (inks.eink || ink == null) inks.main.color else ink.glow
    /** For every day the place of its colour in [shades]; the days ahead have none. */
    val shade: IntArray = IntArray(year.grid.days) { day ->
        val level = year.level(day)
        val lit = year.lit?.let { heatLevel(it[day]?.seconds ?: 0.0, year.scale) }
        when {
            // Without colours the lit book is all there is to see.
            inks.eink -> lit ?: level
            lit != null -> if (lit > 0) 4 + lit else level
            else -> owners.indexOf(year.books?.getOrNull(day)).let { if (it < 0 || level == 0) level else 4 + it * 4 + level }
        }
    }

    /** The others are seen through like empty places: on a page that is lit by a book a plain grey would look like dirt. */
    private fun grey(inks: Inks) = listOf(0.05f, 0.1f, 0.14f, 0.18f, 0.22f).map { inks.text.copy(alpha = it) }
    private fun steps(inks: Inks, ink: BookInk) =
        listOf(0.38f, 0.6f, 0.84f).map { mix(inks.surface, ink.bar, it) } + ink.glow
}

/** The lens on the ring: where it stands, in weeks, and how far it is open. Read only while drawing, never composing. */
@Stable
private class YearLens {
    var focus by mutableFloatStateOf(0f)
    var open by mutableFloatStateOf(0f)

    /** Opens where it is, for a finger that has just taken the ring. */
    suspend fun unfold(still: Boolean) {
        if (still) open = 1f else animate(open, 1f, animationSpec = following()) { value, _ -> open = value }
    }

    /** Glides to the chosen week when that is near, and opens anew when it is far away. */
    suspend fun settle(year: YearDays, chosen: Int, still: Boolean) {
        if (chosen == NO_DAY) {
            if (still) open = 0f else animate(open, 0f, animationSpec = changing()) { value, _ -> open = value }
            return
        }
        val week = year.grid.week(chosen) + 0.5f
        if (still || abs(week - focus) > 3) {
            focus = week
            open = if (still) 1f else 0f
        }
        if (still) return
        val from = focus
        val before = open
        animate(0f, 1f, animationSpec = changing()) { part, _ ->
            focus = from + (week - from) * part
            open = before + (1 - before) * part
        }
    }
}

/** No day: neither chosen nor under a finger. */
internal const val NO_DAY = -1
/** Weeks to each side that make room for the one in the lens, and how much wider it becomes. */
private const val REACH = 4.5f
private const val POWER = 1.7f
/** From the outer days to the thin circle on which the dot runs. */
private val ORBIT = 5.5.dp

/**
 * The year as a ring: a sector for every week, the seven days as thin rings with Monday inside. The shade says how long
 * a day was, the hue which book it belongs to. The centre holds the total and the hours of the day, or the chosen day.
 *
 * How the finger is shared with the page: a drag that begins sideways belongs to the ring, one that begins up or down
 * scrolls the page, wherever on the ring it lands. A finger that rests for a moment first, or that takes the dot on the
 * orbit, has the ring in every direction, so one can also follow the ring down its sides. Round the ring go the weeks,
 * across it the weekdays; in the centre a sideways drag goes day by day.
 */
@Composable
internal fun YearRing(
    report: ReadingReport,
    /** The first day that was counted: the ones before it are absent, not empty. */
    since: Int,
    today: Int,
    lit: String?,
    /** The days of the lit book, null when no book is lit. */
    litDays: List<DayTotal>?,
    byWords: Boolean,
    day: Int?,
    /** The chosen day once the finger is lifted; while it moves only the ring itself follows. */
    onDay: (Int?) -> Unit,
    onOpenDay: (Int) -> Unit,
    /** A month as yyyymm. */
    onOpenMonth: (Int) -> Unit,
    modifier: Modifier = Modifier,
    /** For every day of `report.byDay` the book read longest: with it the year is a year of books. */
    dayBooks: List<String?>? = null,
    /** Beside a month or a week its last day: there the ring points as long as nobody chooses another. */
    mark: Int? = null,
    /** Nothing has to be scrolled where it stands: then the ring follows a finger in every direction from the start. */
    alone: Boolean = false,
    /** What stands under the ring; it is told whether the corners hold their notes, so that nothing is said twice. */
    caption: @Composable (noted: Boolean) -> Unit = {},
) {
    val inks = LocalInks.current
    val density = LocalDensity.current
    val year = remember(report, since, today, litDays, dayBooks, mark) { YearDays(report, since, today, litDays, dayBooks, mark) }
    val colours = LocalBookInks.current
    val ink = if (year.lit == null || lit == null) null else colours.of(lit)
    val paint = remember(year, inks, colours, ink) { RingPaint(year, inks, colours, ink) }
    // Under the finger right now. Kept here: the page would be composed anew for every day the finger passes. Bound to the
    // year and not to its numbers, for the news of another device may come while the finger is on its way.
    val live = remember(year.grid.year) { mutableIntStateOf(NO_DAY) }
    val chosen = day?.let(year.grid::index)?.takeIf { it in year.range } ?: NO_DAY
    val lens = remember(year.grid.year) { YearLens() }
    LaunchedEffect(lens, chosen) { lens.settle(year, chosen, inks.eink) }
    val turn = rememberRingTurn(year.grid.year)
    val settle = { index: Int -> onDay(if (index == NO_DAY) null else year.grid.date(index)) }
    val openDay = { index: Int -> onOpenDay(year.grid.date(index)) }
    val openMonth = { month: Int -> onOpenMonth(year.grid.year * 100 + month) }

    BoxWithConstraints(modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
        val side = minOf(maxWidth, if (maxWidth < 440.dp) 372.dp else 560.dp)
        // Large letters do not fit into the ring, nor any into that of a phone on its side: there stays the date with the time, the words go below.
        val large = density.fontScale > 1.25f || side < 290.dp
        val shape = remember(year.grid.weeks, side, density) {
            with(density) {
                val outer = side.toPx() / 2 - (if (side < 440.dp) 30.dp else 38.dp).toPx()
                YearRingShape(year.grid.weeks, outer * 0.655f, outer)
            }
        }
        // With room in the corners the ring is a whole sheet, like a map with its notes; without it, only the ring.
        val corners = side >= 520.dp && !large && report.activeDays >= 7u
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                Box(
                    Modifier.size(side)
                        .ringSpeech(report, year, chosen, settle, openMonth)
                        .ringTouch(year, shape, chosen, live, lens, alone, settle, openMonth)
                ) {
                    // The colours go over into each other when a book is lit, and one year into the next.
                    val change: FiniteAnimationSpec<Float> = if (inks.eink) snap() else changing()
                    Crossfade(year to paint, Modifier.fillMaxSize().underLens(shape, lens), animationSpec = change, label = "ring") { (year, paint) ->
                        RingCells(year, shape, paint, live, turn, Modifier.fillMaxSize())
                    }
                    RingFrame(year, shape, paint, chosen, live, lens, turn, Modifier.fillMaxSize())
                    RingCentre(
                        report, year, chosen, live, radius = with(density) { shape.inner.toDp() } - 5.dp,
                        lit = lit.takeIf { ink != null }, byWords, large, settle, openDay, Modifier.align(Alignment.Center)
                    )
                }
                // Over the square of the ring, or it would take the touches of the notes.
                if (corners) RingCorners(year, paint, Modifier.matchParentSize(), settle)
            }
            if (large) RingReading(report, year, chosen, live, byWords, settle, openDay)
            if (!corners && report.activeDays >= 4u) RingLegend(year.scale, paint, Modifier.padding(vertical = 4.dp))
            caption(corners)
        }
    }
}

/** What the ring says to those who do not see it, and how they move along it: day by day, as along a slider. */
private fun Modifier.ringSpeech(
    report: ReadingReport, year: YearDays, chosen: Int, settle: (Int) -> Unit, openMonth: (Int) -> Unit,
): Modifier = semantics {
    contentDescription = listOfNotNull(
        t("app.charts.year.spoken", "year" to year.grid.year),
        many("app.charts.year.spoken.days", report.activeDays.toInt(), "time" to duration(report.seconds)),
        report.bestDay?.let { t("app.charts.year.best", "day" to dayMonth(it.date.toInt(), year.today), "amount" to duration(it.seconds)) },
    ).joinToString(". ")
    if (year.range.isEmpty()) return@semantics
    val at = if (chosen == NO_DAY) year.rest else chosen
    val seconds = year.seconds(at)
    val read = if (seconds > 0) duration(seconds) else t("app.charts.days.none.spoken")
    stateDescription = saidTogether(listOf(fullDay(year.grid.date(at), year.today), read))
    val from = year.range.first.toFloat()
    val to = maxOf(year.range.last.toFloat(), from + 1)
    progressBarRangeInfo = ProgressBarRangeInfo(at.toFloat(), from..to, (year.range.count() - 2).coerceAtLeast(0))
    setProgress { value -> settle(Math.round(value).coerceIn(year.range)); true }
    customActions = listOf(
        CustomAccessibilityAction(t("app.charts.year.week.before.spoken")) { settle((at - 7).coerceIn(year.range)); true },
        CustomAccessibilityAction(t("app.charts.year.week.after.spoken")) { settle((at + 7).coerceIn(year.range)); true },
        CustomAccessibilityAction(t("app.charts.year.month.open.spoken")) { openMonth(year.grid.monthOf(at)); true },
    )
}

// ---- The finger.

/** How a finger holds the ring: whether in its centre, where and with which day it began, and the cell it means. */
private class RingGrab {
    var inside = false
    var x = 0f
    var from = NO_DAY
    var cell = 0
    var opening: Job? = null
}

@Composable
private fun Modifier.ringTouch(
    year: YearDays, shape: YearRingShape, chosen: Int, live: MutableIntState, lens: YearLens, alone: Boolean,
    settle: (Int) -> Unit, openMonth: (Int) -> Unit,
): Modifier {
    if (year.range.isEmpty()) return this
    val scope = rememberCoroutineScope()
    val still = LocalInks.current.eink
    val ticks = rememberTicks()
    val grab = remember { RingGrab() }
    val grid = year.grid
    fun PointerInputScope.spot(touch: Offset) = touch - Offset(size.width / 2f, size.height / 2f)
    fun PointerInputScope.inside(touch: Offset) = spot(touch).getDistance() < shape.inner - 6.dp.toPx()
    fun PointerInputScope.onRing(touch: Offset) = !inside(touch) && spot(touch).getDistance() <= shape.outer + 6.dp.toPx()

    fun show(index: Int) {
        val next = index.coerceIn(year.range)
        if (next == live.intValue) return
        val turned = live.intValue != NO_DAY && grid.monthOf(next) != grid.monthOf(live.intValue)
        live.intValue = next
        if (turned) ticks.firm() else ticks.light()
    }

    fun PointerInputScope.tap(point: Offset) {
        val radius = point.getDistance()
        val along = shape.weekAt(point.x, point.y)
        if (along < -0.3f || along > shape.weeks + 0.3f) return settle(NO_DAY)
        if (radius > shape.outer + 6.dp.toPx()) {
            val name = grid.monthOf((along * 7).toInt() - grid.offset)
            // As far out as the names stand, and not in the corners.
            if (year.has(name) && radius < shape.outer + 48.dp.toPx()) openMonth(name) else settle(NO_DAY)
            return
        }
        val cell = ringCell(along, shape.rowAt(point.x, point.y), shape.weeks)
        val index = grid.indexAt(cell / 7, cell % 7)
        // Far from any day the ring is only a line, and a tap there chooses nothing.
        if (index !in year.range.first - 7..year.range.last + 7) return settle(NO_DAY)
        val hit = index.coerceIn(year.range)
        ticks.firm()
        settle(if (hit == chosen) NO_DAY else hit)
    }

    return scrub(
        Finger(
            tap = { if (!inside(it)) tap(spot(it)) },
            begin = { touch ->
                val point = spot(touch)
                grab.inside = inside(touch)
                grab.x = touch.x
                grab.from = if (chosen == NO_DAY) year.rest else chosen
                grab.cell = ringCell(shape.weekAt(point.x, point.y), shape.rowAt(point.x, point.y), shape.weeks)
                grab.opening = scope.launch { lens.unfold(still) }
            },
            move = { touch, _ ->
                if (grab.inside) {
                    show(grab.from + ((touch.x - grab.x) / 16.dp.toPx()).toInt())
                    lens.focus = grid.week(live.intValue) + 0.5f
                } else {
                    val point = spot(touch)
                    val along = shape.weekAt(point.x, point.y)
                    grab.cell = followRing(grab.cell, along, shape.rowAt(point.x, point.y), shape.weeks)
                    show(grid.indexAt(grab.cell / 7, grab.cell % 7))
                    // The lens runs with the finger, but never away from the week it shows.
                    val week = grid.week(live.intValue)
                    lens.focus = if (still) week + 0.5f else along.coerceIn(week.toFloat(), week + 1f)
                }
            },
            end = { lifted, _ ->
                grab.opening?.cancel()
                val last = live.intValue
                live.intValue = NO_DAY
                if (lifted && last != NO_DAY) settle(last)
            },
            holds = { touch ->
                val point = spot(touch)
                val at = shape.angle(grid.week(if (chosen == NO_DAY) year.rest else chosen) + 0.5f)
                val orbit = shape.outer + ORBIT.toPx()
                point.getDistance() > shape.outer && (point - Offset(ringX(orbit, at), ringY(orbit, at))).getDistance() < 24.dp.toPx()
            },
            // In the centre a resting finger only rests: there are buttons and words, and the page scrolls from there.
            rests = { onRing(it) },
            shares = { inside(it) },
            follows = { at, way -> alone && onRing(at) || sideways(way.x, way.y) },
        )
    )
}

// ---- The days.

/** The weeks from the first to the last that the lens moves. */
private fun YearLens.weeks(shape: YearRingShape): IntRange =
    (focus - REACH).toInt().coerceAtLeast(0)..(focus + REACH).toInt().coerceAtMost(shape.weeks - 1)

/** Leaves out what is drawn anew under the lens. The picture of the ring itself is not touched for that. */
@Composable
private fun Modifier.underLens(shape: YearRingShape, lens: YearLens): Modifier {
    val hole = remember { Path() }
    return drawWithContent {
        if (lens.open <= 0f) return@drawWithContent drawContent()
        val weeks = lens.weeks(shape)
        val rim = 1.dp.toPx()
        hole.rewind()
        hole.addRingPiece(center, shape.inner - rim, shape.outer + rim, shape.angle(weeks.first.toFloat()), shape.angle(weeks.last + 1f), 0f, 0f)
        clipPath(hole, ClipOp.Difference) { this@drawWithContent.drawContent() }
    }
}

/** The days themselves. They change only with the year and the lit book, so they are painted once and kept as a picture. */
@Composable
private fun RingCells(
    year: YearDays, shape: YearRingShape, paint: RingPaint, live: MutableIntState, turn: Animatable<Float, *>, modifier: Modifier,
) {
    val inks = LocalInks.current
    Spacer(
        modifier
            .graphicsLayer {
                compositingStrategy = CompositingStrategy.Offscreen
                rotationZ = -40f * (1 - turn.value)
                // Under a finger the rest of the year steps back, the weeks in the lens stay as they are.
                alpha = turn.value * (if (live.intValue != NO_DAY && !inks.eink) 0.55f else 1f)
            }
            .drawWithCache {
                val center = Offset(size.width / 2, size.height / 2)
                val levels = List(paint.shades.size) { Path() }
                val ahead = Path()
                for (index in 0 until year.grid.days) {
                    addDay(year, shape, paint, center, index, levels, ahead, inks.eink, focus = 0f, power = 0f)
                }
                val line = Stroke(0.75.dp.toPx())
                onDrawBehind {
                    levels.forEachIndexed { level, path -> if (!path.isEmpty) drawPath(path, paint.shades[level]) }
                    drawPath(ahead, inks.grid, style = line)
                }
            }
    )
}

/** From 0 to 1 when a year comes: the dials turn into place. At once on e-ink. */
@Composable
internal fun rememberRingTurn(key: Any): Animatable<Float, *> {
    val still = LocalInks.current.eink
    val turn = remember(key) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(turn) { turn.animateTo(1f, arriving()) }
    return turn
}

/**
 * Adds a day to the path of its shade, a day still ahead to `ahead`; the lens stands at `focus`, open as far as `power`
 * says. On e-ink shades are lost: there the piece itself is the larger the longer the day was, one without reading is a
 * dot, and the days ahead are left out.
 */
private fun Density.addDay(
    year: YearDays, shape: YearRingShape, paint: RingPaint, center: Offset, index: Int, levels: List<Path>, ahead: Path,
    eink: Boolean, focus: Float, power: Float,
) {
    val later = index > year.range.last
    if (year.range.isEmpty() || index < year.range.first || later && eink) return
    val week = year.grid.week(index).toFloat()
    val inner = shape.inner + year.grid.row(index) * shape.row
    val from = shape.angle(ringLens(week, focus, power, REACH, shape.weeks))
    val to = shape.angle(ringLens(week + 1, focus, power, REACH, shape.weeks))
    if (!eink) {
        val pad = (if (later) 1.1.dp else 0.7.dp).toPx()
        val path = if (later) ahead else levels[paint.shade[index]]
        path.addRingPiece(center, inner + pad, inner + shape.row - pad, from, to, pad, 1.5.dp.toPx())
        return
    }
    val part = einkShare(paint.shade[index])
    val dot = 1.5.dp.toPx()
    val middle = inner + shape.row / 2
    val high = ((shape.row - 1.4.dp.toPx()) * part).coerceAtLeast(dot) / 2
    val wide = if (part > 0) (to - from) * part / 2 else Math.toDegrees(dot / 2.0 / middle).toFloat()
    val angle = (from + to) / 2
    levels[0].addRingPiece(center, middle - high, middle + high, angle - wide, angle + wide, 0f, 0f)
}

/** How much of its place a day fills on e-ink; nothing read is less than any of these. */
internal fun einkShare(level: Int): Float = if (level == 0) 0f else 0.3f + 0.175f * level

/**
 * A piece of a ring between two radii and two angles. Its sides run parallel to the neighbours: `pad` is the same
 * distance at the inner and at the outer edge, which a gap given in degrees would not be.
 */
internal fun Path.addRingPiece(center: Offset, inner: Float, outer: Float, from: Float, to: Float, pad: Float, round: Float) {
    fun turn(length: Float, radius: Float) = Math.toDegrees((length / radius).toDouble()).toFloat()
    fun x(radius: Float, angle: Float) = center.x + ringX(radius, angle)
    fun y(radius: Float, angle: Float) = center.y + ringY(radius, angle)
    fun left(radius: Float) = from + turn(pad, radius)
    fun right(radius: Float) = to - turn(pad, radius)
    // The corner between a curve and a side: through its point to where the straight line begins.
    fun bend(radius: Float, angle: Float, toRadius: Float, toAngle: Float) =
        quadraticTo(x(radius, angle), y(radius, angle), x(toRadius, toAngle), y(toRadius, toAngle))
    // One bend is exact enough for the few degrees of a week or an hour.
    fun curve(radius: Float, a: Float, b: Float) {
        val reach = radius / cos(Math.toRadians((b - a) / 2.0)).toFloat()
        quadraticTo(x(reach, (a + b) / 2), y(reach, (a + b) / 2), x(radius, b), y(radius, b))
    }
    val soft = round.coerceAtMost((outer - inner) / 2)
    val out = turn(soft, outer)
    val into = turn(soft, inner)
    val high = outer - soft
    val low = inner + soft
    moveTo(x(outer, left(outer) + out), y(outer, left(outer) + out))
    curve(outer, left(outer) + out, right(outer) - out)
    bend(outer, right(outer), high, right(high))
    lineTo(x(low, right(low)), y(low, right(low)))
    bend(inner, right(inner), inner, right(inner) - into)
    curve(inner, right(inner) - into, left(inner) + into)
    bend(inner, left(inner), low, left(low))
    lineTo(x(high, left(high)), y(high, left(high)))
    bend(outer, left(outer), outer, left(outer) + out)
    close()
}

// ---- Around the days.

/** The arc of a month on the orbit, in days of the year; it slides from one month to the next. */
@Stable
private class YearMonthArc(from: Float, to: Float) {
    var from by mutableFloatStateOf(from)
    var to by mutableFloatStateOf(to)
}

/** The names of the months and of the weekdays, the orbit with its dot, and the weeks in the lens. */
@Composable
private fun RingFrame(
    year: YearDays, shape: YearRingShape, paint: RingPaint, chosen: Int, live: MutableIntState, lens: YearLens,
    turn: Animatable<Float, *>, modifier: Modifier,
) {
    val inks = LocalInks.current
    val grid = year.grid
    val wide = shape.outer > with(LocalDensity.current) { 200.dp.toPx() }
    val measurer = rememberTextMeasurer(24)
    val base = MaterialTheme.typography.labelSmall
    // The ring cannot grow with the letters, so its names grow only a little.
    val cap = (1.35f / LocalDensity.current.fontScale).coerceAtMost(1f)
    val style = remember(base, wide, cap) {
        base.copy(
            fontSize = (if (wide) 15.sp else 12.sp) * cap, lineHeight = TextUnit.Unspecified, letterSpacing = 0.sp,
            fontWeight = FontWeight.SemiBold
        )
    }
    val months = remember(measurer, style) { (1..12).map { measurer.measure(monthShort(it), style, maxLines = 1) } }
    val names = remember(measurer, style, base) {
        val small = style.copy(fontSize = base.fontSize * cap)
        list("ui.weekdays.short").map { measurer.measure(it, small, maxLines = 1) }
    }
    val piece = remember { Path() }
    val levels = remember(paint) { List(paint.shades.size) { Path() } }

    val now by rememberUpdatedState(chosen)
    fun picked() = if (live.intValue != NO_DAY) live.intValue else now
    fun orLast(index: Int) = if (index == NO_DAY) year.rest else index
    fun shown() = orLast(picked())
    // Not from the finger: to read its place here would compose all this anew when it moves.
    val arc = remember(year) {
        val month = grid.monthOf(orLast(chosen))
        YearMonthArc(grid.monthStart(month).toFloat(), grid.monthStart(month + 1).toFloat())
    }
    LaunchedEffect(arc) {
        snapshotFlow { grid.monthOf(shown()) }.distinctUntilChanged().collectLatest { month ->
            val from = arc.from
            val to = arc.to
            val nextFrom = grid.monthStart(month).toFloat()
            val nextTo = grid.monthStart(month + 1).toFloat()
            // Across the whole year it would sweep over everything; then it is simply there.
            if (inks.eink || abs(nextFrom - from) > 70) {
                arc.from = nextFrom
                arc.to = nextTo
            } else animate(0f, 1f, animationSpec = changing()) { part, _ ->
                arc.from = from + (nextFrom - from) * part
                arc.to = to + (nextTo - to) * part
            }
        }
    }
    Spacer(modifier.drawWithCache {
        // All that does not move is reckoned once; the finger is asked only while drawing.
        val center = Offset(size.width / 2, size.height / 2)
        val orbit = shape.outer + ORBIT.toPx()
        val hair = Stroke(1.dp.toPx())
        val thick = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round)
        val round = Offset(center.x - orbit, center.y - orbit)
        val whole = Size(orbit * 2, orbit * 2)
        val pad = Size(6.dp.toPx(), 2.dp.toPx())
        val gap = (if (wide) 10.dp else 7.dp).toPx()
        val places = months.mapIndexed { index, text ->
            val angle = shape.angle((grid.offset + (grid.monthStart(index + 1) + grid.monthStart(index + 2)) / 2f) / 7)
            // Measured from the edge of the word, so the dot passes every name at the same distance.
            val edge = abs(ringX(text.size.width / 2f, angle)) + abs(ringY(text.size.height * 0.36f, angle))
            val far = orbit + gap + edge
            center + Offset(ringX(far, angle) - text.size.width / 2f, ringY(far, angle) - text.size.height / 2f)
        }
        val faint = if (inks.eink) inks.quiet else inks.quiet.copy(alpha = 0.5f)
        val every = if (names[0].size.height < shape.row * 2) 2 else 6
        onDrawBehind {
            drawCircle(inks.grid, orbit, center, style = hair)
            val picked = picked()
            val month = if (year.range.isEmpty()) 0 else grid.monthOf(shown())
            if (month > 0) {
                val a = shape.angle((grid.offset + arc.from) / 7)
                val b = shape.angle((grid.offset + arc.to) / 7)
                drawArc(paint.mark, a - 90, b - a, false, round, whole, style = thick)
                if (lens.open > 0f) drawLens(year, shape, paint, picked, lens, inks, levels, piece)
                // Its day is on the way until the ring has turned into place.
                if (turn.value > 0.98f) drawToday(year, shape, paint, picked, lens, inks, piece)
                val at = shape.angle(if (live.intValue != NO_DAY) lens.focus else grid.week(shown()) + 0.5f)
                drawLamp(center + Offset(ringX(orbit, at), ringY(orbit, at)), 4.5.dp.toPx(), paint.mark, inks)
            }
            months.forEachIndexed { index, text ->
                val lit = index + 1 == month
                // The month that is lit can be opened, so it looks like something to press.
                if (lit && !inks.eink) {
                    val high = text.size.height + pad.height * 2
                    drawRoundRect(
                        inks.band, places[index] - Offset(pad.width, pad.height),
                        Size(text.size.width + pad.width * 2, high), CornerRadius(high / 2)
                    )
                }
                drawText(text, if (lit) inks.text else if (year.has(index + 1)) inks.quiet else faint, places[index])
            }
            val row = if (picked == NO_DAY) NO_DAY else grid.row(picked)
            for (index in 0..6) {
                // Every second one has room; the chosen weekday pushes its neighbours out.
                val near = row != NO_DAY && index != row && abs(index - row) < every
                if (near || index % every != 0 && index != row) continue
                val text = names[index]
                val y = center.y - shape.inner - (index + 0.5f) * shape.row
                val at = Offset(center.x - text.size.width / 2f, y - text.size.height / 2f)
                drawText(text, if (index == row) inks.text else inks.quiet, at)
            }
        }
    })
}

/** The weeks round the chosen one, drawn anew over the picture of the ring: it is wide, the others make room for it. */
private fun DrawScope.drawLens(
    year: YearDays, shape: YearRingShape, paint: RingPaint, picked: Int, lens: YearLens, inks: Inks,
    levels: List<Path>, piece: Path,
) {
    val grid = year.grid
    val power = POWER * lens.open
    val weeks = lens.weeks(shape)
    levels.forEach(Path::rewind)
    piece.rewind()
    for (index in grid.indexAt(weeks.first, 0).coerceAtLeast(0)..grid.indexAt(weeks.last, 6).coerceAtMost(grid.days - 1)) {
        addDay(year, shape, paint, center, index, levels, piece, inks.eink, lens.focus, power)
    }
    levels.forEachIndexed { level, path -> if (!path.isEmpty) drawPath(path, paint.shades[level]) }
    drawPath(piece, inks.grid, style = Stroke(0.75.dp.toPx()))
    if (picked == NO_DAY) return
    piece.rewind()
    addFrame(piece, year, shape, picked, lens, 0.8.dp.toPx(), 2.5.dp.toPx())
    drawPath(piece, inks.surface, style = Stroke(4.dp.toPx()))
    drawPath(piece, inks.text, style = Stroke(1.75.dp.toPx()))
}

/** Today has a thin frame, unless it is the chosen day and has a stronger one. */
private fun DrawScope.drawToday(
    year: YearDays, shape: YearRingShape, paint: RingPaint, picked: Int, lens: YearLens, inks: Inks, piece: Path,
) {
    if (year.now !in year.range || year.now == picked || inks.eink) return
    piece.rewind()
    addFrame(piece, year, shape, year.now, lens, 0f, 2.dp.toPx())
    drawPath(piece, paint.mark, style = Stroke(1.25.dp.toPx()))
}

/** The outline of a day as it lies under the lens, `out` wider than the day itself. */
private fun DrawScope.addFrame(
    path: Path, year: YearDays, shape: YearRingShape, index: Int, lens: YearLens, out: Float, round: Float,
) {
    val week = year.grid.week(index).toFloat()
    val inner = shape.inner + year.grid.row(index) * shape.row
    val power = POWER * lens.open
    val from = shape.angle(ringLens(week, lens.focus, power, REACH, shape.weeks))
    val to = shape.angle(ringLens(week + 1, lens.focus, power, REACH, shape.weeks))
    path.addRingPiece(center, inner - out, inner + shape.row + out, from, to, -out, round)
}
