package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PointMode
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.t
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** A mark on the ring of the clock: its time and its direction from the middle. */
private class Tick(val time: Float, val full: Boolean, val x: Float, val y: Float)

/** Sizes of the dial in pixels, all counted from its width. */
private class Dial(size: Float, dp: Float) {
    val middle = size / 2
    val center = Offset(middle, middle)
    /** The ring of ticks and numerals; the light at the end of the hand runs on it. */
    val orbit = middle - 13 * dp
    /** Sixty minutes. */
    val rim = orbit - 12 * dp
    /** No minutes: the hours grow from here outwards. */
    val base = maxOf(rim * 0.575f, 74 * dp)
    /** The ring of the goal, the frame of the sky. */
    val goal = base - 8 * dp
    /** The room for words. */
    val heart = goal - 6 * dp
    val gap = 2.5f * dp
    val round = 2f * dp
    /** Every quarter of an hour, but not beside the numerals: they would touch the figures. */
    val ticks: List<Tick> = (0 until HOURS * 4).filter { it % 12 in 2..10 }.map {
        val turn = Math.toRadians(dialAngle(it / 4f).toDouble())
        Tick(it / 4f, it % 4 == 0, sin(turn).toFloat(), -cos(turn).toFloat())
    }

    fun at(radius: Float, time: Float): Offset = point(radius, dialAngle(time))

    fun point(radius: Float, degrees: Float): Offset {
        val turn = Math.toRadians(degrees.toDouble())
        return Offset(middle + radius * sin(turn).toFloat(), middle - radius * cos(turn).toFloat())
    }
}

/**
 * A piece of the dial between two radii with softened corners. Its edges run parallel to the
 * neighbour's, so the gap does not open like a fan. `open`: the end is not an edge of an hour.
 */
private fun Path.addSector(dial: Dial, inner: Float, outer: Float, from: Float, to: Float, open: Boolean = false) {
    val soft = dial.round.coerceAtMost((outer - inner) / 2)
    fun start(radius: Float) = from + edgeTurn(dial.gap, radius)
    fun end(radius: Float) = if (open) to else to - edgeTurn(dial.gap, radius)
    val bend = Math.toDegrees((soft / outer).toDouble()).toFloat()
    val sweep = end(outer) - start(outer) - 2 * bend
    if (sweep <= 0f) return
    val inBend = Math.toDegrees((soft / inner).toDouble()).toFloat()
    val a = dial.point(outer - soft, start(outer - soft))
    moveTo(a.x, a.y)
    bendTo(dial, outer, start(outer), outer, start(outer) + bend)
    arcTo(Rect(dial.center, outer), start(outer) + bend - 90f, sweep, false)
    bendTo(dial, outer, end(outer), outer - soft, end(outer - soft))
    val b = dial.point(inner + soft, end(inner + soft))
    lineTo(b.x, b.y)
    bendTo(dial, inner, end(inner), inner, end(inner) - inBend)
    arcTo(Rect(dial.center, inner), end(inner) - inBend - 90f, start(inner) - end(inner) + 2 * inBend, false)
    bendTo(dial, inner, start(inner), inner + soft, start(inner + soft))
    close()
}

private fun Path.bendTo(dial: Dial, cornerRadius: Float, cornerAngle: Float, radius: Float, angle: Float) {
    val corner = dial.point(cornerRadius, cornerAngle)
    val next = dial.point(radius, angle)
    quadraticTo(corner.x, corner.y, next.x, next.y)
}

/** What one book took of one hour, from one radius to another. */
private class Piece(val hour: Int, val book: Int, val inner: Float, val outer: Float, val path: Path)

