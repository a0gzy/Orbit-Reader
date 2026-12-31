package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.fittingTitle
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.stats.NBSP
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.sqrt

// The parts of the settings hang like planets on an orbit that passes at the left of the window, and the lamp stands at the open one:
// from there comes the light of the whole page. When another part is opened, the lamp goes along the orbit to it; on a phone the planet
// rises to the top of the page and takes its light with it.

/** A piece of a very large circle from `top` to `bottom`: at both ends it is at `left`, in its middle `bend` further to the right. */
@Immutable
internal data class SideBow(val top: Float, val bottom: Float, val left: Float, val bend: Float) {
    private val half = (bottom - top) / 2
    private val radius = (half * half + bend * bend) / (2 * bend)

    /** Beyond both ends it goes on, back to the left. */
    fun x(y: Float): Float {
        val away = (y - (top + bottom) / 2).coerceIn(-radius, radius)
        return left + bend - radius + sqrt(radius * radius - away * away)
    }
}

/** How the settings are composed: list and part side by side, one after the other on a phone, and with a wide list on one that lies. */
internal enum class Room { Wide, Phone, Low }

internal fun roomOf(width: Float, height: Float): Room = when {
    width >= 700f && height >= 520f -> Room.Wide
    width > height && width >= 560f -> Room.Low
    else -> Room.Phone
}

/** Where the planets stand in the window, in dp. */
@Immutable
internal data class Orbit(
    val bows: List<SideBow>, /** Where the first row begins, how high every one is, and how many there are in a column. */ val top: Float, val high: Float, val rows: Int,
    /** Width of a column. */ val wide: Float, /** The bar above ends here, and the orbit comes out from under it. */ val from: Float = top,
) {
    fun x(at: Int): Float = bows[(at / rows).coerceIn(bows.indices)].x(middle(at))
    fun middle(at: Int): Float = top + (at % rows + 0.5f) * high
    val foot: Float get() = top + rows * high

    /** Move only when a row would be cut off or hidden in the edge fade. */
    fun reveal(at: Int, current: Float, visible: Float, limit: Float): Float {
        val center = middle(at) - from
        val middle = center - visible * 0.5f
        val slack = ((visible - high) * 0.5f - 20f).coerceAtLeast(0f)
        return current.coerceIn(middle - slack, middle + slack).coerceIn(0f, limit)
    }

    /** A place between two planets, for the lamp on its way. */
    fun spot(at: Float): Pair<Float, Float> {
        val a = floor(at).toInt()
        val b = ceil(at).toInt()
        val y = between(middle(a), middle(b), at - a)
        // Within one column it stays on the bow.
        return (if (a / rows == b / rows) bows[(a / rows).coerceIn(bows.indices)].x(y) else between(x(a), x(b), at - a)) to y
    }
}

/** The orbit for a window: `from` and `to` are the edges left by the bar above and by what the system covers. */
internal fun orbitOf(room: Room, count: Int, left: Float, width: Float, from: Float, to: Float, letters: Float = 1f): Orbit {
    val space = to - from
    // Preserve the original spacing of eight settings, even as the list grows.
    val least = if (letters > 1.15f) 66f else 58f
    return when (room) {
        Room.Low -> {
            val rows = (count + 1) / 2
            val high = ((space - 8f) / 4).coerceIn(least, 78f)
            val wide = (width - left) / 2
            val top = from + ((space - high * rows) / 2).coerceAtLeast(0f)
            Orbit(List(2) { SideBow(top, top + high * rows, left + 40f + it * wide, 9f) }, top, high, rows, wide, from)
        }
        else -> {
            val beside = room == Room.Wide
            val high = ((space - 12f) / 8).coerceIn(least, if (beside) 82f else 86f)
            // In a high window they gather a little above the middle of the sky, as the eye expects it.
            val top = from + ((space - high * count) * 0.36f).coerceAtLeast(0f)
            Orbit(listOf(SideBow(top, top + high * count, left + if (beside) 52f else 40f, if (beside) 24f else 15f)), top, high, count, width - left, from)
        }
    }
}

