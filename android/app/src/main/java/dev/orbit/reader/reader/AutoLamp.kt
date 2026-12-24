package dev.orbit.reader.reader

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp

// The lamp of automatic reading: it goes along under the line that is read now, at the speed that is set, as the one in the settings does.

/** A line with words in it, in pixels: where it begins and ends, the height at which the lamp runs under it, and how many letters it has. */
class LampLine(val left: Float, val right: Float, val foot: Float, val letters: Int)

/** Where the lamp is, in pixels: it has come from `left` to `x` under a line of this column. */
data class LampSpot(val left: Float, val x: Float, val y: Float, val column: Int = 0)

/** The part `share` of a line, 0 to 1. */
internal fun LampLine.at(share: Float, column: Int = 0) = LampSpot(left, left + (right - left) * share.coerceIn(0f, 1f), foot, column)

/** The way of the lamp over a screen: the lines of its columns one after the other. Letters count, so that it runs evenly whatever the words are. */
internal class LampWay(columns: List<List<LampLine>>) {
    private val lines = columns.flatMapIndexed { column, lines -> lines.map { column to it } }
    /** Letters before every line, and behind the last one all of them. */
    private val before = IntArray(lines.size + 1).also { for (n in lines.indices) it[n + 1] = it[n] + lines[n].second.letters }

    /** Where it is when so much of the screen is read, 0 to 1; null where there is not a single word. */
    fun at(share: Float): LampSpot? {
        if (lines.isEmpty()) return null
        val read = share.coerceIn(0f, 1f) * before.last()
        val n = lines.indices.firstOrNull { read < before[it + 1] } ?: lines.lastIndex
        val (column, line) = lines[n]
        return line.at((read - before[n]) / line.letters.coerceAtLeast(1), column)
    }
}

/** Lies over the page. Where the lamp is, is asked only while drawing, and nothing but the lamp is drawn anew for it. */
@Composable
internal fun AutoLamp(colour: Color, modifier: Modifier = Modifier, spot: DrawScope.() -> LampSpot?) =
    Spacer(modifier.fillMaxSize().graphicsLayer().drawBehind {
        val (left, x, y) = spot() ?: return@drawBehind
        val at = Offset(x, y)
        drawLine(colour.copy(alpha = 0.5f), Offset(left, y), at, 1.6.dp.toPx(), StrokeCap.Round)
        drawCircle(colour.copy(alpha = 0.1f), 11.dp.toPx(), at)
        drawCircle(colour.copy(alpha = 0.22f), 7.dp.toPx(), at)
        drawCircle(colour, 3.6.dp.toPx(), at)
    })