/** The hours of the day as pieces of the dial, the book most read that day nearest to the middle. */
private fun pieces(report: ReadingReport, byWords: Boolean, dial: Dial, density: Density): List<Piece> {
    val length = dial.rim - dial.base
    // Words have no full hour of their own: it is what this reader does in one, or the best hour when that was more.
    val full = if (byWords) maxOf(report.bars.maxOf { it.words.toDouble() }, report.wordsPerMinute * 60.0, 1.0) else 3600.0
    val least = with(density) { 4.dp.toPx() }
    val part = with(density) { 1.5.dp.toPx() }
    return report.bars.take(HOURS).flatMapIndexed { hour, bar ->
        val shares = bar.books.indices
            .map { it to if (byWords) bar.bookWords[it].toDouble() else bar.books[it] }.filter { it.second > 0 }
        val total = shares.sumOf { it.second }
        if (total <= 0) return@flatMapIndexed emptyList()
        val all = (length * total / full).toFloat().coerceIn((least * shares.size).coerceAtMost(length), length)
        var from = dial.base
        shares.mapIndexed { index, (book, value) ->
            val end = dial.base + all
            // Room is kept for the books still to come, however little they have.
            val to = if (index == shares.lastIndex) end
            else (from + (all * value / total).toFloat().coerceAtLeast(least)).coerceAtMost(end - least * (shares.lastIndex - index))
            val inner = if (index == 0) from else from + part
            from = to
            Piece(hour, book, inner, to, Path().apply { addSector(dial, inner, to, dialAngle(hour.toFloat()), dialAngle(hour + 1f)) })
        }
    }
}

/** What the dial is painted with beside the colours of the books: the sky of the program in small, with the lamp as its sun. */
@Immutable
private class DialInks(inks: Inks) {
    private val c = inks.night
    private val dark = inks.dark
    val nightWell = if (dark) mix(c.floor, c.shelf, 0.75f) else mix(c.well, c.quiet, 0.12f)
    val dayWell = if (dark) mix(c.shelf, c.well, 0.92f) else mix(c.floor, c.shelf, 0.35f)
    val nightSky = if (dark) c.floor else c.well
    val daySky = if (dark) c.well else c.shelf
    /** The sun below the horizon, in the morning and in the evening. */
    val glow = if (dark) c.core else c.glow
    val star = c.text
    val sun = c.lamp
    val moon = if (dark) c.text else c.shelf
    /** The side of the moon that lies in the shade, on paper also its outline. */
    val shade = c.quiet
    val moonLight = if (dark) moon else shade
    /** Night does not shine on paper. */
    val moonGlow = if (dark) 0.34f else 0.2f
    /** The hand, by night. */
    val hand = if (dark) moon else shade
    /** Ticks of hours that have passed, and of those to come. */
    val passed = inks.quiet
    val coming = inks.grid
    /** Small letters in the middle: the sky of a night on paper is darker than the page. */
    val soft = if (dark) inks.quiet else mix(inks.quiet, inks.text, 0.35f)
    /** Names of books there: the light tone on a dark sky, the dark cloth on paper. On e-ink the cloth is the paper itself. */
    val named: (BookInk) -> Color = { if (dark || inks.eink) it.glow else it.deep }
}

/**
 * The circle of the day: a clock with one turn for 24 hours, midnight at the top. Every hour is a
 * sector as long as it was read, in the colours of the books. The hand shows what time it is, with
 * the sun or the moon at its end and the sky of that time in the middle. A finger takes it and turns
 * it through the day, and the middle tells about the hour it points to.
 *
 * Only the hand and the sky read where the hand is, so nothing is composed while it moves; when it
 * comes to another hour, the words in the middle and the dial are, and the caller is told.
 *
 * `now` is the time in hours, null for a day that is over: then the hand has come to midnight.
 * `hour` is the chosen hour, null for the whole day. `hint` shows, until somebody has done it
 * once, that the light at the end of the hand can be pushed along.
 */
@Composable
internal fun DayCircle(
    report: ReadingReport,
    goal: Int,
    now: Float?,
    lit: String?,
    byWords: Boolean,
    hour: Int?,
    onHour: (Int?) -> Unit,
    /** It is as wide as this lets it be. */
    modifier: Modifier = Modifier,
    hint: Boolean = false,
    /** Nobody knows about this day: it lies before the counting began. */
    unknown: Boolean = false,
    /** Nothing has to be scrolled where it stands: then the ring follows a finger in every direction from the start. */
    alone: Boolean = false,
) {
    val density = LocalDensity.current
    // The room in the circle does not grow with the letters. Large ones get one line less instead,
    // the diary below says all of it once more.
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) {
        BoxWithConstraints(modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
            val width = min(maxWidth, maxHeight)
            val dial = remember(width, density) { Dial(with(density) { width.toPx() }, density.density) }
            Face(report, goal, now, lit, byWords, hour, onHour, hint, unknown, alone, dial, width)
        }
    }
}

