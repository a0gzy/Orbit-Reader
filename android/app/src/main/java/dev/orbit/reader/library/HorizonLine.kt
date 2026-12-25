package dev.orbit.reader.library

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.t

// The edge of the ground. It is today: the hours from midnight to midnight, what was read as pieces of light in the colours of the books, a
// lamp for now. The ground under it carries the shelf, and rises over the sky when all books are shown.

/** How far the ground has risen, in dp: at the end its edge has left the window at the top, together with the hours that hang down from it. */
internal fun SkyState.risenBy(frame: Frame): Float = risen * (frame.horizon.low + 30f)

/** The curve of the edge from its left end to `to`. Such a flat piece of a circle and a parabola are the same line. */
private fun Path.along(bow: Bow, density: Float, to: Float = bow.right) {
    val half = (bow.right - bow.left) / 2
    val middle = (to - bow.left) / 2
    val end = (to - bow.left - half) / half
    moveTo(bow.left * density, bow.low * density)
    // The control point of a parabola lies where the tangents of both ends meet.
    quadraticTo((bow.left + middle) * density, (bow.low - 2 * bow.rise * middle / half) * density, to * density, (bow.low - bow.rise + bow.rise * end * end) * density)
}

/** On a phone that lies the shelf stands on a ground of its own beside the sky. Its edge is a piece of such a circle too, only upright: here it is at this height. */
internal fun Frame.beside(y: Float): Float = (y / height).coerceIn(0f, 1f).let { shelf.left + 13f - 48f * it * (1f - it) }

private fun Path.beside(frame: Frame, density: Float) {
    moveTo(frame.beside(0f) * density, 0f)
    quadraticTo((frame.shelf.left - 11f) * density, frame.height / 2 * density, frame.beside(frame.height) * density, frame.height * density)
}

/** Where the horizon ends: at the side of the window, or under the edge of the ground beside it. */
private val Frame.farEnd: Float get() = if (scene == Scene.Low) beside(horizon.low) else horizon.right

/** A piece of the edge. */
private fun Path.along(bow: Bow, from: Float, to: Float, density: Float) {
    moveTo(from * density, bow.y(from) * density)
    val steps = ((to - from) / 12f).toInt() + 1
    for (step in 1..steps) (from + (to - from) * step / steps).let { lineTo(it * density, bow.y(it) * density) }
}

/** The ground, with the light on it that falls from the open book. */
@Composable
internal fun HorizonLand(frame: Frame, state: SkyState) {
    val look = LocalLook.current
    val beam = remember { Path() }
    val land = remember { Path() }
    val upright = remember { Path() }
    Spacer(Modifier.fillMaxSize().graphicsLayer().drawBehind {
        val c = look.now
        val up = state.risenBy(frame) * density
        val low = frame.scene == Scene.Low
        land.rewind()
        land.along(frame.horizon, density, frame.farEnd)
        land.lineTo(size.width, frame.horizon.low * density)
        land.lineTo(size.width, size.height + up)
        land.lineTo(0f, size.height + up)
        land.close()
        val top = frame.horizon.top * density
        val colours = listOf(if (c.eink) c.room else c.landTop, if (c.eink) c.room else c.landLow)
        val ground = Brush.verticalGradient(colours, if (low) 0f else top, size.height + up)
        translate(top = -up) { drawPath(land, ground) }
        if (low) {
            upright.rewind()
            upright.beside(frame, density)
            // Over the horizon the edge is lit from the side of the lamp; under it both grounds are one.
            val end = frame.horizon.low * density
            val (none, most, last) = Triple(c.soft.copy(alpha = 0f), c.soft.copy(alpha = 0.5f), c.line.copy(alpha = 0.25f))
            val light = if (c.eink) null else Brush.verticalGradient(0.05f to none, 0.5f to most, 1f to last, startY = 0f, endY = end)
            upright.lineTo(size.width, size.height)
            upright.lineTo(size.width, 0f)
            upright.close()
            // It does not rise with the other one, but its colours do: no edge shall be seen between them.
            drawPath(upright, Brush.verticalGradient(colours, -up, size.height))
            upright.rewind()
            upright.beside(frame, density)
            clipRect(bottom = end) {
                val line = Stroke(1.2f * density)
                if (light == null) drawPath(upright, c.text, state.sunk, line) else drawPath(upright, light, state.sunk, line)
            }
        }
        if (state.risen < 0.02f) drawBeam(frame, state, c, beam, onGround = true)
    })
}

