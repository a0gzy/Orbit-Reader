package dev.orbit.reader.settings

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import dev.orbit.reader.library.Bow
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.between
import dev.orbit.reader.look.sayLetters
import kotlin.math.roundToInt

// The ground under the settings, with the same edge as in the library and under the page of a book. Everything of the settings stands or hangs
// in the sky over it, and what is longer than the window sinks behind it.

/** The edge of the ground: `foot` is where the window ends or the system covers it, and so `high` is the ground at both sides. */
internal fun landOf(width: Float, foot: Float, high: Float): Bow = Bow(0f, width, foot - high, (width * 0.027f).coerceIn(13f, 36f))

/** So much air a wide window can spare above both headings; `sky` is its height without what the system covers. The calm of a page begins there. */
internal fun airOf(sky: Float): Float = (sky - 736f).coerceIn(0f, 28f)

/** How high the ground is at both sides of a window. */
internal fun landHigh(room: Room, height: Float): Float = when {
    room != Room.Wide -> 62f
    height > 1000f -> 86f
    else -> 62f
}

private fun Path.ground(bow: Bow, density: Float, foot: Float) {
    edge(bow, density)
    lineTo(bow.right * density, foot)
    lineTo(bow.left * density, foot)
    close()
}

/** So flat a piece of a circle and a parabola are the same line. */
private fun Path.edge(bow: Bow, density: Float) {
    rewind()
    moveTo(bow.left * density, bow.low * density)
    quadraticTo((bow.left + bow.right) / 2 * density, (bow.low - bow.rise * 2) * density, bow.right * density, bow.low * density)
}

/** What a finger finds of the ground: nothing that sank behind it can be pressed. */
private class LandShape(private val bow: Bow) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Generic(Path().apply { ground(bow, density.density, size.height) })
}

/** The air between the last line of a part and the ground. */
internal val LAST_AIR = 20.dp

/**
 * What goes on below the edge of the ground fades just above it, as the last lines of a menu do: there is more to come. The air under the last line
 * is no more; at the end of the way, and on e-ink, everything stands clear. `sunk`: so much of the foot of this place lies under the ground, less
 * where a keyboard has lifted it; null where there is none. `above`: what goes up melts before it comes under the words that stay there.
 */
@Composable
internal fun Modifier.sinking(scroll: ScrollState, sunk: Dp?, above: Boolean = false): Modifier {
    val keys = WindowInsets.ime
    val look = LocalLook.current
    val high = 46.dp
    val thin = 16.dp
    /** How much of the fog is needed below and above, 0 to 1. */
    fun Density.fog(): Float = if (look.goal.eink || sunk == null) 0f else ((scroll.maxValue - scroll.value - LAST_AIR.toPx()) / high.toPx()).coerceIn(0f, 1f)
    fun Density.mist(): Float = if (look.goal.eink || !above) 0f else (scroll.value / thin.toPx()).coerceIn(0f, 1f)
    // The same modifiers all the time: a finger that scrolls to the end must not lose its hold.
    return graphicsLayer { compositingStrategy = if (fog() > 0f || mist() > 0f) CompositingStrategy.Offscreen else CompositingStrategy.Auto }.drawWithContent {
        drawContent()
        val fog = fog()
        if (fog > 0f && sunk != null) {
            val low = size.height - (sunk.toPx() - keys.getBottom(this)).coerceAtLeast(0f)
            val top = low - high.toPx()
            val down = Brush.verticalGradient(listOf(Color.Black, Color.Black.copy(alpha = 1f - fog)), top, low)
            drawRect(down, Offset(0f, top), Size(size.width, size.height - top), blendMode = BlendMode.DstIn)
        }
        val mist = mist()
        if (mist <= 0f) return@drawWithContent
        val up = Brush.verticalGradient(listOf(Color.Black.copy(alpha = 1f - mist), Color.Black), 0f, thin.toPx())
        drawRect(up, Offset.Zero, Size(size.width, thin.toPx()), blendMode = BlendMode.DstIn)
    }
}

/**
 * The ground over the foot of its place. `words` stand on it, `left` from its edge, above what the system covers (`foot`). `lamp` tells where the
 * lamp hangs, in pixels of this place: near it the edge of the ground is lit.
 */
@Composable
internal fun Land(bow: Bow, words: String?, left: Dp, foot: Dp, modifier: Modifier = Modifier, lamp: DrawScope.() -> Offset? = { null }) {
    val look = LocalLook.current
    val land = remember { Path() }
    val edge = remember { Path() }
    Box(modifier) {
        Spacer(Modifier.fillMaxSize().drawBehind {
            val c = look.now
            land.ground(bow, density, size.height)
            drawPath(land, Brush.verticalGradient(listOf(if (c.eink) c.room else c.landTop, if (c.eink) c.room else c.landLow), bow.top * density, size.height))
            edge.edge(bow, density)
            val line = Stroke(1.3f * density)
            if (c.eink) return@drawBehind drawPath(edge, c.text, style = line)
            val pale = c.line.copy(alpha = if (c.dark) 0.42f else 0.55f)
            val at = lamp()
            if (at == null) return@drawBehind drawPath(edge, pale, style = line)
            // The nearer the lamp comes to the ground, the further its light goes along the edge.
            val near = (1f - (bow.low * density - at.y) / (bow.low * density)).coerceIn(0f, 1f)
            val lit = c.soft.copy(alpha = between(0.42f, 0.95f, near))
            val x = at.x / size.width
            val far = between(0.16f, 0.5f, near)
            drawPath(edge, Brush.horizontalGradient(0f to lit, x.coerceIn(0.001f, 0.9f) to lit, (x + far).coerceAtMost(0.98f) to pale, 1f to pale), style = line)
        })
        Box(Modifier.fillMaxSize().clip(remember(bow) { LandShape(bow) }).pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } })
        if (words != null) Words(words, sayLetters(14.5f, FontWeight.Medium), Modifier.standing(bow, left, foot)) { quiet }
    }
}

/**
 * The ground as the end of a page on a phone: it goes with what scrolls, and where that is short it lies at the foot of the screen. What
 * `stands` on the horizon needs `above` over it and sinks behind it, what is `under` it lies on the ground; both are told the edge in dp of this place.
 */
@Composable
internal fun LandEnd(
    wide: Dp, side: Dp, foot: Dp, words: String?, above: Dp = 0.dp, under: (@Composable (Bow) -> Unit)? = null, stands: (@Composable BoxScope.(Bow) -> Unit)? = null,
) {
    val high = landHigh(Room.Phone, 0f)
    val bow = remember(wide, above) { landOf(wide.value, 0f, 0f).let { it.copy(low = above.value + it.rise) } }
    Box(Modifier.width(wide).height((bow.low + high).dp + foot)) {
        stands?.invoke(this, bow)
        Land(bow, words, side, foot, Modifier.fillMaxSize())
        under?.invoke(bow)
    }
}

/** On the ground: in the middle between its edge at this place and its foot. */
private fun Modifier.standing(bow: Bow, left: Dp, foot: Dp): Modifier = layout { measurable, constraints ->
    val x = left.roundToPx()
    val placed = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0, maxWidth = (constraints.maxWidth - x - 20.dp.roundToPx()).coerceAtLeast(0)))
    layout(constraints.maxWidth, constraints.maxHeight) {
        val middle = (bow.y((left + (placed.width / density / 2).dp).value).dp.toPx() + constraints.maxHeight - foot.toPx()) / 2
        placed.place(x, (middle - placed.height / 2f + 2.dp.toPx()).roundToInt())
    }
}