@Composable
private fun Face(
    report: ReadingReport, goal: Int, now: Float?, lit: String?, byWords: Boolean,
    hour: Int?, onHour: (Int?) -> Unit, hint: Boolean, unknown: Boolean, alone: Boolean, dial: Dial, width: Dp,
) {
    val inks = LocalInks.current
    val paint = remember(inks) { DialInks(inks) }
    val still = inks.eink
    val rest = now ?: 24f

    // Where the hand stands, in hours; a turn past midnight goes on counting.
    var place by remember { mutableFloatStateOf(if (still) rest else 0f) }
    var held by remember { mutableStateOf(false) }
    var opened by remember { mutableStateOf(still) }
    // Bound to the day and not to its numbers, see [DayColumns].
    val grown = remember(report.from) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(grown) { grown.animateTo(1f, arriving()) }
    LaunchedEffect(hour, held, rest) {
        if (held) return@LaunchedEffect
        val aim = if (hour == null) rest else hour + 0.5f
        // The first time the hand runs through the whole day up to now, afterwards it takes the shorter way.
        val to = if (opened) shorterWay(place, aim) else aim
        when {
            still || abs(to - place) < 0.001f -> place = to
            else -> {
                val spec = if (!opened) tween(400, easing = SWING) else if (hour == null) changing<Float>() else following()
                // The finger may take the hand on its way: from then on only the finger moves it.
                animate(place, to, animationSpec = spec) { value, _ -> if (!held) place = value }
            }
        }
        opened = true
    }

    val density = LocalDensity.current
    val ticks = rememberTicks()
    val grab = remember { Grab() }
    fun inside(at: Offset) = hypot(at.x - dial.middle, at.y - dial.middle) < dial.heart
    fun time(at: Offset) = dialTime(at.x - dial.middle, at.y - dial.middle)

    Box(
        Modifier
            .size(width)
            .dialSemantics(report, goal, now, hour, onHour)
            .scrub(
                Finger(
                    // A tap in the middle, or on the same hour again, gives the whole day back.
                    tap = { at ->
                        val to = if (inside(at)) null else time(at).toInt().takeIf { it != hour }
                        if (to != hour) {
                            ticks.firm()
                            onHour(to)
                        }
                    },
                    begin = { at ->
                        grab.from = if (inside(at)) place.mod(24f) else null
                        grab.x = at.x
                        grab.hour = hour
                        held = true
                        opened = true
                    },
                    move = { at, _ ->
                        // On the ring the hand stands under the finger, in the middle it goes along with it.
                        val to = grab.from?.let { (it + (at.x - grab.x) / HOUR_IN_MIDDLE.toPx()).mod(24f) } ?: time(at)
                        // Paper that is drawn slowly shows whole hours only.
                        place = if (still) to.toInt() + 0.5f else to
                        if (to.toInt() != grab.hour) {
                            grab.hour = to.toInt()
                            ticks.light()
                            onHour(to.toInt())
                        }
                    },
                    end = { _, _ -> held = false },
                    holds = { (it - dial.at(dial.orbit, place)).getDistance() < 28.dp.toPx() },
                    rests = { !inside(it) },
                    follows = { at, way ->
                        if (inside(at)) sideways(way.x, way.y) else alone || turnsDial(at.x - dial.middle, at.y - dial.middle, way.x, way.y)
                    },
                )
            ),
        contentAlignment = Alignment.Center
    ) {
        if (!still) Sky(dial, paint, faint = hour != null) { place }
        Hours(report, lit, byWords, now, hour, dial, paint) { grown.value }
        GoalRing(report, goal, dial) { grown.value }
        val grip = animateFloatAsState(if (held && !still) 1.3f else 1f, following(), label = "grip")
        // On e-ink the hand must not cut the reading of its hour in two: it begins where that ends.
        val clear = remember(report, byWords, dial, still) {
            if (still) pieces(report, byWords, dial, density).groupBy { it.hour }.mapValues { (_, all) -> all.maxOf { it.outer } } else emptyMap()
        }
        Hand(dial, paint, now, hour, hint && hour == null, clear, { grip.value }) { place }
        if (unknown) Text(t("app.charts.day.uncounted"), style = headingStyle())
        else Heart(report, goal, lit, byWords, now, hour, paint, with(density) { (dial.heart * 2).toDp() })
    }
}

