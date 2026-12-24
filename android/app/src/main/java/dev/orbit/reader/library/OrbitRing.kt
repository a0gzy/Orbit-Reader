package dev.orbit.reader.library

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.soft
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

// The orbit of the open book as it is drawn: the disc, the way that is read as a lit arc, the lamp, the chapters as ticks around it.

/** Between the orbit and its ticks. */
private const val APART = 7f

/** So near to the lamp no tick has room. */
private const val TOUCH = 15f

/** The light beside the lit line: how wide, and how much of it. In a few steps it has no edge. */
private val GLOW = listOf(19f to 0.03f, 14.5f to 0.045f, 10.5f to 0.06f, 7f to 0.08f)

/** How far to both sides of a finger the chapters rise. */
private const val REACH = 78f

/** Length of the orbit in dp. */
internal val Frame.length: Float get() = (2 * PI * r).toFloat()

/** Lines and lamp are a little finer on a small orbit. */
internal val Frame.unit: Float get() = (r / 150f).coerceIn(0.82f, 1.1f)

private fun here(sky: Sky?): Float = if (sky?.book?.here == true) 1f else 0f

/** The disc behind the cover with its orbit, and a piece of the orbit on which the neighbours stand. */
@Composable
internal fun OrbitDisc(frame: Frame, state: SkyState) {
    val look = LocalLook.current
    Spacer(Modifier.fillMaxSize().graphicsLayer { alpha = state.sunk * state.dawned(0f, 0.6f) }.drawBehind {
        val c = look.now
        val middle = Offset(frame.x * density, frame.y * density)
        val r = frame.r * density
        val thin = density
        outerOrbit(frame, c, middle, thin)
        val flare = state.round.flare
        if (c.eink) drawCircle(c.room, r, middle)
        else drawCircle(Brush.verticalGradient(listOf(mix(c.moonTop, c.rim, 0.3f * flare), mix(c.moonLow, c.core, 0.45f * flare)), middle.y - r, middle.y + r), r, middle)
        // As long as nobody knows what hangs here nothing says that it is empty.
        val here = if (state.known || state.round.sky != null) state.round.blend(::here) else 1f
        if (here > 0f) drawCircle(c.faint(0.42f * here), r, middle, style = Stroke(thin))
        // The orbit of a book that is not here is only a promise.
        if (here < 1f) drawCircle(c.faint(0.65f * (1f - here)), r, middle, style = Stroke(thin, pathEffect = PathEffect.dashPathEffect(floatArrayOf(5f * density, 5f * density))))
    })
}

private fun DrawScope.outerOrbit(frame: Frame, c: Night, middle: Offset, thin: Float) {
    if (frame.planets.isEmpty() || c.eink) return
    val r = frame.outer * density
    val corner = Offset(middle.x - r, middle.y - r)
    val size = Size(r * 2, r * 2)
    val line = c.line.copy(alpha = 0.4f)
    val none = c.line.copy(alpha = 0f)
    if (frame.scene == Scene.Wide) {
        // It fades towards the bar.
        val from = frame.bar.bottom - 6f
        drawArc(Brush.verticalGradient(listOf(none, line), from * density, (from + 70f) * density), -90f + 40f, 110f, false, corner, size, style = Stroke(thin))
        return
    }
    val high = frame.planet.second
    val fade = Brush.verticalGradient(0f to none, 0.3f to line, 0.7f to line, 1f to none, startY = (frame.y - high * 1.1f) * density, endY = (frame.y + high * 1.1f) * density)
    for (at in frame.planets) drawArc(fade, at - 90f - 32f, 64f, false, corner, size, style = Stroke(thin))
}

/** A point of the orbit in pixels, `out` dp further from the middle. */
private fun DrawScope.onRing(frame: Frame, share: Float, out: Float = 0f): Offset {
    val angle = share * 2 * PI
    val r = frame.r + out
    return Offset((frame.x + r * sin(angle)).toFloat() * density, (frame.y - r * cos(angle)).toFloat() * density)
}

