package dev.orbit.reader.library

import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.cloudsName
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

// What can be pressed under the words: the lamp of the page, beside it a quiet way, and two steps from chapter to chapter.

/** A step to the next chapter, as large as a finger. */
internal const val STEP = 48f

/** So much of its room the words beside it leave to a step: its sign is small, and only that must not be touched. */
internal const val AISLE = 36f

/** A step that leads nowhere is still there, but hardly. */
private const val NOWHERE = 0.3f

/** With the lamp at another place two steps stand beside the name of its chapter: among 257 a finger hits the neighbourhood, and these the one that is meant. */
@Composable
internal fun SkySteps(path: OrbitPath, away: Boolean, frame: Frame, letters: SkyLetters, state: SkyState, step: (Spot) -> Unit) {
    val look = LocalLook.current
    // A finger that leads the lamp has no use for them, and the plate of its chapter would hide one of the two: they come when it has gone.
    val wanted = away && !state.finger.leads
    val shown = animateFloatAsState(if (wanted) 1f else 0f, if (look.still) snap() else answering(), label = "steps")
    // On their way out they are seen for a moment longer, but lead nowhere any more.
    val gone by remember { derivedStateOf { shown.value == 0f } }
    if (!wanted && (gone || look.still)) return
    val box = frame.words
    // The middle of the chapter, counted from below as the words are.
    val y = box.bottom - letters.button - letters.lift - letters.gaps[3] - letters.factsHigh - letters.gaps[2].coerceAtLeast(0f) - letters.chapterHigh / 2
    for (side in listOf(-1, 1)) {
        // At both sides of the words, which on an upright tablet do not go from edge to edge; or behind them.
        val x = if (frame.centred) box.x + side * (letters.wide / 2 + 8f) - (if (side < 0) 0f else STEP) else box.right - STEP * (if (side < 0) 2 else 1) + 8f
        val leads by remember(path, side) { derivedStateOf { path.step(state.spot, side) != null } }
        val seen = if (leads) 1f else if (look.goal.eink) 0f else NOWHERE
        RoundButton(
            if (side < 0) Signs.BEFORE else Signs.AFTER, if (side < 0) t("app.library.sky.chapter.before.spoken") else t("app.library.sky.chapter.next.spoken"),
            Modifier
                .absoluteOffset(x.dp, (y - STEP / 2).dp)
                .graphicsLayer { alpha = (if (look.still) 1f else shown.value) * seen * state.sunk * state.round.light }
                .semantics { if (!leads || !wanted) disabled() },
            STEP.dp, 22.dp
        ) { if (wanted) path.step(state.spot, side)?.let(step) }
    }
}

/**
 * The one lamp of the page, and beside it a quiet way: to the page about the book, or back to the place of the reader. Without a `book` the lamp takes
 * in the first one, and the way leads to the clouds. All of that is one pair of buttons that change their words and never their place.
 */
@Composable
internal fun SkyButtons(book: Book?, percent: Int, away: Boolean, frame: Frame, letters: SkyLetters, state: SkyState, acts: SkyActs) {
    val box = frame.words
    val still = LocalLook.current.still
    val pill = RoundedCornerShape(letters.button.dp / 2)
    val large = frame.scene != Scene.Low
    val busy = if (book == null) state.adding else book.id in state.coming
    Row(
        Modifier
            .absoluteOffset(box.left.dp, (box.bottom - letters.lift - letters.button).dp)
            .size(box.width.dp, letters.button.dp)
            .graphicsLayer { alpha = state.sunk * state.dawned(0.1f, 0.7f) * state.round.lightOfButtons },
        horizontalArrangement = if (frame.centred) Arrangement.Center else Arrangement.Start, verticalAlignment = Alignment.CenterVertically
    ) {
        // Its words differ from book to book: the lamp grows as a whole and is never seen cut off.
        val grows = if (still) Modifier else Modifier.animateContentSize(answering(), Alignment.Center)
        Box(Modifier.ground(pill) { if (!busy) lamp else if (eink) room else quiet.copy(alpha = 0.16f) }.clip(pill).then(grows)) {
            when {
                // While it works the lamp is out: a quiet word, which nobody has to press.
                busy -> Box(Modifier.height(letters.button.dp).padding(horizontal = letters.button.dp / 2).semantics { liveRegion = LiveRegionMode.Polite }, Alignment.Center) {
                    val words = if (book == null) t("app.library.adding") else actOf(book, away, coming = true)
                    Words(words, sayLetters(if (large) 18f else 15.5f, FontWeight.Bold), maxLines = 1, softWrap = false)
                }
                book == null -> LampButton(t("ui.add"), sign = Signs.PLUS, high = letters.button.dp, large = large, action = acts.add)
                else -> {
                    val sign = if (letters.narrow) null else if (book.here) Signs.ARROW else Signs.FETCH
                    LampButton(actOf(book, away, letters.narrow), sign = sign, high = letters.button.dp, large = large, action = acts.read)
                }
            }
        }
        Spacer(Modifier.width(BESIDE.dp))
        // Nothing is known here about a book that is not here, but where it lies there are more of them.
        val words = if (book == null || !book.here) cloudsName(acts.clouds) else if (away) backOf(book, percent) else t("ui.about")
        val cloudInWords = if (book == null) letters.cloudsFit else letters.aboutFits
        Aside(words, still) {
            when {
                // On the smallest phones that lie there is only the way in the bar.
                book == null && !letters.cloudFits -> {}
                book == null || !book.here -> if (cloudInWords) PlainButton(words, sign = Signs.CLOUD, action = acts.toClouds) else RoundButton(Signs.CLOUD, words, action = acts.toClouds)
                !away -> if (letters.aboutFits) PlainButton(words, action = acts.about) else RoundButton(Signs.ABOUT, words, action = acts.about)
                letters.homeFits -> PlainButton(words, action = acts.home)
                letters.percentFits -> PlainButton(t("ui.percent", "n" to percent), Modifier.semantics { contentDescription = words }, Signs.RETURN, action = acts.home)
                else -> RoundButton(Signs.RETURN, words, action = acts.home)
            }
        }
    }
}

/**
 * The button beside the lamp. Its place goes over to the width of its new words, and on a phone the lamp moves along with it; the words themselves are there
 * at once, whole, and come up softly.
 */
@Composable
private fun Aside(words: String, still: Boolean, content: @Composable () -> Unit) {
    if (still) {
        content()
        return
    }
    val scope = rememberCoroutineScope()
    val wide = remember { Animatable(-1f) }
    val before = remember { booleanArrayOf(false) }
    val seen = remember(words) { Animatable(if (before[0]) 0f else 1f) }
    SideEffect { before[0] = true }
    LaunchedEffect(seen) { seen.animateTo(1f, answering()) }
    Layout({ Box(Modifier.graphicsLayer { alpha = seen.value }) { content() } }) { measurables, constraints ->
        val one = measurables.single().measure(constraints.copy(minWidth = 0))
        val first = wide.value < 0f
        if (wide.targetValue != one.width.toFloat()) scope.launch { if (first) wide.snapTo(one.width.toFloat()) else wide.animateTo(one.width.toFloat(), answering()) }
        layout(if (first) one.width else wide.value.roundToInt(), one.height) { one.place(0, 0) }
    }
}