/** How a finger holds the hand: the time it began with in the middle of the dial, null on the ring, and the hour told last. */
private class Grab {
    var from: Float? = null
    var x = 0f
    var hour: Int? = null
}

/** So far a finger in the middle goes for one hour. */
private val HOUR_IN_MIDDLE = 14.dp

/** For those who hear the page: the day in one sentence, and the hours as steps of a slider. */
private fun Modifier.dialSemantics(report: ReadingReport, goal: Int, now: Float?, hour: Int?, onHour: (Int?) -> Unit): Modifier =
    clearAndSetSemantics {
        val best = report.bars.withIndex().maxByOrNull { it.value.seconds }
        val day = if (report.seconds < 1) t("app.charts.day.spoken.none") else t("app.charts.day.spoken", "time" to duration(report.seconds))
        contentDescription = listOfNotNull(
            if (goal > 0) saidTogether(listOf(day, goalText(report.seconds, goal))) else day,
            best?.takeIf { it.value.seconds >= 60 }?.let { t("app.charts.day.spoken.best", "hours" to hourRange(it.index), "time" to duration(it.value.seconds)) },
        ).joinToString(". ")
        stateDescription = if (hour == null) t("app.charts.day.whole.spoken.in") else {
            val bar = report.bars.getOrNull(hour) ?: return@clearAndSetSemantics
            val read = bar.books.withIndex().filter { it.value > 0 }.map { report.books[it.index].title }
            if (bar.seconds <= 0) saidTogether(listOf(hourRange(hour), emptyHour(hour, now)))
            else saidTogether(listOf(hourRange(hour), duration(bar.seconds), words(bar.words.toLong())) + read)
        }
        pieces(HOURS, hour ?: now?.toInt() ?: 23) { onHour(it) }
        if (hour != null) customActions = listOf(CustomAccessibilityAction(t("app.charts.day.whole.spoken")) { onHour(null); true })
    }

internal fun goalText(seconds: Double, goal: Int): String =
    if (seconds >= goal * 60) t("app.charts.day.goal.done") else t("app.charts.day.goal", "time" to duration(goal * 60.0))

private fun emptyHour(hour: Int, now: Float?): String = if (now != null && hour > now) t("app.charts.day.hour.ahead") else t("ui.not.read")

