package dev.orbit.reader.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Layer
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.sheet
import kotlin.math.roundToInt

/** Where a plate hangs from the horizon, in dp of the window: the hours under it give way. */
@Stable
internal class PlatePlace {
    var from by mutableFloatStateOf(0f)
    var to by mutableFloatStateOf(0f)
    fun covers(x: Float): Boolean = x > from - 24f && x < to + 24f
}

/** How far under the line a plate hangs. */
private const val DROP = 7f

/**
 * The answer of the horizon on a wide screen. Over the line stand the words of the open book, its orbit and its neighbours, so the plate hangs from it under the place that was
 * asked about: it covers nothing but the hours, which give way. It is a button itself, `act` is what a press on it does.
 */
@Composable
internal fun HorizonPlate(frame: Frame, answer: Answer, at: () -> Float, place: PlatePlace, light: () -> Float, act: () -> Unit) = Layer {
    val shape = RoundedCornerShape(16.dp)
    val bow = frame.horizon
    Box(Modifier.fillMaxSize()) {
        Row(
            Modifier
                .layout { measurable, constraints ->
                    val plate = measurable.measure(Constraints(maxWidth = (440 * density).toInt().coerceIn(0, constraints.maxWidth)))
                    layout(plate.width, plate.height) {
                        val wide = plate.width / density
                        val left = (at() - wide / 2).coerceAtMost(frame.width - frame.edges.right - frame.side - wide).coerceAtLeast(frame.edges.left + frame.side)
                        place.from = left
                        place.to = left + wide
                        // The line falls to both sides, and the plate has to hang under its lower end, too.
                        val top = maxOf(bow.y(left + 12f), bow.y(left + wide - 12f)) + DROP
                        plate.place((left * density).roundToInt(), (top * density).roundToInt())
                    }
                }
                .graphicsLayer { alpha = light() }
                .clickable(remember { MutableInteractionSource() }, null, onClick = act)
                .answers(answer, act)
                // A finger is thicker than the plate.
                .padding(bottom = 10.dp)
                .shadow(if (LocalLook.current.goal.eink) 0.dp else 10.dp, shape)
                .sheet(shape)
                .height(33.dp)
                .padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically
        ) { AnswerWords(answer, 13.5f, 16.5f) }
    }
}
