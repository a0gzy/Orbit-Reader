package dev.orbit.reader.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// Small line icons of the reader, drawn in code like BackArrow.

@Composable
private fun Glyph(modifier: Modifier, size: Dp, draw: DrawScope.(Float) -> Unit) {
    Canvas(modifier.size(size)) { draw(this.size.width * 0.09f) }
}

/** Contents: three lines with dots. */
@Composable
fun ListGlyph(color: Color, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Glyph(modifier, size) { stroke ->
        for (row in 0..2) {
            val y = this.size.height * (0.25f + row * 0.25f)
            drawCircle(color, stroke * 0.75f, Offset(this.size.width * 0.14f, y))
            drawLine(
                color, Offset(this.size.width * 0.32f, y), Offset(this.size.width * 0.9f, y),
                stroke, StrokeCap.Round
            )
        }
    }

/** Day and night: a circle, half filled. */
@Composable
fun DayNightGlyph(color: Color, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Glyph(modifier, size) { stroke ->
        val radius = this.size.width * 0.38f
        drawCircle(color, radius, center, style = Stroke(stroke))
        drawArc(
            color, -45f, 180f, useCenter = true,
            topLeft = Offset(center.x - radius, center.y - radius),
            size = Size(radius * 2, radius * 2)
        )
    }

/** A bookmark ribbon, outlined or filled. */
@Composable
fun BookmarkGlyph(color: Color, filled: Boolean, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Glyph(modifier, size) { stroke ->
        val w = this.size.width
        val h = this.size.height
        val path = Path().apply {
            moveTo(w * 0.24f, h * 0.12f)
            lineTo(w * 0.76f, h * 0.12f)
            lineTo(w * 0.76f, h * 0.88f)
            lineTo(w * 0.5f, h * 0.66f)
            lineTo(w * 0.24f, h * 0.88f)
            close()
        }
        if (filled) drawPath(path, color)
        drawPath(path, color, style = Stroke(stroke, join = StrokeJoin.Round))
    }

/** A picture: frame, sun and a hill. */
@Composable
fun PictureGlyph(color: Color, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Glyph(modifier, size) { stroke ->
        val w = this.size.width
        val h = this.size.height
        drawRoundRect(
            color, Offset(w * 0.1f, h * 0.18f), Size(w * 0.8f, h * 0.64f),
            CornerRadius(stroke), style = Stroke(stroke)
        )
        drawCircle(color, w * 0.07f, Offset(w * 0.68f, h * 0.36f))
        val hill = Path().apply {
            moveTo(w * 0.16f, h * 0.76f)
            lineTo(w * 0.4f, h * 0.46f)
            lineTo(w * 0.58f, h * 0.66f)
            lineTo(w * 0.68f, h * 0.56f)
            lineTo(w * 0.84f, h * 0.76f)
            close()
        }
        drawPath(hill, color)
    }

/** A chevron pointing left (-1) or right (+1). */
@Composable
fun ChevronGlyph(color: Color, direction: Int, modifier: Modifier = Modifier, size: Dp = 20.dp) =
    Glyph(modifier, size) { stroke ->
        val w = this.size.width
        val h = this.size.height
        val tip = if (direction < 0) w * 0.34f else w * 0.66f
        val back = if (direction < 0) w * 0.62f else w * 0.38f
        drawLine(color, Offset(back, h * 0.2f), Offset(tip, h * 0.5f), stroke, StrokeCap.Round)
        drawLine(color, Offset(tip, h * 0.5f), Offset(back, h * 0.8f), stroke, StrokeCap.Round)
    }

/** A cross, for removing an item. */
@Composable
fun CrossGlyph(color: Color, modifier: Modifier = Modifier, size: Dp = 18.dp) =
    Glyph(modifier, size) { stroke ->
        val w = this.size.width
        drawLine(color, Offset(w * 0.22f, w * 0.22f), Offset(w * 0.78f, w * 0.78f), stroke, StrokeCap.Round)
        drawLine(color, Offset(w * 0.78f, w * 0.22f), Offset(w * 0.22f, w * 0.78f), stroke, StrokeCap.Round)
    }

/** Order of a list: arrows up and down. */
@Composable
fun SortGlyph(color: Color, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Glyph(modifier, size) { stroke ->
        val w = this.size.width
        val h = this.size.height
        val up = w * 0.34f
        val down = w * 0.66f
        drawLine(color, Offset(up, h * 0.82f), Offset(up, h * 0.18f), stroke, StrokeCap.Round)
        drawLine(color, Offset(up, h * 0.18f), Offset(up - w * 0.14f, h * 0.34f), stroke, StrokeCap.Round)
        drawLine(color, Offset(up, h * 0.18f), Offset(up + w * 0.14f, h * 0.34f), stroke, StrokeCap.Round)
        drawLine(color, Offset(down, h * 0.18f), Offset(down, h * 0.82f), stroke, StrokeCap.Round)
        drawLine(color, Offset(down, h * 0.82f), Offset(down - w * 0.14f, h * 0.66f), stroke, StrokeCap.Round)
        drawLine(color, Offset(down, h * 0.82f), Offset(down + w * 0.14f, h * 0.66f), stroke, StrokeCap.Round)
    }

/** A magnifying glass, for search. */
@Composable
fun SearchGlyph(color: Color, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Glyph(modifier, size) { stroke ->
        val w = this.size.width
        drawCircle(color, w * 0.28f, Offset(w * 0.42f, w * 0.42f), style = Stroke(stroke))
        drawLine(color, Offset(w * 0.63f, w * 0.63f), Offset(w * 0.88f, w * 0.88f), stroke * 1.2f, StrokeCap.Round)
    }
