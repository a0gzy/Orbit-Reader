package dev.orbit.reader.settings

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import dev.orbit.reader.look.Night
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

// Circles with a lamp on them: the dial of the goal, the exchange with Dropbox, the sign of the program. Small sisters of the orbit in the
// library. Shares are parts of the whole turn, from the top with the clock.

internal fun onCircle(middle: Offset, radius: Float, share: Float): Offset {
    val angle = ((share - 0.25f) * 2 * PI).toFloat()
    return Offset(middle.x + radius * cos(angle), middle.y + radius * sin(angle))
}

/** A piece of a circle, round at its ends. */
internal fun DrawScope.drawRing(colour: Color, middle: Offset, radius: Float, from: Float, to: Float, line: Float) {
    if (to <= from) return
    val corner = Offset(middle.x - radius, middle.y - radius)
    drawArc(colour, from * 360 - 90, (to - from) * 360, false, corner, Size(radius * 2, radius * 2), style = Stroke(line, cap = StrokeCap.Round))
}

/** The light in the air around a disc: gone `reach` beyond its edge, and only at night. */
internal fun DrawScope.drawAura(c: Night, middle: Offset, radius: Float, reach: Float, strength: Float = 0.5f) {
    if (c.eink || !c.dark) return
    val far = radius + reach
    val stops = arrayOf(0f to c.glow.copy(alpha = strength), radius / far to c.glow.copy(alpha = strength * 0.68f), 1f to c.glow.copy(alpha = 0f))
    drawCircle(Brush.radialGradient(*stops, center = middle, radius = far), far, middle)
}

/** The disc that hangs in the light; on e-ink only its edge is seen, and that is drawn by whoever has an orbit. */
internal fun DrawScope.drawMoon(c: Night, middle: Offset, radius: Float, strength: Float = 1f) {
    if (!c.eink) drawCircle(Brush.verticalGradient(listOf(c.moonTop, c.moonLow), middle.y - radius, middle.y + radius), radius, middle, alpha = strength)
}

/** The lamp as it hangs on the orbit of a book. `dp` is the size of one dp here, `held` is 1 under a finger. */
internal fun DrawScope.drawLampAt(at: Offset, held: Float, dp: Float, c: Night) {
    if (c.eink) {
        drawCircle(c.room, 12 * dp, at)
        drawCircle(c.text, 8.5f * dp, at)
        return
    }
    drawCircle(c.lamp.copy(alpha = 0.08f), (24f + 5f * held) * dp, at)
    drawCircle(c.lamp.copy(alpha = 0.2f + 0.08f * held), (15.5f + 4f * held) * dp, at)
    drawCircle(c.lamp, (7.5f + held) * dp, at)
}