/** The line itself with the day on it. `told`: what a finger has asked about, `lit` how far that is lit, `gives` how far an hour at this place gives way to the answer. */
@Composable
internal fun HorizonEdge(frame: Frame, today: Today, hour: () -> Float, state: SkyState, told: () -> Mark?, lit: () -> Float, gives: (Float) -> Float) {
    val look = LocalLook.current
    val tints = LocalTints.current
    val bow = frame.horizon
    val whole = remember(frame) { Path() }
    val piece = remember { Path() }
    val measurer = rememberTextMeasurer(4)
    val open = state.round.sky?.book?.id
    Spacer(Modifier.fillMaxSize().graphicsLayer { translationY = -state.risenBy(frame) * density; alpha = 0.3f + 0.7f * state.dawned(0.1f, 0.7f) }.drawBehind {
        val c = look.now
        whole.rewind()
        whole.along(bow, density, frame.farEnd)
        val line = 1.4f * density
        if (c.eink) drawPath(whole, c.text, style = Stroke(line))
        else {
            // It is brightest under the lamp.
            val dark = c.line.copy(alpha = 0.25f)
            val at = ((frame.x - bow.left) / (bow.right - bow.left)).coerceIn(0.05f, 0.95f)
            val light = Brush.horizontalGradient(0f to dark, at to c.soft.copy(alpha = 0.8f), 1f to dark, startX = bow.left * density, endX = bow.right * density)
            drawPath(whole, light, style = Stroke(line))
        }
        for (h in 1..23) {
            val x = bow.x(h.toFloat())
            val y = bow.y(x)
            drawLine(c.faint(0.6f), Offset(x * density, (y + 1f) * density), Offset(x * density, (y + if (h % 6 == 0) 9f else 5f) * density), density)
        }
        for (h in 6..18 step 6) {
            // On a phone that lies today stands under noon.
            if (h == 12 && frame.scene == Scene.Low) continue
            val x = bow.x(h.toFloat())
            val words = measurer.measure("$h:00", hourLetters(), maxLines = 1)
            drawText(words, c.quiet, Offset(x * density - words.size.width / 2f, (bow.y(x) + 9f) * density), alpha = (if (c.dark && !c.eink) 0.85f else 1f) * (1f - gives(x)))
        }
        val asked = told()
        for (one in today.pieces) {
            val (from, to) = bow.span(one)
            val light = if (asked == one.mark) lit() else 0f
            piece.rewind()
            piece.along(bow, from, to, density)
            val colour = if (one.book == open) c.lamp else tints.of(one.book).night.let { if (c.dark) it.bar(0) else it.bar(2) }
            drawPath(piece, if (c.eink) c.text else mix(colour, c.title, light * 0.4f), style = Stroke((PIECE + 3f * light) * density))
        }
        val x = bow.now(hour())
        lampOf(c, Offset(x * density, bow.y(x) * density), frame.nowSize, if (asked == NOW) lit() else 0f)
    })
}

/** The lamp of now and its light, as radii. On phones it goes along close under the words about today and the lamp button, so there it is smaller. */
private val Frame.nowSize: Pair<Float, Float>
    get() = when (scene) {
        Scene.Wide -> 6f to 13f
        Scene.Tall -> 6f to 11.5f
        Scene.Low -> 5f to 9f
        Scene.Phone -> if (small) 4.5f to 7.5f else 5.5f to 10f
    }

/** A small sister of the lamp on the orbit. */
private fun DrawScope.lampOf(c: Night, at: Offset, size: Pair<Float, Float>, lit: Float) {
    val (lamp, light) = size
    if (c.eink) drawCircle(c.room, (lamp + 3f) * density, at)
    else drawCircle(c.lamp.copy(alpha = 0.2f + 0.1f * lit), light * (1f + 0.23f * lit) * density, at)
    drawCircle(c.lamp, lamp * density, at)
}

/** The day for those who hear the page: everything on the line in words, and for every book on it the way that a finger has. */
@Composable
internal fun HorizonSaid(frame: Frame, today: Today, hour: () -> Float, open: String?, find: (String) -> Book?, lift: (Book) -> Unit) {
    val bow = frame.horizon
    Spacer(
        Modifier.absoluteOffset(bow.left.dp, (bow.top - 6f).dp).size((bow.right - bow.left).dp, (bow.rise + 30f).dp).semantics {
            contentDescription = dayInWords(today, hour()) { find(it)?.name }
            val books = today.pieces.map { it.book }.distinct().filter { it != open }.mapNotNull(find)
            customActions = books.map { book -> CustomAccessibilityAction(t("app.library.sky.show.book.spoken", "title" to book.name)) { lift(book); true } }
        }
    )
}
