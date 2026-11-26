package dev.orbit.reader.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.unit.dp

/** A plain back arrow, drawn here to avoid an icon library for one glyph. */
@Composable
fun BackArrow(color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier.size(22.dp)) {
        val stroke = size.width * 0.1f
        val middle = size.height / 2
        val tip = Offset(size.width * 0.14f, middle)
        drawLine(color, tip, Offset(size.width * 0.9f, middle), stroke, StrokeCap.Round)
        drawLine(color, tip, Offset(size.width * 0.46f, size.height * 0.18f), stroke, StrokeCap.Round)
        drawLine(color, tip, Offset(size.width * 0.46f, size.height * 0.82f), stroke, StrokeCap.Round)
    }
}