/** Wells of all 24 hours, the night darker than the day, and in them what was read. */
@Composable
private fun Hours(
    report: ReadingReport, lit: String?, byWords: Boolean, now: Float?, hour: Int?, dial: Dial, paint: DialInks, grown: () -> Float,
) {
    val inks = LocalInks.current
    val books = LocalBookInks.current
    val density = LocalDensity.current
    val pieces = remember(report, byWords, dial) { pieces(report, byWords, dial, density) }
    val wells = remember(dial) {
        List(HOURS) { Path().apply { addSector(dial, dial.base, dial.rim, dialAngle(it.toFloat()), dialAngle(it + 1f)) } }
    }
    // The hour that is going on is filled as far as the hand has come.
    val begun = remember(dial, now) {
        now?.let { Path().apply { addSector(dial, dial.base, dial.rim, dialAngle(it.toInt().toFloat()), dialAngle(it), open = true) } }
    }
    // An hour with reading takes a little of the colour of its book: four minutes are seen from afar, too.
    val tints = remember(report, books, lit) {
        List(HOURS) { h ->
            report.bars.getOrNull(h)?.books?.withIndex()?.filter { it.value > 0 && (lit == null || report.books[it.index].id == lit) }
                ?.maxByOrNull { it.value }?.let { books.of(report.books[it.index].id).bar }
        }
    }
    val scratch = remember { Path() }
    Canvas(Modifier.fillMaxSize().graphicsLayer()) {
        if (inks.eink) {
            drawCircle(inks.grid, dial.rim, dial.center, style = Stroke(1.dp.toPx()))
            for (piece in pieces) report.books[piece.book].id.let { drawSector(piece.path, inks.shade(books.of(it), it, lit)) }
            if (hour != null) drawPath(wells[hour], inks.text, style = Stroke(2.dp.toPx()))
            return@Canvas
        }
        for (h in 0 until HOURS) {
            val ground = mix(paint.nightWell, paint.dayWell, daylight(h + 0.5f))
            val tint = tints[h]
            val color = when {
                h == hour -> mix(ground, tint ?: inks.text, if (tint == null) 0.12f else 0.36f)
                tint == null -> ground
                else -> mix(ground, tint, if (hour == null) 0.2f else 0.1f)
            }
            if (now == null || h < now.toInt()) drawPath(wells[h], color)
            else {
                drawPath(wells[h], color, alpha = if (h == hour) 0.85f else 0.6f)
                if (h == now.toInt() && begun != null) drawPath(begun, color)
            }
        }
        val open = grown()
        for (piece in pieces) {
            val book = report.books[piece.book].id
            val away = (hour != null && piece.hour != hour) || (lit != null && book != lit)
            val color = books.of(book).bar.let { if (away) inks.aside(it) else it }
            // The hours rise one after another, as if the hand woke them up on its way.
            val part = if (open >= 1f) 1f else ((open * ((now ?: 24f) + 5f) - piece.hour) / 5f).coerceIn(0f, 1f)
            if (part >= 1f) drawPath(piece.path, color)
            else if (part > 0f) {
                scratch.rewind()
                scratch.addSector(
                    dial, dial.base + (piece.inner - dial.base) * part, dial.base + (piece.outer - dial.base) * part,
                    dialAngle(piece.hour.toFloat()), dialAngle(piece.hour + 1f)
                )
                drawPath(scratch, color)
            }
        }
    }
}

/** On e-ink the books of a chart differ by pattern, as bars do in [drawBlock]. */
private fun DrawScope.drawSector(path: Path, ink: Ink) {
    if (ink.fill == Fill.Solid) {
        drawPath(path, ink.color)
        return
    }
    drawPattern(path, path.getBounds(), ink)
    drawPath(path, ink.color, style = Stroke(1.5.dp.toPx()))
}

/** The goal as a ring that closes; while it is open, a light runs at its end. */
@Composable
private fun GoalRing(report: ReadingReport, goal: Int, dial: Dial, grown: () -> Float) {
    val inks = LocalInks.current
    val part = if (goal > 0) (report.seconds / (goal * 60)).toFloat().coerceIn(0f, 1f) else 0f
    Canvas(Modifier.fillMaxSize().graphicsLayer()) {
        val corner = Offset(dial.middle - dial.goal, dial.middle - dial.goal)
        val area = Size(dial.goal * 2, dial.goal * 2)
        val line = if (inks.eink) 4.dp.toPx() else 3.dp.toPx()
        if (part < 1f || grown() < 1f) {
            drawArc(if (goal > 0 && !inks.eink) inks.track else inks.grid, 0f, 360f, false, corner, area, style = Stroke(1.5.dp.toPx()))
        }
        if (part <= 0f) return@Canvas
        val done = part * grown()
        drawArc(inks.main.color, -90f, 360f * done, false, corner, area, style = Stroke(line, cap = StrokeCap.Round))
        if (part < 1f && !inks.eink) drawLamp(dial.at(dial.goal, 24f * done), 3.5.dp.toPx(), inks.main.color, inks)
    }
}

