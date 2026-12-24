package dev.orbit.reader.library

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import kotlin.math.roundToInt

/** Words beside the neighbours: the old ones go before the new ones come, and who stays where it is keeps its light. */
@Composable
internal fun Besides(frame: Frame, state: SkyState) {
    val round = state.round
    val now = round.sky ?: return
    val old = round.last
    for (side in 0..1) {
        val book = if (side == 0) now.before else now.after
        val was = if (side == 0) old?.before else old?.after
        val under = if (side == 0) Under.Before else Under.After
        val stays = was != null && was.id == book?.id
        // For those who hear the page the cover says it already.
        if (was != null && !stays) key("old", was.id, side) {
            Box(Modifier.clearAndSetSemantics { }) { SkyBeside(was, side, frame, { 0f }) { round.besidesOfLast * state.sunk } }
        }
        if (book != null) key(book.id, side) {
            Box(Modifier.clearAndSetSemantics { }) {
                SkyBeside(book, side, frame, { if (state.pressed == under) state.press else 0f }) { (if (stays) 1f else round.besides) * state.sunk * state.dawned(0.3f, 0.9f) }
            }
        }
    }
}

/** Few words stand large, many small; three lines are enough for any name. */
internal fun besideSizes(fontScale: Float): List<Pair<Float, Int>> {
    // One very long word is better a little small than cut; letters that the system has made larger may give that back as well.
    val least = minOf(12.5f, 14f / fontScale.coerceIn(1f, 1.3f))
    return generateSequence(20f) { it - 0.5f }.takeWhile { it >= least }.map { it to if (it >= 18f) 2 else 3 }.toList()
}

/** Number, name and state beside a neighbour on a wide screen: beside the middle of its cover, but never over today or under the bar. */
@Composable
private fun SkyBeside(book: Book, side: Int, frame: Frame, press: () -> Float, light: () -> Float) {
    val (x, y) = frame.planetAt(side)
    val left = x + frame.planet.first / 2 + 16f
    val right = frame.width - frame.edges.right - frame.side
    val low = frame.todayTop - 9f
    val density = LocalDensity.current
    val name = rememberNamed(book.name, right - left, remember(density) { besideSizes(density.fontScale) }, ::titleLetters)
    Column(
        Modifier
            .layout { measurable, _ ->
                val words = measurable.measure(Constraints.fixedWidth(((right - left) * density.density).toInt()))
                val high = words.height / density.density
                val top = (y - high / 2).coerceAtMost(low - high).coerceAtLeast(frame.bar.bottom - 4f)
                layout(words.width, words.height) { words.place((left * density.density).roundToInt(), (top * density.density).roundToInt()) }
            }
            .graphicsLayer { alpha = light() * (1f - 0.3f * press()) }
    ) {
        Words(rankOf(book), sayLetters(13.5f), maxLines = 1) { quiet }
        Words(name.text, name.style, maxLines = name.lines)
        if (book.way == Way.Reading) Words(stateOf(book), figureLetters(18f), maxLines = 1) { soft }
        else Row(verticalAlignment = Alignment.CenterVertically) {
            if (book.way == Way.Cloud) Sign(Signs.CLOUD, Modifier.padding(end = 6.dp), size = 17.dp)
            Words(stateOf(book), sayLetters(13.5f), maxLines = 1) { quiet }
        }
    }
}
