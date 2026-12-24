package dev.orbit.reader.look

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// Buttons and grounds all screens are made of. Colours are asked for while drawing, see Look.now.

/** What a finger can press is never smaller than this. */
val TOUCH = 48.dp

/** A ground in a colour of the light; on e-ink it is paper with a black edge, because pale fields vanish there. */
@Composable
fun Modifier.ground(shape: Shape, edge: Boolean = false, colour: Night.() -> Color): Modifier {
    val look = LocalLook.current
    return this.drawBehind {
        val c = look.now
        val outline = shape.createOutline(size, layoutDirection, this)
        drawOutline(outline, c.colour())
        if (c.eink || edge) drawOutline(outline, if (c.eink) c.text else c.quiet.copy(alpha = 0.18f), style = androidx.compose.ui.graphics.drawscope.Stroke(1.dp.toPx()))
    }
}

private fun DrawScope.drawOutline(outline: androidx.compose.ui.graphics.Outline, colour: Color, style: androidx.compose.ui.graphics.drawscope.DrawStyle = androidx.compose.ui.graphics.drawscope.Fill) = when (outline) {
    is androidx.compose.ui.graphics.Outline.Rectangle -> drawRect(colour, outline.rect.topLeft, outline.rect.size, style = style)
    is androidx.compose.ui.graphics.Outline.Rounded -> outline.roundRect.let { r ->
        if (r.topLeftCornerRadius == r.bottomRightCornerRadius && r.topLeftCornerRadius == r.topRightCornerRadius)
            drawRoundRect(colour, Offset(r.left, r.top), androidx.compose.ui.geometry.Size(r.width, r.height), CornerRadius(r.topLeftCornerRadius.x), style = style)
        else drawPath(androidx.compose.ui.graphics.Path().apply { addRoundRect(r) }, colour, style = style)
    }
    is androidx.compose.ui.graphics.Outline.Generic -> drawPath(outline.path, colour, style = style)
}

/** The one button of a page that is a lamp itself. */
@Composable
fun LampButton(words: String, modifier: Modifier = Modifier, sign: String? = null, high: Dp = 54.dp, enabled: Boolean = true, large: Boolean = true, action: () -> Unit) {
    val shape = RoundedCornerShape(high / 2)
    Row(
        modifier
            .alpha(if (enabled) 1f else 0.45f)
            .defaultMinSize(minHeight = high)
            .ground(shape) { lamp }
            .clip(shape)
            .clickable(enabled, role = Role.Button, onClick = action)
            .padding(horizontal = high * 0.5f),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically
    ) {
        Words(words, sayLetters(if (large) 18f else 15.5f, FontWeight.Bold), maxLines = 1, softWrap = false) { ink }
        if (sign != null) {
            Spacer(Modifier.width(10.dp))
            Sign(sign, size = if (large) 22.dp else 18.dp, line = 2.5f) { ink }
        }
    }
}

/** A button with words on a quiet ground. `sign` stands before them. */
@Composable
fun SoftButton(words: String, modifier: Modifier = Modifier, sign: String? = null, high: Dp = 44.dp, enabled: Boolean = true, action: () -> Unit) {
    val shape = RoundedCornerShape(high / 2)
    Row(
        modifier
            .alpha(if (enabled) 1f else 0.45f)
            .defaultMinSize(minHeight = high)
            .ground(shape) { if (eink) room else quiet.copy(alpha = 0.15f) }
            .clip(shape)
            .clickable(enabled, role = Role.Button, onClick = action)
            .padding(horizontal = high * 0.4f),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically
    ) {
        if (sign != null) {
            Sign(sign, size = 19.dp) { text }
            Spacer(Modifier.width(8.dp))
        }
        Words(words, sayLetters(15.5f), maxLines = 1, softWrap = false)
    }
}

/** Words that lead somewhere, without a ground of their own. */
@Composable
fun PlainButton(words: String, modifier: Modifier = Modifier, sign: String? = null, colour: Night.() -> Color = { text }, action: () -> Unit) {
    val shape = RoundedCornerShape(22.dp)
    Row(
        modifier.defaultMinSize(minHeight = TOUCH).clip(shape).clickable(role = Role.Button, onClick = action).padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically
    ) {
        if (sign != null) {
            Sign(sign, size = 19.dp, colour = colour)
            Spacer(Modifier.width(8.dp))
        }
        Words(words, sayLetters(15.5f), maxLines = 1, softWrap = false, colour = colour)
    }
}

