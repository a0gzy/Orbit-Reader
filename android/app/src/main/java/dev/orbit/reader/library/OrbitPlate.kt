package dev.orbit.reader.library

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Layer
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sheet
import dev.orbit.reader.look.soft
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import kotlin.math.roundToInt

/** How high over a finger its plate stands: a fingertip covers what is nearer. */
private const val OVER_FINGER = 46f

/**
 * A small sheet that tells about the place under a finger. It lies over everything, also over the bars, takes no touch, and goes with `at`, a point in dp of the window;
 * `placed` hears where it stands.
 */
@Composable
private fun SkyPlate(frame: Frame, wide: Float, light: () -> Float, at: () -> Pair<Float, Float>, placed: (Box) -> Unit, content: @Composable () -> Unit) = Layer {
    val shape = RoundedCornerShape(14.dp)
    Box(Modifier.fillMaxSize().clearAndSetSemantics { }) {
        Box(
            Modifier
                .layout { measurable, constraints ->
                    val plate = measurable.measure(Constraints(maxWidth = (wide * density).toInt().coerceIn(0, constraints.maxWidth)))
                    layout(plate.width, plate.height) {
                        // Only its place is asked for with every step of the finger.
                        val (x, y) = at()
                        val edge = 10f * density
                        val most = (frame.width - frame.edges.right) * density - edge - plate.width
                        val left = (x * density - plate.width / 2f).coerceAtMost(most).coerceAtLeast(frame.edges.left * density + edge)
                        val top = ((y - OVER_FINGER) * density - plate.height).coerceAtLeast((frame.edges.top + 4f) * density)
                        placed(Box(left / density, top / density, (left + plate.width) / density, (top + plate.height) / density))
                        plate.place(left.roundToInt(), top.roundToInt())
                    }
                }
                .graphicsLayer { alpha = light() }
                .shadow(if (LocalLook.current.goal.eink) 0.dp else 14.dp, shape)
                .sheet(shape)
                .padding(horizontal = 14.dp, vertical = 8.dp)
        ) { content() }
    }
}

/** The chapter under a finger on the ring: its number, its name, where it lies and how long it takes. */
@Composable
internal fun OrbitPlate(frame: Frame, state: SkyState, path: OrbitPath) {
    val seen by remember { derivedStateOf { state.finger.rise > 0f } }
    if (!seen) return
    // A little later than the chapters rise: a finger that only crosses the ring shall not make it flash.
    val wide = if (frame.scene == Scene.Phone) 270f else 320f
    SkyPlate(frame, wide, { soft(state.finger.rise, 0.35f, 1f) }, { frame.onOrbit(state.finger.share) }, { state.finger.plate = it }) {
        val chapter by remember(path) { derivedStateOf { path.chapterAt(state.finger.share) } }
        val percent by remember(path) { derivedStateOf { path.percent(if (state.finger.leads) state.finger.share else path.start(path.chapterAt(state.finger.share))) } }
        val (number, name) = path.names[chapter.coerceIn(path.names.indices)]
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (number.isNotEmpty()) {
                Words(number, figureLetters(27f), maxLines = 1, softWrap = false) { title }
                Spacer(Modifier.width(12.dp))
            }
            Column(Modifier.widthIn(min = 90.dp)) {
                Words(name.ifEmpty { t("app.library.sky.chapter", "n" to number) }, titleLetters(17f), maxLines = 1)
                val takes = t("app.library.sky.chapter.takes", "percent" to t("ui.percent", "n" to percent), "time" to span(path.minutes(chapter)))
                Words(takes, sayLetters(13f, FontWeight.SemiBold), maxLines = 1) { quiet }
            }
        }
    }
}