/** The Great Bear, for those who read at night: places in a box of 1 by 0.45. */
private val DIPPER = listOf(0f to 0.3f, 0.17f to 0.09f, 0.33f to 0.1f, 0.5f to 0.13f, 0.55f to 0.4f, 0.88f to 0.45f, 0.97f to 0.1f)
/** Smaller stars, away from the words: angle in hours and distance from the middle. */
private val STARS = listOf(
    2.1f to 0.86f, 3.6f to 0.72f, 4.9f to 0.9f, 8.3f to 0.88f, 9.6f to 0.7f, 10.7f to 0.9f, 11.6f to 0.74f, 13.1f to 0.88f,
    14.2f to 0.7f, 15.3f to 0.9f, 19.2f to 0.91f, 20.6f to 0.8f, 22f to 0.92f
)

/** The sky at the time of the hand: stars, a glow in the morning and in the evening, a pale day. */
@Composable
private fun Sky(dial: Dial, paint: DialInks, faint: Boolean, place: () -> Float) {
    val radius = dial.goal
    val horizon = remember(dial, paint) {
        Brush.radialGradient(
            0f to paint.glow.copy(alpha = 0.55f), 1f to paint.glow.copy(alpha = 0f),
            center = Offset(dial.middle, dial.middle + radius * 1.05f), radius = radius * 1.3f
        )
    }
    val bear = remember(dial) {
        val wide = radius * 0.86f
        DIPPER.map { (x, y) -> Offset(dial.middle + (x - 0.5f) * wide, dial.middle + (y - 0.2f) * wide - radius * 0.66f) }
    }
    val small = remember(dial) { STARS.map { (turn, away) -> dial.at(radius * away, turn) } }
    Canvas(Modifier.fillMaxSize().graphicsLayer()) {
        val time = place().mod(24f)
        val light = daylight(time)
        val warm = twilight(time)
        drawCircle(mix(paint.nightSky, paint.daySky, light), radius, dial.center)
        if (warm > 0f) drawCircle(horizon, radius, dial.center, alpha = warm)
        val dim = (1f - light) * (1f - warm * 0.75f) * if (faint) 0.5f else 1f
        if (dim > 0.02f) {
            drawPoints(small, PointMode.Points, paint.star, 1.2.dp.toPx(), StrokeCap.Round, alpha = dim * 0.3f)
            drawPoints(bear, PointMode.Points, paint.star, 2.dp.toPx(), StrokeCap.Round, alpha = dim * 0.5f)
        }
    }
}

