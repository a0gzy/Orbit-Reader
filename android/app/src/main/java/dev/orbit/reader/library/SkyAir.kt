package dev.orbit.reader.library

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import dev.orbit.reader.look.Both
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.rememberHalo

// The light of the open book: in the air around it, and as a beam that falls onto the place it left on the shelf.

/** How far the first moment is for something that comes between these two shares of it, 0 to 1. */
internal fun SkyState.dawned(from: Float, to: Float): Float = if (dawn >= 1f) 1f else Both.transform(((dawn - from) / (to - from)).coerceIn(0f, 1f))

/** What is left of the sky while the ground rises over it: it goes before the ground has come. */
internal val SkyState.sunk: Float get() = (1f - risen * 1.8f).coerceIn(0f, 1f)

/** The night over the horizon and the light in it. */
@Composable
internal fun SkyAir(frame: Frame, state: SkyState) {
    val look = LocalLook.current
    val wide = rememberHalo()
    val close = rememberHalo()
    val beam = remember { Path() }
    Spacer(Modifier.fillMaxSize().graphicsLayer().drawBehind {
        val c = look.now
        drawRect(Brush.verticalGradient(listOf(c.skyTop, c.skyLow), 0f, frame.horizon.low * density))
        if (c.eink) return@drawBehind
        val light = state.dawned(0f, 0.6f) * state.sunk * (1f + 0.5f * state.round.flare)
        val middle = Offset(frame.x * density, frame.y * density)
        val r = frame.r * density
        // By day a lamp lights nothing: only a breath of its warmth is left beside the disc.
        if (c.dark) with(wide) { draw(middle, r * 0.9f, r * 2.1f, c.glow.copy(alpha = 0.2f * light)) }
        with(close) { draw(middle, r * 0.97f, r * if (c.dark) 0.6f else 0.4f, c.glow.copy(alpha = light * if (c.dark) 0.25f else 0.13f)) }
        drawBeam(frame, state, c, beam, onGround = false)
    })
}

/** Half of the width of the beam on the floor, and its light: a wide plane and a brighter one in it. */
private val PLANES = listOf(0.62f to 0.34f, 0.3f to 0.3f)

/** The planes of light meet in the lamp and fade towards the floor. In the sky they are drawn down to the ground, on it from its edge on. */
internal fun DrawScope.drawBeam(frame: Frame, state: SkyState, c: Night, path: Path, onGround: Boolean) {
    if (frame.scene != Scene.Wide || c.eink) return
    val to = state.gap() ?: return
    val strength = state.dawned(0.5f, 1f) * state.sunk * (if (c.dark) 1f else 0.3f) * (0.55f + 0.45f * state.coverShown) * (1f + 0.4f * state.round.flare)
    if (strength <= 0.01f) return
    val ends = frame.floor - frame.y
    for ((half, light) in PLANES) {
        fun x(side: Float, y: Float) = frame.x + (to + side * half * frame.r - frame.x) * (y - frame.y) / ends
        fun alpha(y: Float) = (light * strength * (1f - ((y - frame.y) / ends).coerceIn(0f, 1f))).coerceIn(0f, 1f)
        // Where an edge of the plane goes through the edge of the ground.
        fun meets(side: Float): Float {
            var y = frame.horizon.top
            repeat(4) { y = frame.horizon.y(x(side, y)) }
            return y
        }
        val top = if (onGround) minOf(meets(-1f), meets(1f)) else frame.y
        val low = if (onGround) frame.floor else frame.horizon.low
        path.rewind()
        if (onGround) {
            val (a, b) = meets(-1f) to meets(1f)
            path.moveTo(x(-1f, a) * density, a * density)
            for (step in 1..8) {
                val at = x(-1f, a) + (x(1f, b) - x(-1f, a)) * step / 8f
                path.lineTo(at * density, frame.horizon.y(at) * density)
            }
        } else {
            path.moveTo(x(-1f, top) * density, top * density)
            path.lineTo(x(1f, top) * density, top * density)
        }
        path.lineTo(x(1f, low) * density, low * density)
        path.lineTo(x(-1f, low) * density, low * density)
        path.close()
        drawPath(path, Brush.verticalGradient(listOf(c.glow.copy(alpha = alpha(top)), c.glow.copy(alpha = alpha(low))), top * density, low * density))
    }
}