private fun DrawScope.arc(frame: Frame, colour: Color, from: Float, to: Float, wide: Float, round: Boolean = false) {
    val r = frame.r * density
    drawArc(
        colour, from * 360f - 90f, (to - from) * 360f, false, Offset(frame.x * density - r, frame.y * density - r), Size(r * 2, r * 2),
        style = Stroke(wide * density, cap = if (round) StrokeCap.Round else StrokeCap.Butt)
    )
}

/** Chapters, the way that is read, and the lamp. Everything that moves here is asked for while drawing. */
@Composable
internal fun OrbitTrail(frame: Frame, state: SkyState, path: OrbitPath?, last: OrbitPath?, finished: Boolean, label: () -> Box?) {
    val look = LocalLook.current
    val ticks = remember(path, frame.r) { path?.let { orbitTicks(it, frame.length) } }
    val before = remember(last, frame.r) { last?.let { orbitTicks(it, frame.length) } }
    val measurer = rememberTextMeasurer(16)
    Spacer(Modifier.fillMaxSize().graphicsLayer { alpha = state.sunk * state.dawned(0f, 0.6f) }.drawBehind {
        val c = look.now
        val lamp = state.lamp
        val round = state.round
        // The ticks of the last book go with its words, those of the new one come with them.
        if (before != null && round.lightOfLast > 0f) ruler(frame, c, before, lamp.at, round.lightOfLast, null)
        val light = round.light
        if (ticks != null && path != null && light > 0f) {
            ruler(frame, c, ticks, lamp.at, light, label())
            if (state.finger.rise > 0f) wave(frame, c, path, ticks, state.finger.share, state.finger.rise, lamp.at)
            if (state.finger.rise > 0f) numbers(frame, c, ticks, state.finger, lamp.at, measurer)
        }
        val here = state.round.blend(::here)
        if (here > 0f) trail(frame, c, lamp.home, lamp.at, state.finger.rise, here, finished && round.turn >= 1f)
    })
}

/** Ticks around the whole orbit, without those under the lamp and under the percent. */
private fun DrawScope.ruler(frame: Frame, c: Night, ticks: List<OrbitTick>, lamp: Float, light: Float, label: Box?) {
    val clear = TOUCH / frame.length
    for (tick in ticks) {
        if (tick.length == 0f || abs(apart(tick.share, lamp)) < clear) continue
        val (x, y) = frame.onOrbit(tick.share, APART + tick.length / 2)
        if (label != null && x > label.left - 7f && x < label.right + 7f && y > label.top - 6f && y < label.bottom + 6f) continue
        drawLine(
            if (c.eink) c.text else c.quiet.copy(alpha = tick.light * light), onRing(frame, tick.share, APART), onRing(frame, tick.share, APART + tick.length),
            (if (tick.length > 8f) 1.3f else 1f) * density
        )
    }
}

/** Around a finger every chapter shows, also those between the ticks, and they rise like a wave: so one of 257 can be hit. The chapter itself is lit along the orbit. */
private fun DrawScope.wave(frame: Frame, c: Night, path: OrbitPath, ticks: List<OrbitTick>, at: Float, rise: Float, lamp: Float) {
    val here = path.chapterAt(at)
    val length = frame.length
    for (index in ticks.indices) {
        val tick = ticks[index]
        val far = abs(apart(tick.share, at)) * length / REACH
        if (far >= 1f || abs(apart(tick.share, lamp)) * length < TOUCH) continue
        val bell = (1f - far * far).let { it * it } * rise
        val base = tick.length.coerceAtLeast(4f)
        val own = index == here
        val light = (if (own) 1f else 0.25f + 0.65f * bell) * sqrt(bell)
        val colour = if (c.eink) c.text else (if (own) c.title else c.quiet).copy(alpha = light)
        drawLine(colour, onRing(frame, tick.share, APART), onRing(frame, tick.share, APART + base + 13f * bell), (1f + 0.7f * bell) * density, StrokeCap.Round)
    }
    val end = if (here + 1 < path.count) path.start(here + 1) else 1f
    arc(frame, if (c.eink) c.text else c.title.copy(alpha = 0.85f * rise), path.start(here), end, 3f, round = true)
}

