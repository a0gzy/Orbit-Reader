package dev.orbit.reader.library

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventTimeoutCancellationException
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.input.pointer.util.addPointerInputChange
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.PointerInputModifierNode
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.unit.IntSize
import dev.orbit.reader.stats.Ticks
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope

// One finger on the shelf. Sideways it pushes the row, upwards it takes a book out and carries it, downwards it pushes the one that is out
// back; a press takes a book out, a second one lets it fly, a long one opens its menu.
//
// The sky lies under the shelf, and the hours of the day along its horizon want to be pressed between the books, too, see [letsThrough]. Of two
// that hear the same finger the lower one is asked first, except in the first pass: therefore the shelf does everything in that one, and what
// it wants for itself is taken before the sky hears of it.

/** What a finger wants, decided once: when it has gone a little way, or when it rested. */
private enum class Wants { Row, Out, Back, Menu, Press, Nothing }

/** What the finger does in the end is asked for when it does it: news of the shelf may have come meanwhile. */
internal class HandOf(
    val state: ShelfState, val hands: Hands, val ticks: Ticks, val scope: CoroutineScope, val still: Boolean, val say: (String) -> Unit, val hush: () -> Unit,
    /** Whoever takes a book has done with typing: the keyboard goes. */ val doneTyping: () -> Unit,
)

/** What lies under this hears the finger, too, as long as it is `open`: by itself everything that takes a press hides whatever is below it. */
internal fun Modifier.letsThrough(open: () -> Boolean): Modifier = this then LetsThrough(open)

private class LetsThrough(val open: () -> Boolean) : ModifierNodeElement<LetsThroughNode>() {
    override fun create() = LetsThroughNode(open)
    override fun update(node: LetsThroughNode) { node.open = open }
    override fun InspectorInfo.inspectableProperties() { name = "letsThrough" }
    override fun equals(other: Any?) = other is LetsThrough && other.open === open
    override fun hashCode() = open.hashCode()
}

private class LetsThroughNode(var open: () -> Boolean) : Modifier.Node(), PointerInputModifierNode {
    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) = Unit
    override fun onCancelPointerInput() = Unit
    override fun sharePointerInputWithSiblings() = open()
}

/** Goes along with a finger and takes every step of it. The last one, when it is lifted; null when somebody broke it off. */
private suspend inline fun AwaitPointerEventScope.follow(finger: PointerId, step: (PointerInputChange) -> Unit): PointerInputChange? {
    while (true) {
        val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == finger } ?: return null
        // The system lifts a finger that it wants for itself, and says so by taking it.
        if (change.isConsumed) return null
        change.consume()
        if (!change.pressed) return change
        step(change)
    }
}

/** The shelf hears every finger on the window, and answers those that come down on it. It lies in the root of [Ground], over the buttons of the flap. */
internal suspend fun PointerInputScope.shelfHand(now: () -> HandOf) = awaitEachGesture {
    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
    val one = now()
    val state = one.state
    val frame = state.scene?.frame ?: return@awaitEachGesture
    fun place(at: Offset) = Offset(at.x / density, at.y / density)
    val start = place(down.position)
    // Above it is the sky and below it are the tools, and a shelf without books has buttons of its own.
    if (start.x < frame.shelf.left || start.y < frame.shelf.top || start.y > frame.floor + SIGNS + NAMES || state.row.slots.isEmpty()) return@awaitEachGesture
    // A finger on a row that flies stops it, and that is no press.
    val flew = state.roll.stop()
    val slot = if (flew) null else state.hit(start.x, start.y)
    val key = slot?.key
    val open = key != null && key.book == state.scene?.open
    // A button of the flap has the press for itself; only when the finger goes on its way it belongs to the shelf.
    val button = slot != null && state.onButton(slot, start.x, start.y, density)
    if (key != null && state.pulled != key) state.touch(key, true)
    if (flew || key != null && !button) down.consume()
    // What was said about a book is over with the next touch of one.
    if (key != null) one.hush()
    try {
        shelfGesture(now, down, frame, flew, key, open, button, ::place)
    } finally {
        // The page may take the shelf away in the middle of all this.
        if (key != null) state.letGo(key)
    }
}