/** A quiet position marker at rest, brighter and wider while the list moves. */
@Composable
internal fun Modifier.orbitScroll(scroll: ScrollState, bottom: Dp): Modifier {
    val look = LocalLook.current
    val moving by animateFloatAsState(
        if (scroll.isScrollInProgress) 1f else 0f,
        if (look.still) snap() else if (scroll.isScrollInProgress) tween(120) else tween(360, 240),
        label = "settings scroll",
    )
    return drawWithContent {
        drawContent()
        val limit = scroll.maxValue
        if (limit <= 0 || limit == Int.MAX_VALUE) return@drawWithContent
        val inset = 10.dp.toPx()
        val track = size.height - bottom.toPx() - 2 * inset
        if (track <= 0f) return@drawWithContent
        val height = minOf(track * 0.7f, 76.dp.toPx(), track * track / (track + limit))
        val y = inset + (track - height) * scroll.value / limit
        val x = size.width - 6.dp.toPx()
        val c = look.now
        val ink = if (c.eink) c.text else mix(c.quiet, c.lamp, moving).copy(alpha = between(0.42f, 0.9f, moving))
        drawLine(ink, Offset(x, y), Offset(x, y + height), (if (look.still) 2f else 2f + moving).dp.toPx(), StrokeCap.Round)
    }.sinking(scroll, bottom, above = true)
}

/** What moves on the orbit. */
@Stable
internal class Flight(first: SettingsPart, open: Boolean) {
    /** At which planet the lamp stands; on its way it is between two of them. */
    val lamp = Animatable(first.ordinal.toFloat())
    /** On a phone: 0 the list, 1 the part is open and its planet stands in the bar above it. */
    val depth = Animatable(if (open) 1f else 0f)
    /** The planet in the air: the list does not draw it meanwhile. */
    var rising by mutableStateOf(first.takeIf { open })
}

