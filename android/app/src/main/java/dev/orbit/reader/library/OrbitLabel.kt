package dev.orbit.reader.library

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.soft
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.progress
import kotlin.math.abs
import kotlin.math.hypot

/** Where the percent stands: beside the place at which the lamp rests, never over cover, orbit, neighbours or words. */
@Stable
internal class OrbitLabel(
    private val frame: Frame, private val sky: Sky?, private val path: OrbitPath?, private val state: SkyState, private val measurer: TextMeasurer, private val density: Density,
) {
    /** Large letters of the system may not push it out of its place between cover and orbit: it grows only a little with them. */
    val letters: TextStyle = figureLetters(frame.percentSize.let { size -> with(density) { minOf(size.sp.toDp().value, size * 1.1f).dp.toSp().value } })
    private val high = with(density) { letters.fontSize.toDp().value }
    private val blocks: List<Box> = buildList {
        add(frame.cover.let { Box(it.left - 6f, it.top - 4f, it.right + 6f, it.bottom + 4f) })
        for ((side, book) in listOf(0 to sky?.before, 1 to sky?.after)) if (book != null && side < frame.planets.size) {
            val (x, y) = frame.planetAt(side)
            val (w, h) = frame.planet
            add(Box(x - w / 2 - 6f, y - h / 2 - 4f, if (frame.scene == Scene.Wide) frame.width else x + w / 2 + 6f, y + h / 2 + 4f))
        }
    }
    private val bounds = Box(
        if (frame.centred) frame.edges.left + 8f else (frame.words.right + 6f).coerceAtMost(frame.x - frame.r),
        // On a wide screen the field for the search is not as high as the bar.
        frame.bar.bottom - if (frame.scene == Scene.Wide) 16f else 4f,
        // Beside the words it would be read as one of them: "38 % до конца главы". With too little air there it goes between cover and orbit.
        if (frame.scene == Scene.Low) frame.words.left - 20f else frame.width - frame.edges.right - 8f,
        if (frame.centred) frame.words.top - 2f else frame.horizon.top - 4f,
    )

    fun words(share: Float): String = t("ui.percent", "n" to (path?.percent(share) ?: sky?.book?.let { progress(it.percent) } ?: 0))

    /** Its box in dp, while the lamp is not in a hand; a book that is not begun has none. */
    val box: Box? by derivedStateOf {
        val to = state.lamp.target
        if (state.finger.leads || sky?.book?.here != true || to <= 0f && state.spot == null) return@derivedStateOf null
        val wide = measurer.measure(words(to), letters, softWrap = false, maxLines = 1).size.width / density.density / 2
        val half = high * 0.4f
        val (x, y) = frame.onOrbit(to)
        val unit = frame.unit
        labelPlace(frame, blocks, bounds, x, y, wide, half, listOf(19f * unit, 15f * unit, 11f * unit))?.let { (u, v) -> Box(u - wide, v - half, u + wide, v + half) }
    }

    /** Whether it stands on the disc. */
    val inside: Boolean get() = box?.let { hypot(it.x - frame.x, it.y - frame.y) < frame.r } ?: false

    /** It comes when the lamp comes, and goes when a finger wants to know something else or a cover is about to pass. */
    val light: Float
        get() {
            val missing = abs(state.lamp.at - state.lamp.target) * frame.length
            return (1f - state.finger.rise) * (1f - soft(missing, 8f, 120f)) * state.round.light * (1f - abs(state.round.pull) * 5f).coerceAtLeast(0f)
        }
}

@Composable
internal fun rememberLabel(frame: Frame, sky: Sky?, path: OrbitPath?, state: SkyState): OrbitLabel {
    val measurer = rememberTextMeasurer(12)
    val density = LocalDensity.current
    return remember(frame, sky, path, state, density) { OrbitLabel(frame, sky, path, state, measurer, density) }
}

@Composable
internal fun OrbitPercent(label: OrbitLabel, state: SkyState) {
    val look = LocalLook.current
    val measurer = rememberTextMeasurer(12)
    Spacer(Modifier.fillMaxSize().graphicsLayer { alpha = state.sunk * state.dawned(0.2f, 0.9f) }.drawBehind {
        val box = label.box ?: return@drawBehind
        val light = label.light
        if (light <= 0f) return@drawBehind
        val words = measurer.measure(label.words(state.lamp.at), label.letters, softWrap = false, maxLines = 1)
        val c = look.now
        // On the disc, and by day, the colour of the lamp is too near to the ground for letters.
        drawText(words, if (c.dark && !label.inside) c.lamp else c.title, Offset(box.x * density - words.size.width / 2f, box.y * density - words.size.height / 2f), alpha = light)
    })
}