/** The ticks and numerals of the clock, and the hand with the sun or the moon at its end. */
@Composable
private fun Hand(
    dial: Dial, paint: DialInks, now: Float?, hour: Int?, hint: Boolean, clear: Map<Int, Float>, grip: () -> Float, place: () -> Float,
) {
    val inks = LocalInks.current
    val density = LocalDensity.current
    val style = axisStyle().copy(color = inks.quiet)
    val measurer = rememberTextMeasurer(12)
    val numerals = remember(measurer, style) { List(8) { measurer.measure("${it * 3}", style, maxLines = 1) } }
    val far = with(density) { 20.dp.toPx() }
    fun glow(color: Color, strength: Float) = Brush.radialGradient(
        0f to color.copy(alpha = strength), 0.35f to color.copy(alpha = strength * 0.62f), 1f to color.copy(alpha = 0f),
        center = Offset.Zero, radius = far
    )
    val sunGlow = remember(paint, far) { glow(paint.sun, 0.5f) }
    val moonGlow = remember(paint, far) { glow(paint.moonLight, paint.moonGlow) }
    val body = remember { Body() }
    val ring = remember(density) { Stroke(with(density) { 1.5.dp.toPx() }) }
    Canvas(Modifier.fillMaxSize().graphicsLayer()) {
        val time = place().mod(24f)
        val passed = now ?: 24f
        val hair = 1.dp.toPx()
        // Two small arrows right beside the light say that it can be pushed along; in hours on the ring.
        val tip = 29 * hair / (dial.orbit * 2 * PI.toFloat()) * HOURS
        val wing = tip - 5 * hair / (dial.orbit * 2 * PI.toFloat()) * HOURS
        for (tick in dial.ticks) {
            val apart = apart(tick.time, time)
            if (hint && apart > wing * 0.9f && apart < tip * 1.1f) continue
            // They rise under the hand once it is being turned.
            val near = if (hour == null || inks.eink) 0f else (1f - apart / 1.7f).coerceAtLeast(0f)
            val half = (if (tick.full) 3f else 1.5f) * hair + near * near * 3.5f * hair
            val low = dial.orbit - half
            val high = dial.orbit + half
            drawLine(
                if (tick.time <= passed) paint.passed else paint.coming,
                Offset(dial.middle + tick.x * low, dial.middle + tick.y * low), Offset(dial.middle + tick.x * high, dial.middle + tick.y * high),
                hair, StrokeCap.Round, alpha = if (tick.full) 1f else 0.7f
            )
        }
        for (index in numerals.indices) {
            val text = numerals[index]
            val at = dial.at(dial.orbit, index * 3f)
            // A figure steps aside when the light comes near, and for the mark that says what time it is.
            if (now != null && hour != null && apart(index * 3f, now) < 0.6f) continue
            val far = apart(index * 3f, time) - if (hint) tip * 1.4f else 0.75f
            val seen = if (inks.eink) (if (far > 0f) 1f else 0f) else (far / 0.15f).coerceIn(0f, 1f)
            if (seen > 0f) drawText(text, topLeft = Offset(at.x - text.size.width / 2f, at.y - text.size.height / 2f), alpha = seen)
        }
        if (now != null && hour != null) {
            val then = dial.at(dial.orbit, now)
            drawCircle(inks.surface, 5.dp.toPx(), then)
            drawCircle(inks.text, 3.dp.toPx(), then, style = ring)
        }
        if (hint) for (side in -1..1 step 2) for (edge in -1..1 step 2) drawLine(
            inks.text, dial.at(dial.orbit, time + side * tip), dial.at(dial.orbit + edge * 5 * hair, time + side * wing), 1.75f * hair, StrokeCap.Round
        )
        val at = dial.at(dial.orbit, time)
        val size = 7.dp.toPx() * grip()
        val foot = dial.at(clear[time.toInt()]?.let { (it + 4 * hair).coerceAtMost(dial.orbit - size) } ?: (dial.base - 2 * hair), time)
        val top = dial.at(dial.orbit - size, time)
        val light = daylight(time)
        if (inks.eink) {
            // Hollow by day, filled by night. The frame of a chosen hour says enough without a hand.
            if (hour == null) drawLine(inks.text, foot, top, 2.dp.toPx())
            drawCircle(inks.surface, size + 3.dp.toPx(), at)
            drawCircle(inks.text, size, at)
            if (light > 0.3f) drawCircle(inks.surface, size - 2.dp.toPx(), at)
            return@Canvas
        }
        val color = mix(paint.hand, paint.sun, light)
        drawLine(color, foot, top, 1.5.dp.toPx(), StrokeCap.Round)
        translate(at.x, at.y) {
            if (light > 0f) drawCircle(sunGlow, far, Offset.Zero, alpha = light)
            if (light < 1f) drawCircle(moonGlow, far, Offset.Zero, alpha = 1f - light)
            drawCircle(mix(paint.shade, paint.sun, light), size, Offset.Zero)
            // On paper the shaded side goes all round as an outline, or white would lie on white.
            val lit = if (paint.moon == paint.hand) size else size - 1.2.dp.toPx() * (1f - light)
            drawPath(body.litSide(lit, light), mix(paint.moon, paint.sun, light))
        }
    }
}

/** How many hours lie between two times, the shorter way. */
private fun apart(a: Float, b: Float): Float = abs(a - b).let { if (it > 12f) 24f - it else it }

/** The lit side of the moon, which fills up to the whole sun: half a disc and beside it half an ellipse. */
private class Body {
    private val path = Path()
    private var radius = 0f
    private var light = 0f