/** What becomes of a finger that came down on the shelf. */
private suspend fun AwaitPointerEventScope.shelfGesture(
    now: () -> HandOf, down: PointerInputChange, frame: Frame, flew: Boolean, key: BookKey?, open: Boolean, button: Boolean, place: (Offset) -> Offset,
) {
    val one = now()
    val state = one.state
    var last = down.position
    val slop = viewConfiguration.touchSlop

    suspend fun AwaitPointerEventScope.watch(): Wants {
        while (true) {
            val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: return Wants.Nothing
            if (change.isConsumed) return Wants.Nothing
            // Beside the books a press may mean something that lies below.
            if (key != null && !button) change.consume()
            if (!change.pressed) return if (button) Wants.Nothing else Wants.Press
            last = change.position
            val way = last - down.position
            if (way.getDistance() <= slop) continue
            val wants = when {
                // On a phone that lies the lamp hangs beside the shelf and not over it: a book that is out goes there, too.
                frame.scene == Scene.Low && key != null && state.pulled == key && way.x < 0f && -way.x > way.y -> Wants.Out
                abs(way.x) >= abs(way.y) -> Wants.Row
                key == null || open -> Wants.Nothing
                way.y < 0 -> Wants.Out
                state.pulled == key -> Wants.Back
                else -> Wants.Nothing
            }
            if (wants != Wants.Nothing) change.consume()
            return wants
        }
    }
    val wants = if (flew) Wants.Row else if (key == null || button) watch() else try {
        withTimeout(viewConfiguration.longPressTimeoutMillis) { watch() }
    } catch (_: PointerEventTimeoutCancellationException) {
        Wants.Menu
    }
    // The finger went on its way: what it only touched sinks again.
    if (key != null && wants != Wants.Out && wants != Wants.Menu) state.touch(key, false)
    when (wants) {
        Wants.Nothing -> {}
        Wants.Press -> press(now(), key)
        Wants.Menu -> {
            val seat = state.seat(key!!.book)
            val book = state.row.find(key)?.book
            if (seat != null && book != null) {
                one.ticks.firm()
                val wide = seat.wide + seat.flap
                state.openMenu(book, Rect(seat.left * density, seat.top * density, (seat.left + wide) * density, (seat.top + seat.high) * density), key)
            } else state.touch(key, false)
            // What the finger does after that means nothing any more.
            follow(down.id) {}
        }
        Wants.Row -> {
            val speed = VelocityTracker()
            speed.addPointerInputChange(down)
            // Without the way inside of the small circle in which a press ends: the row would jump by it.
            var before = if (flew) down.position.x else last.x
            val lifted = follow(down.id) { change ->
                speed.addPointerInputChange(change)
                state.roll.by((before - change.position.x) / density)
                before = change.position.x
            }
            // A finger that rested before it was lifted throws nothing.
            lifted?.let(speed::addPointerInputChange)
            state.roll.fling(one.scope, if (lifted != null) -speed.calculateVelocity().x / density else 0f, one.still)
        }
        Wants.Out, Wants.Back -> pullByHand(now, key!!, wants == Wants.Out, down.id, last, place)
    }
}

/** A press on a book that is out lets it fly into the sky, on another one takes it out; beside all of them it puts the one that is out back. */
private fun press(one: HandOf, key: BookKey?) {
    val state = one.state
    val book = key?.let(state.row::find)?.book
    one.doneTyping()
    when {
        book == null -> if (state.pulled != null) state.pull(null)
        // The place of the open book does what a press on its cover in the sky does.
        book.id == state.scene?.open -> one.hands.read(book, null)
        state.pulled == key -> one.hands.lift(book)
        else -> {
            one.ticks.light()
            state.pull(key)
            if (state.tellOnce()) one.say(CARRY)
        }
    }
}

internal const val CARRY = "Нажмите ещё раз или поднимите книгу пальцем: она взлетит в орбиту"

private suspend fun AwaitPointerEventScope.pullByHand(
    now: () -> HandOf, key: BookKey, out: Boolean, finger: PointerId, from: Offset, place: (Offset) -> Offset,
) {
    val state = now().state
    val begun = place(from)
    var full = false
    // One that is out already goes along at once.
    if (out && state.pulled == key) state.carry(key, begun.x, begun.y) else state.take(key, out)
    val lifted = follow(finger) { change ->
        val at = place(change.position)
        if (state.carried?.key == key) state.carryTo(at.x, at.y)
        else {
            val way = (if (out) begun.y - at.y else at.y - begun.y).coerceAtLeast(0f)
            state.hold(way / PULL_REACH)
            if (way >= PULL_REACH != full) {
                full = !full
                if (full) now().ticks.light()
            }
            if (out && way > PULL_OFF) state.carry(key, at.x, at.y)
        }
    }
    val carried = state.carried
    if (carried == null || carried.key != key) {
        state.touch(key, false)
        return state.release(key, out)
    }
    if (lifted == null) return state.sendBack(carried)
    if (!state.drop()) return
    val one = now()
    val book = state.scene?.shelf?.books?.firstOrNull { it.id == key.book }
    // The exchange may have taken it away while it was in the air.
    if (book == null) return state.handOver()
    one.ticks.firm()
    one.hands.lift(book)
    state.handOver()
}