/** Whether a number beside the ring has room here. */
private fun Frame.isFree(x: Float, y: Float): Boolean = y > bar.bottom - 8f && y < (if (centred) words.top + 4f else horizon.top - 7f) && x > 18f && x < width - 18f &&
    (centred || x < words.left - 16f || x > words.right + 16f) &&
    planets.indices.none { planetAt(it).let { (px, py) -> abs(px - x) < planet.first / 2 + 15f && abs(py - y) < planet.second / 2 + 11f } }

/** So near the middle of a number may come to a plate. */
private const val NEAR = 11f

/** Numbers at the long ticks: they wake up while a finger is on the ring. */
private fun DrawScope.numbers(frame: Frame, c: Night, ticks: List<OrbitTick>, finger: OrbitFinger, lamp: Float, measurer: TextMeasurer) {
    val length = frame.length
    for (tick in ticks) {
        if (tick.number == 0 || abs(apart(tick.share, lamp)) * length < 34f || abs(apart(tick.share, finger.share)) * length < 66f) continue
        // Outside of the ticks; where the bar, the words or a neighbour stand there, inside of the orbit and lighter, for there is the disc.
        val beside = frame.onOrbit(tick.share, 29f)
        val free = frame.isFree(beside.first, beside.second)
        val (x, y) = if (free) beside else frame.onOrbit(tick.share, -15f)
        // Half of a number that looks out from under the plate is another number.
        val off = finger.plate?.let { plate -> maxOf(maxOf(plate.left - x, x - plate.right), maxOf(plate.top - y, y - plate.bottom)) } ?: Float.MAX_VALUE
        val seen = if (c.eink) (if (off > NEAR) 1f else 0f) else soft(off, NEAR, NEAR + 12f)
        if (seen <= 0f) continue
        val words = measurer.measure("${tick.number}", figureLetters(16f), maxLines = 1)
        drawText(words, if (free) c.quiet else c.title, Offset(x * density - words.size.width / 2f, y * density - words.size.height / 2f), alpha = finger.rise * seen)
    }
}

/**
 * What has been read, and the lamp. When it is taken away the way between it and the reader stays seen, half as bright, with a small ring at
 * the place of the reader. `grip` is 1 under a finger.
 */
private fun DrawScope.trail(frame: Frame, c: Night, home: Float, lamp: Float, grip: Float, here: Float, finished: Boolean) {
    val unit = frame.unit
    val light = c.lamp
    val away = abs(home - lamp) > 0.0008f
    val from = minOf(home, lamp)
    val to = maxOf(home, lamp)
    if (away) arc(frame, if (c.eink) c.text else light.copy(alpha = 0.4f * here), from, to, if (c.eink) 1.5f else 3.6f * unit)
    if (from > 0.0015f) {
        // The light of the line on the air beside it.
        if (!c.eink) for ((wide, share) in GLOW) arc(frame, light.copy(alpha = share * here), 0f, from, wide * unit, round = true)
        arc(frame, light.copy(alpha = here), 0f, from, (if (c.eink) 4.4f else 3.8f) * unit, round = true)
    }
    if (away) {
        val ring = onRing(frame, home)
        drawCircle(if (c.eink) c.room else c.moonLow, 6.5f * unit * density, ring)
        drawCircle(light.copy(alpha = here), 5.5f * unit * density, ring, style = Stroke(2f * unit * density))
    }
    val at = onRing(frame, lamp)
    if (c.eink) {
        drawCircle(c.room, 12f * unit * density, at)
        drawCircle(c.text, 8.5f * unit * density, at)
    } else {
        drawCircle(light.copy(alpha = 0.07f * here), (27f + 7f * grip) * unit * density, at)
        drawCircle(light.copy(alpha = (0.2f + 0.08f * grip) * here), (16.5f + 6f * grip) * unit * density, at)
        drawCircle(light.copy(alpha = here), (7.6f + 1.4f * grip) * unit * density, at)
    }
    if (finished && !away) {
        if (!c.eink) drawCircle(light, 10.5f * unit * density, at)
        drawSign(Signs.CHECK, c.ink, at, 13f * unit * density, 3.4f)
    }
}