/** A round button with a sign; `label` says what it does. */
@Composable
fun RoundButton(sign: String, label: String, modifier: Modifier = Modifier, size: Dp = TOUCH, signSize: Dp = 23.dp, on: Boolean = false, filled: Boolean = false, action: () -> Unit) {
    Box(
        modifier
            .size(size)
            .then(if (on) Modifier.ground(CircleShape) { if (eink) room else well } else Modifier)
            .clip(CircleShape)
            .clickable(onClickLabel = label, role = Role.Button, onClick = action)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center
    ) { Sign(sign, size = signSize, filled = filled) { if (on) text else quiet } }
}

/** One of several things that can be chosen, or a filter: a ground when it is on, its sign before it and how many there are behind it. */
@Composable
fun Choice(
    words: String, on: Boolean, modifier: Modifier = Modifier, count: Int? = null, high: Dp = 40.dp, role: Role = Role.RadioButton,
    sign: (@Composable () -> Unit)? = null, action: () -> Unit,
) {
    val shape = RoundedCornerShape(high / 2)
    Row(
        modifier
            .height(high)
            .then(if (on) Modifier.ground(shape) { if (eink) room else well } else Modifier)
            .clip(shape)
            .clickable(role = role, onClick = action)
            .semantics { selected = on; if (count != null) stateDescription = "$count" }
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (sign != null) {
            sign()
            Spacer(Modifier.width(7.dp))
        }
        Words(words, sayLetters(15f), maxLines = 1, softWrap = false) { if (on) text else quiet }
        if (count != null) {
            Spacer(Modifier.width(7.dp))
            Words("$count", figureLetters(19f), maxLines = 1, softWrap = false) { if (on) text else quiet }
        }
    }
}

/** A few choices side by side in one strip; the chosen one has a ground. */
@Composable
fun Strip(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {
    val shape = RoundedCornerShape(24.dp)
    Row(modifier.ground(shape) { if (eink) room else floor }.padding(4.dp), verticalAlignment = Alignment.CenterVertically, content = content)
}

/** A sheet above the page: a dialog, a list, a plate with words. */
@Composable
fun Modifier.sheet(shape: Shape = RoundedCornerShape(18.dp), colour: Night.() -> Color = { shelf }): Modifier = this.ground(shape, edge = true, colour).clip(shape)

/** Where a book hangs or a sheet lies, there is something under it. */
@Composable
fun Modifier.edged(shape: Shape, colour: Night.() -> Color = { quiet.copy(alpha = 0.18f) }): Modifier = this.border(1.dp, LocalLook.current.goal.let { if (it.eink) it.text else it.colour() }, shape)

/**
 * Light without an edge around a place, as a lamp has it in the night air: `from` is the size of the lamp, `far` how far its light
 * goes. Dithered, or so soft a light would show its steps as rings.
 */
class Halo {
    private val paint = android.graphics.Paint().apply { isDither = true }
    private var key = 0L
    private var made: Triple<Offset, Float, Float>? = null

    fun DrawScope.draw(at: Offset, from: Float, far: Float, light: Color) {
        if (light.alpha <= 0.004f) return
        val wanted = Triple(at, from, far)
        val colour = light.toArgb()
        if (made != wanted || key != colour.toLong()) {
            made = wanted
            key = colour.toLong()
            val radius = from + far
            val start = (from / radius).coerceIn(0f, 0.95f)
            val steps = 8
            val stops = FloatArray(steps + 2) { if (it == 0) 0f else start + (1f - start) * (it - 1) / steps }
            val colours = IntArray(steps + 2) {
                val t = if (it == 0) 0f else (it - 1) / steps.toFloat()
                // Falls as light does: quickly near the lamp and slowly far from it.
                light.copy(alpha = light.alpha * (1f - t).let { rest -> rest * rest * (3f - 2f * rest) * rest }).toArgb()
            }
            paint.shader = android.graphics.RadialGradient(at.x, at.y, radius, colours, stops, android.graphics.Shader.TileMode.CLAMP)
        }
        drawIntoCanvas { it.nativeCanvas.drawCircle(at.x, at.y, from + far, paint) }
    }
}

@Composable
fun rememberHalo(): Halo = remember { Halo() }

/** The sky of a page without a horizon: dark above, a little light below. */
@Composable
fun Modifier.sky(): Modifier {
    val look = LocalLook.current
    return this.drawBehind { drawRect(Brush.verticalGradient(listOf(look.now.skyTop, look.now.skyLow))) }
}
