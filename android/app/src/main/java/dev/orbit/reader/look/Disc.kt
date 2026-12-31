package dev.orbit.reader.look

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke

/** Use the same moon behind the book and in the theme previews. Satellites keep their own contrast. */
internal fun DrawScope.drawDisc(c: Night, middle: Offset, r: Float, flare: Float = 0f) {
    val top = mix(mix(c.moonTop, c.rim, 0.3f * flare), Color.White, c.lunar)
    val low = mix(mix(c.moonLow, c.core, 0.45f * flare), mix(Color.White, c.rim, 0.39f), c.lunar)
    drawCircle(Brush.verticalGradient(listOf(top, low), middle.y - r, middle.y + r), r, middle)
    if (c.lunar <= 0f) return
    fun crater(x: Float, y: Float, radius: Float) {
        val at = middle + Offset(x * r, y * r)
        drawCircle(Color.White, radius * r, at + Offset(0f, radius * r * 0.12f), alpha = 0.48f * c.lunar)
        drawCircle(c.rim, radius * r, at, alpha = 0.18f * c.lunar)
    }
    crater(-0.63f, -0.32f, 0.15f)
    crater(-0.46f, -0.57f, 0.065f)
    crater(-0.76f, 0.09f, 0.05f)
    crater(0.61f, 0.39f, 0.12f)
    crater(0.72f, 0.17f, 0.055f)
    crater(0.39f, 0.68f, 0.045f)
    drawCircle(c.rim, r, middle, alpha = 0.65f * c.lunar, style = Stroke(1.5f * density))
}