    /** Around the zero point. All night and all day it stays the same and is not made anew. */
    fun litSide(radius: Float, light: Float): Path {
        if (radius == this.radius && light == this.light) return path
        this.radius = radius
        this.light = light
        val half = radius * (0.35f + 0.65f * light)
        path.rewind()
        path.arcTo(Rect(Offset.Zero, radius), -90f, 180f, true)
        path.arcTo(Rect(-half, -radius, half, radius), 90f, 180f, false)
        path.close()
        return path
    }
}

/** The words in the middle: the whole day and its goal, the lit book and its part of the day, or the chosen hour with its books. */
@Composable
private fun Heart(
    report: ReadingReport, goal: Int, lit: String?, byWords: Boolean, now: Float?, hour: Int?, paint: DialInks, width: Dp,
) {
    val quiet = paint.soft
    val small = MaterialTheme.typography.bodySmall
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        val only = if (lit == null) null else report.books.firstOrNull { it.id == lit && it.seconds > 0 }
        if (hour == null && only != null) {
            Text(
                only.name, Modifier.widthIn(max = width * 0.84f), style = bookStyle(16),
                maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center
            )
            Number(only.seconds, only.words.toLong(), byWords, quiet, width, paint.named(LocalBookInks.current.of(only.id)))
            return@Column
        }
        if (hour == null) {
            if (report.seconds < 1) Text(if (now == null) t("app.charts.day.none") else t("app.charts.day.none.yet"), style = headingStyle())
            else Number(report.seconds, report.words.toLong(), byWords, quiet, width)
            if (goal > 0) Text(goalText(report.seconds, goal), style = small, color = quiet)
            return@Column
        }
        val bar = report.bars.getOrNull(hour) ?: return@Column
        Text(hourRange(hour), style = small, color = quiet)
        if (bar.seconds <= 0) {
            Text(emptyHour(hour, now), style = headingStyle())
            return@Column
        }
        // Smaller than that of the day: the hour stands above it, and below it a name that may take two lines.
        Number(bar.seconds, bar.words.toLong(), byWords, quiet, width, part = 0.35f)
        val read = remember(report, hour) { bar.books.withIndex().filter { it.value > 0 }.sortedByDescending { it.value } }
        // Two names need the room of this line, and so do large letters; the diary below has all numbers once more.
        val roomy = LocalDensity.current.fontScale < 1.15f
        if (roomy && read.size == 1 && (byWords || bar.words > 0uL)) {
            Text(if (byWords) duration(bar.seconds) else words(bar.words.toLong()), style = small, color = quiet)
        }
        // The circle narrows towards its foot, and the last name stands lowest.
        read.take(2).forEachIndexed { index, (book, _) ->
            Title(report.books[book], paint, width * if (index == 0 && read.size > 1) 0.88f else 0.78f, if (read.size > 1) 1 else 2)
        }
    }
}

/** The name of a book in its own colour, as its hours have it. */
@Composable
private fun Title(book: ReportBook, paint: DialInks, width: Dp, lines: Int) {
    Text(
        book.name, Modifier.widthIn(max = width), style = bookStyle(16, paint.named(LocalBookInks.current.of(book.id))),
        maxLines = lines, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center
    )
}

/** A time or a number of words in large figures; their size is this part of the width of the circle, whatever letters the system has. */
@Composable
private fun Number(seconds: Double, words: Long, byWords: Boolean, quiet: Color, width: Dp, color: Color = LocalInks.current.large, part: Float = 0.49f) {
    if (seconds < 60 && !byWords) return Text(duration(seconds), style = figureStyle(26, color))
    val size = width.value * part / LocalDensity.current.fontScale.coerceAtLeast(1f)
    Figures(if (byWords) wordsParts(words) else durationParts(seconds), size.toInt(), width * 0.84f, color = color, quiet = quiet)
}

/** Swings a little past the mark and comes back: a hand that is loose enough to be turned. */
private val SWING = CubicBezierEasing(0.3f, 0.9f, 0.5f, 1.12f)
