package dev.orbit.reader.stats

import android.os.Build
import android.os.SystemClock
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.input.pointer.util.addPointerInputChange
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import kotlin.math.abs
import kotlin.math.roundToInt

// One finger shared by a chart and the page that scrolls under it, by one rule for all charts.

/** Whose the finger is; nobody's when it only tapped. */
private enum class Owner { Chart, Page, Nobody }

/** So long a finger rests before a round chart takes it: half of a long press, too long for a flick and too short to feel like waiting. */
private const val REST_MILLIS = 200L

/** Which way a finger goes first tells what it wants: sideways runs over the pieces of a chart, up and down it is the page that has to scroll. */
internal fun sideways(dx: Float, dy: Float): Boolean = abs(dx) > abs(dy)

/** What a chart does with a finger. Places are in pixels of the chart. */
internal class Finger(
    val tap: PointerInputScope.(Offset) -> Unit,
    /** Where the finger is, and how far it went since the last call. */
    val move: PointerInputScope.(place: Offset, way: Offset) -> Unit,
    val begin: PointerInputScope.(Offset) -> Unit = {},
    /** Lifted, or taken away by something else; the speed to the side in pixels a second. */
    val end: (lifted: Boolean, speed: Float) -> Unit = { _, _ -> },
    /** A handle that looks as if one could take it. */
    val holds: PointerInputScope.(Offset) -> Boolean = { false },
    /** Round charts are followed up and down as well; a finger that rests there first may do so. */
    val rests: PointerInputScope.(Offset) -> Boolean = { false },
    /** Buttons lie here; a drag that begins on one of them is still a drag of the chart. */
    val shares: PointerInputScope.(Offset) -> Boolean = { false },
    val follows: PointerInputScope.(start: Offset, way: Offset) -> Boolean = { _, way -> sideways(way.x, way.y) },
)

/**
 * Gives a finger to a chart. Events come to the chart before they come to the page, and the page does not follow a finger
 * whose movement was used up. So the finger belongs to exactly one of the two, and who it is gets decided once, at the
 * distance at which the page asks itself, until the finger is lifted:
 * - on a handle it is the chart's at once;
 * - when it first goes sideways, too, wherever it goes from there;
 * - when it rests for a moment on a round chart, too;
 * - when it first goes up or down, it is the page's, and the chart takes nothing.
 * Lifted before all this it was a tap. A swipe to the neighbour period starts sideways, so it never begins inside a
 * chart. A finger that only stops a flying page is used up by the page before it gets here, and is not taken for a tap.
 *
 * What the chart shows may change under the finger: the news of the other devices come just when the page was opened. The
 * gesture is bound to nothing of that and goes on over the new numbers.
 */
@Composable
internal fun Modifier.scrub(finger: Finger): Modifier {
    val now by rememberUpdatedState(finger)
    return pointerInput(Unit) { detectScrub { now } }
}

private suspend fun PointerInputScope.detectScrub(finger: () -> Finger) = awaitEachGesture {
    val down = awaitFirstDown(requireUnconsumed = false)
    val start = down.position
    if (down.isConsumed && !finger().shares(this@detectScrub, start)) return@awaitEachGesture
    val rests = finger().rests(this@detectScrub, start)
    val slop = viewConfiguration.touchSlop
    var place = start
    var way = Offset.Zero

    suspend fun AwaitPointerEventScope.watch(): Owner {
        while (true) {
            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: return Owner.Page
            if (change.isConsumed) return Owner.Page
            if (change.changedToUp()) {
                change.consume()
                return Owner.Nobody
            }
            place = change.position
            way = place - start
            if (way.getDistance() <= slop) continue
            // By the clock of the finger itself: the timer below may be late when the page is busy.
            val rested = rests && change.uptimeMillis - down.uptimeMillis >= REST_MILLIS
            if (!rested && !finger().follows(this@detectScrub, start, way)) return Owner.Page
            // This very step decides, so the page must not take it either: it would jump by the length of it.
            change.consume()
            return Owner.Chart
        }
    }
    val owner = when {
        finger().holds(this@detectScrub, start) -> Owner.Chart
        rests -> withTimeoutOrNull(REST_MILLIS) { watch() } ?: Owner.Chart
        else -> watch()
    }
    if (owner == Owner.Nobody) finger().tap(this@detectScrub, start)
    if (owner == Owner.Page) holdOffSwipe(down, slop)
    if (owner != Owner.Chart) return@awaitEachGesture
    val speed = VelocityTracker()
    speed.addPointerInputChange(down)
    var lifted = false
    finger().begin(this@detectScrub, start)
    try {
        // Without the way inside of the small circle in which a tap ends: what is pushed would jump by it.
        val length = way.getDistance()
        finger().move(this@detectScrub, place, if (length > slop) way * (1 - slop / length) else Offset.Zero)
        lifted = drag(down.id) { change ->
            speed.addPointerInputChange(change)
            finger().move(this@detectScrub, change.position, change.positionChange())
            change.consume()
        }
    } finally {
        // Also when the gesture is broken off, by another period or by the page that goes away.
        finger().end(lifted, if (lifted) speed.calculateVelocity().x else 0f)
    }
}