/** The planets with their names. `chosen` is null where the list stands alone. */
@Composable
internal fun PlanetList(
    orbit: Orbit, flight: Flight, scroll: ScrollState, chosen: SettingsPart?, told: (SettingsPart) -> String, choose: (SettingsPart) -> Unit, modifier: Modifier = Modifier,
) {
    val look = LocalLook.current
    val parts = SettingsPart.entries
    LaunchedEffect(chosen) {
        val at = (chosen ?: return@LaunchedEffect).ordinal.toFloat()
        if (look.still) flight.lamp.snapTo(at) else flight.lamp.animateTo(at, turning())
    }
    Box(modifier.height((orbit.rows * orbit.high).dp).drawBehind {
        for (part in parts) if (flight.rising != part || flight.depth.value <= 0f) {
            val at = part.ordinal
            val lit = (1f - abs(flight.lamp.value - at)).coerceIn(0f, 1f)
            drawPlanet(part, Offset(orbit.x(at).dp.toPx(), (orbit.middle(at) - orbit.top).dp.toPx()), lit, look.now, (orbit.middle(at).dp.toPx() - scroll.value))
        }
    }) {
        // All names are equally large, as large as the longest one allows.
        val longest = remember { parts.maxBy { it.label.length } }
        val room = orbit.wide - orbit.x(longest.ordinal % orbit.rows) - PLANET - 32f
        val (letters, _) = fittingTitle(longest.label.replace(" ", NBSP), room.dp, NAME_SIZES) { titleLetters(it, FontWeight.Normal) }
        for (part in parts) {
            val at = part.ordinal
            val x = orbit.x(at)
            Row(
                Modifier
                    .offset((x - PLANET - 5f).dp, ((at % orbit.rows) * orbit.high).dp)
                    .width((orbit.wide * (at / orbit.rows + 1) - (x - PLANET - 5f) - if (chosen != null) 4f else 12f).dp)
                    .height(orbit.high.dp)
                    .padding(vertical = 3.dp)
                    .clip(RoundedCornerShape((orbit.high / 2).dp))
                    .clickable(role = if (chosen != null) Role.Tab else Role.Button) { choose(part) }
                    .semantics { if (chosen != null) selected = part == chosen }
                    .padding(start = (PLANET * 2 + 21f).dp, end = 10.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                PlanetWords(part, part == chosen, letters, (orbit.wide * (at / orbit.rows + 1) - x - PLANET - 26f - if (chosen != null) 4f else 12f).dp, told)
            }
        }
    }
}

/** What stands beside a planet. By itself: while a slider moves, only the line that tells of it is composed anew. */
@Composable
private fun PlanetWords(part: SettingsPart, open: Boolean, letters: TextStyle, wide: Dp, told: (SettingsPart) -> String) = Column {
    val words = told(part)
    // A little smaller rather than cut, where large letters have no room.
    val (quietly, _) = fittingTitle(words, wide, QUIET_SIZES) { sayLetters(it, FontWeight.Medium) }
    Words(part.label, letters, maxLines = 1) { if (open) title else text }
    // In the full light of the lamp the quiet colour would be too pale.
    Words(words, quietly, maxLines = 1) { if (open && dark) soft else quiet }
}

private val QUIET_SIZES = listOf(14f to 1, 13f to 1, 12f to 1, 13f to 1)

private val NAME_SIZES = listOf(20.5f to 1, 19f to 1, 17.5f to 1, 16f to 1, 14.5f to 1, 13f to 1)

/** Radius of the disc of a planet, in the list and in the bar above an open part. */
internal const val PLANET = 21f
internal const val PLANET_ABOVE = 18f

/** A planet: a disc with its sign; `lit` where the lamp is. `y` is where it stands in the window: there the sky behind it has its colour. */
internal fun DrawScope.drawPlanet(part: SettingsPart, at: Offset, lit: Float, c: Night, y: Float, radius: Float = PLANET) {
    val r = radius.dp.toPx()
    val dp = 1.dp.toPx()
    // The orbit passes behind the planet and does not shine through its edge.
    drawCircle(if (c.eink) c.room else mix(c.skyTop, c.skyLow, (y / size.height).coerceIn(0f, 1f)), r + dp, at)
    drawCircle(if (c.eink) (if (lit > 0.5f) c.text else c.room) else mix(if (c.dark) mix(c.well, c.shelf, 0.15f) else c.well, c.lamp, lit), r, at)
    if (c.eink) drawCircle(c.text, r, at, style = Stroke(1.2f * dp))
    val sign = radius / PLANET * between(21f, 22.5f, lit)
    drawSign(part.sign, if (c.eink) (if (lit > 0.5f) c.room else c.text) else mix(c.quiet, c.ink, lit), at, sign.dp.toPx(), between(2f, 2.4f, lit))
}

/**
 * The orbits through the window. Drawn by the page behind everything; `seen` goes with the list, `lamp` is between which planets the lamp hangs:
 * around it a piece of the way is lit, as on the PC.
 */
internal fun DrawScope.drawOrbit(orbit: Orbit, scroll: Float, c: Night, seen: Float, lamp: Float) {
    if (seen <= 0f) return
    val line = 1.dp.toPx()
    val steps = 64
    // It comes out of the dark under the bar. Below it goes down behind the ground; where there is none, back into the dark.
    val top = (minOf(orbit.from, orbit.top - 14f) - 14f).dp.toPx()
    val sinks = orbit.bows.size == 1
    for (bow in orbit.bows) {
        val end = if (sinks) maxOf(size.height + scroll, (orbit.foot + 40f).dp.toPx()) else (orbit.foot + 22f).dp.toPx()
        var last = Offset(bow.x(top / density).dp.toPx(), top - scroll)
        for (step in 1..steps) {
            val y = between(top, end, step / steps.toFloat())
            val next = Offset(bow.x(y / density).dp.toPx(), y - scroll)
            val share = step / steps.toFloat()
            val fade = minOf(share / 0.05f, if (sinks) 1f else (1f - share) / 0.22f).coerceIn(0f, 1f)
            drawLine(c.faint(0.5f * fade * seen), last, next, line)
            last = next
        }
    }
    if (c.eink) return
    val bow = orbit.bows[(lamp / orbit.rows).toInt().coerceIn(orbit.bows.indices)]
    val (_, y) = orbit.spot(lamp)
    for (side in intArrayOf(-1, 1)) for (step in 0 until LIT_STEPS) {
        val from = y + side * (PLANET + LIT * step / LIT_STEPS)
        val to = y + side * (PLANET + LIT * (step + 1) / LIT_STEPS)
        val light = (1f - (step + 0.5f) / LIT_STEPS).let { it * it }
        drawLine(c.lamp.copy(alpha = 0.95f * light * seen), Offset(bow.x(from).dp.toPx(), from.dp.toPx() - scroll), Offset(bow.x(to).dp.toPx(), to.dp.toPx() - scroll), 2 * line)
    }
}

/** So far from the lamp its light runs along the orbit. */
private const val LIT = 30f
private const val LIT_STEPS = 10

/**
 * The light the open planet throws to its part, as the open book in the library throws it onto the shelf: a wide plane and a brighter one in
 * it, whose edges meet in the lamp. While the lamp goes to another planet, the beam sweeps along like that of a lighthouse.
 */
internal fun DrawScope.drawBeam(from: Offset, far: Float, beam: Path, c: Night) {
    for ((half, light) in BEAMS) {
        beam.rewind()
        beam.moveTo(from.x, from.y)
        beam.lineTo(far, from.y - half.dp.toPx())
        beam.lineTo(far, from.y + half.dp.toPx())
        beam.close()
        drawPath(beam, Brush.horizontalGradient(listOf(c.glow.copy(alpha = light), c.glow.copy(alpha = 0f)), from.x, far))
    }
}

/** Half of its width where it ends, and how strong it is where it begins. */
private val BEAMS = listOf(150f to 0.3f, 64f to 0.26f)
