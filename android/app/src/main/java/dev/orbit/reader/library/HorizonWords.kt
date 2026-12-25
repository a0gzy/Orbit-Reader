package dev.orbit.reader.library

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import kotlinx.coroutines.delay

// The words that belong to the horizon: "Сегодня 20 мин из 1 ч", and what it answers when a finger asks about a piece of the day.

/** Letters of the hours under the line. */
internal fun hourLetters(): TextStyle = sayLetters(11.5f, FontWeight.SemiBold)

/** Letters of the words about today: small ones and the number. */
private val Frame.todaySizes: Pair<Float, Float>
    get() = when (scene) {
        Scene.Wide -> 14.5f to 24f
        Scene.Tall -> 14.5f to 23f
        Scene.Low -> 12.5f to 18f
        Scene.Phone -> if (small) 11.5f to 15.5f else 12.5f to 18f
    }

/**
 * The middle of the words about today: over the edge of the ground, at the right on a wide screen; on a phone that lies there is only room under it. Between the
 * lamp button and the line they stand nearer to the button, for on the line the lamp of now goes along under them.
 */
private val Frame.todayAt: Float
    get() = when (scene) {
        Scene.Wide -> horizon.y(width - edges.right - side - 90f) - 31f
        Scene.Low -> horizon.top + (height - edges.bottom - horizon.top) / 2 + 3f
        else -> (words.bottom + horizon.top) / 2 - if (scene == Scene.Tall) 4.5f else if (small) 2.5f else 5f
    }

/** Above this nothing of them is seen. */
internal val Frame.todayTop: Float get() = todayAt - todaySizes.second * 0.6f

/**
 * "Сегодня 20 мин из 1 ч"; a tap changes the goal. The finger of the sky takes that tap, because pieces of today lie close under these words and the lamp button
 * close above them. Where they stand in the middle, an `answer` of the horizon takes their place for a while, `lit` tells how far: so it hides nothing.
 */
@Composable
internal fun HorizonToday(frame: Frame, today: Today, state: SkyState, places: Places, answer: Answer?, lit: () -> Float, acts: SkyActs) {
    val wide = frame.scene == Scene.Wide
    val low = frame.scene == Scene.Low
    val (small, large) = frame.todaySizes
    val done = today.goal > 0 && today.minutes >= today.goal
    val measurer = rememberTextMeasurer(4)
    val density = LocalDensity.current
    val aim = if (today.goal > 0) t("app.library.today.goal", "goal" to span(today.goal)) else ""
    val day = t("app.library.today")
    val told = remember(frame, today, density) {
        fun long(text: String, style: TextStyle) = measurer.measure(text, style, softWrap = false).size.width / density.density
        val room = when {
            // Beside a neighbour, or between the hours that hang from the same line.
            wide -> frame.width - frame.edges.right - frame.side - frame.placeOf(Under.After).right - 8f
            low -> frame.horizon.run { x(18f) - x(6f) } - long("18:00", hourLetters()) - 28f
            else -> frame.width - frame.side * 2 - 24f
        }
        val minutes = long(span(today.minutes), figureLetters(large)) + if (done) small * 1.2f + 6f else 0f
        toldToday(room, long(day, sayLetters(small)) + 6f, minutes, if (aim.isEmpty()) 0f else long(aim, sayLetters(small)) + 6f, done)
    }
    val sure = rememberSure(today, state)
    Box(
        Modifier
            .absoluteOffset((if (low) 0f else frame.edges.left + frame.side).dp, (frame.todayAt - TOUCH.value / 2).dp)
            .size((if (low) frame.horizon.right else frame.width - frame.edges.left - frame.edges.right - frame.side * 2).dp, TOUCH),
        contentAlignment = if (wide) Alignment.CenterEnd else Alignment.Center
    ) {
        fun light(): Float = state.sunk * state.dawned(0.2f, 0.8f) * sure() * (if (state.pressed == Under.Today) 1f - 0.35f * state.press else 1f)
        Row(
            Modifier
                .onPlaced { places.today = it }
                .height(TOUCH)
                // First the ones go, then the others come.
                .graphicsLayer { alpha = light() * if (answer == null) 1f else (1f - lit() * 2.2f).coerceAtLeast(0f) }
                .semantics(mergeDescendants = true) { role = Role.Button; onClick(t("app.library.goal.change.spoken")) { acts.today(); true } },
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row {
                if (told.named) {
                    Words(day, sayLetters(small * told.size), Modifier.alignByBaseline(), maxLines = 1, softWrap = false) { quiet }
                    Spacer(Modifier.width(6.dp))
                }
                Words(span(today.minutes), figureLetters(large * told.size), Modifier.alignByBaseline(), maxLines = 1, softWrap = false) { title }
                if (told.aimed) {
                    Spacer(Modifier.width(6.dp))
                    Words(aim, sayLetters(small * told.size), Modifier.alignByBaseline(), maxLines = 1, softWrap = false) { quiet }
                }
            }
            // The goal is reached: no word of praise, a sign is enough.
            if (done) Sign(Signs.CHECK, Modifier.padding(start = 6.dp), size = (small * 1.2f).dp, line = 3f) { lamp }
        }
        if (answer != null) Row(
            Modifier
                .onPlaced { places.answer = it }
                .height(TOUCH)
                .padding(horizontal = 10.dp)
                .graphicsLayer { alpha = light() * ((lit() - 0.45f) / 0.55f).coerceIn(0f, 1f) }
                .answers(answer, acts.answer),
            verticalAlignment = Alignment.CenterVertically
        ) { AnswerWords(answer, small, if (low) 15f else small * 1.3f) }
    }
}

/** Right after a start nobody has read the day yet, and "0 мин" would be a lie that is taken back at once. Only what is still nothing after a while is told as nothing. */
@Composable
private fun rememberSure(today: Today, state: SkyState): () -> Float {
    val still = LocalLook.current.still
    val nothing = today.minutes == 0 && today.pieces.isEmpty()
    LaunchedEffect(nothing) {
        if (nothing && !state.dayKnown) delay(DOUBT_MILLIS)
        state.dayKnown = true
    }
    val seen = animateFloatAsState(if (state.dayKnown || !nothing) 1f else 0f, if (still) snap() else answering(), label = "today")
    return { seen.value }
}

private const val DOUBT_MILLIS = 700L

/** An answer is told as soon as it comes, and where it leads can be pressed. */
internal fun Modifier.answers(answer: Answer, act: () -> Unit): Modifier = semantics(mergeDescendants = true) {
    liveRegion = LiveRegionMode.Polite
    if (answer.book != null || answer.mark == NOW) {
        role = Role.Button
        onClick(if (answer.book != null) t("app.library.sky.show.spoken") else t("app.library.goal.change.spoken")) { act(); true }
    }
}

/** When and how long, what was read, and a sign when a press lifts it into the sky. */
@Composable
internal fun RowScope.AnswerWords(answer: Answer, small: Float, large: Float) {
    Row(Modifier.weight(1f, fill = false)) {
        Words(answer.about, sayLetters(small), Modifier.alignByBaseline(), maxLines = 1, softWrap = false) { quiet }
        Spacer(Modifier.width(9.dp))
        if (answer.mark == NOW) Words(answer.name, sayLetters(small), Modifier.alignByBaseline(), maxLines = 1) { text }
        else Words(answer.name, titleLetters(large), Modifier.weight(1f, fill = false).alignByBaseline(), maxLines = 1) { title }
    }
    if (answer.book != null) Sign(Signs.UP, Modifier.padding(start = 6.dp), size = (small * 1.4f).dp, line = 2.4f) { quiet }
}