/**
 * A finger that began to go down belongs to the page, but the page moves only after some way of its own. One that turns to
 * the side before that would be taken for a swipe to the neighbour period, so its way to the side is used up here.
 */
private suspend fun AwaitPointerEventScope.holdOffSwipe(down: PointerInputChange, slop: Float) {
    while (true) {
        val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: return
        if (!change.pressed || abs(change.position.y - down.position.y) > slop) return
        if (abs(change.position.x - down.position.x) > slop) change.consume()
    }
}

/**
 * A chart of pieces side by side: a tap chooses the nearest one, a sideways drag runs over them with a tick for each.
 * `at` gives the piece under a point, -1 for none; `pick` hears of every new one and whether the finger only tapped.
 */
@Composable
internal fun Modifier.scrubPieces(
    chosen: Int, at: PointerInputScope.(Offset) -> Int, pick: (index: Int, tapped: Boolean) -> Unit,
): Modifier {
    val ticks = rememberTicks()
    // Between two moves the page may not have been composed yet: what was told last is kept here.
    val told = remember { intArrayOf(-1) }
    return scrub(
        Finger(
            tap = { place ->
                val index = at(place)
                if (index >= 0) {
                    ticks.firm()
                    pick(index, true)
                }
            },
            begin = { told[0] = chosen },
            move = { place, _ ->
                val index = at(place)
                if (index >= 0 && index != told[0]) {
                    told[0] = index
                    ticks.light()
                    pick(index, false)
                }
            },
        )
    )
}

/** The pieces for those who hear the page: steps of a slider. `at` is the chosen one, or the one from where to begin. */
internal fun SemanticsPropertyReceiver.pieces(count: Int, at: Int, pick: (Int) -> Unit) {
    if (count < 2) return
    progressBarRangeInfo = ProgressBarRangeInfo(at.coerceIn(0, count - 1).toFloat(), 0f..(count - 1).toFloat(), count - 2)
    setProgress { to ->
        pick(to.roundToInt().coerceIn(0, count - 1))
        true
    }
}

/**
 * At the edge of the screen the system takes a finger that goes sideways for the way back, and there lie the first and the
 * last piece of a chart as wide as the page. The system leaves a page only little of its edge: `high` pixels from the foot
 * of the chart, where fingers run.
 */
internal fun Modifier.ownsEdge(high: Float): Modifier = systemGestureExclusion { place ->
    Rect(0f, (place.size.height - high).coerceAtLeast(0f), place.size.width.toFloat(), place.size.height.toFloat())
}

/** What the finger feels: a light tick for every piece it passes, a firmer one where something is chosen or a month begins. */
internal class Ticks(private val view: View) {
    private var last = 0L

    fun light() {
        // Not more often than they can be told apart.
        val now = SystemClock.uptimeMillis()
        if (now - last < 28) return
        last = now
        // The finer kind is known from Android 14 on; older devices have the tick of a clock.
        view.performHapticFeedback(
            if (Build.VERSION.SDK_INT >= 34) HapticFeedbackConstants.SEGMENT_FREQUENT_TICK else HapticFeedbackConstants.CLOCK_TICK
        )
    }

    fun firm() {
        last = SystemClock.uptimeMillis()
        view.performHapticFeedback(if (Build.VERSION.SDK_INT >= 34) HapticFeedbackConstants.SEGMENT_TICK else HapticFeedbackConstants.CLOCK_TICK)
    }
}

@Composable
internal fun rememberTicks(): Ticks {
    val view = LocalView.current
    return remember(view) { Ticks(view) }
}

/** A part that looks like a chart but has nothing to drag still keeps the sideways swipe of the page away. */
internal fun Modifier.keepsSwipe(): Modifier = pointerInput(Unit) { detectHorizontalDragGestures { change, _ -> change.consume() } }
