package dev.orbit.reader.reader

import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import dev.orbit.reader.look.ANSWER_MILLIS
import dev.orbit.reader.look.Both
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.soft
import kotlin.math.abs
import kotlin.math.sqrt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

// How the strip under the page moves: it rises and sinks, the lamp runs, chapters stand up, the glass opens them under a finger.

/** A value on its way to another one. It may be sent elsewhere at any moment, and goes there from where it is. */
@Stable
internal class Ease(private val scope: CoroutineScope, first: Float) {
    var at by mutableFloatStateOf(first)
        private set
    var goal = first
        private set
    private var way: Job? = null
    /** It is under way now. */
    val moves: Boolean get() = way?.isActive == true

    fun set(value: Float) {
        way?.cancel()
        goal = value
        at = value
    }

    fun to(value: Float, millis: Int, curve: Easing = Out) {
        if (goal == value && (at == value || moves)) return
        way?.cancel()
        goal = value
        way = scope.launch { animate(at, value, animationSpec = tween(millis, easing = curve)) { now, _ -> at = now } }
    }
}

/** A little later than the others. */
private fun late(curve: Easing) = Easing { t -> curve.transform(((t - 0.16f) / 0.84f).coerceAtLeast(0f)) }
private val LateOut = late(Out)

/** Sinking begins softly, but at once: it answers a finger. */
private val Sinks = Easing { soft(it) }
private val LateSinks = late(Sinks)

/** So far a finger may slip and still only press. */
private const val SLIP = 6f

/** After a jump the opened chapters stay open for a moment: the neighbour that was meant can be pressed at its large size. */
private const val LINGER_MILLIS = 1500L

@Stable
internal class StripState(private val scope: CoroutineScope) {
    /** Nothing moves by itself: on e-ink, and when the system is told so. */
    var still = false

    // ---- Coming and going. What stands lowest goes first and comes last, as if one thing pulled the next.

    /** 1 while they are there, 0 while only the page is: the ground with the book, the bar on it, the line above. */
    val arc = Ease(scope, 0f)
    val bar = Ease(scope, 0f)
    val top = Ease(scope, 0f)
    var shown = false
        private set
    /** Nothing but the page. */
    val bare: Boolean by derivedStateOf { arc.at <= 0f && bar.at <= 0f && top.at <= 0f }
    private var greeted = false

    fun show(on: Boolean) {
        if (on == shown) return
        shown = on
        if (!on) leave()
        if (still) return listOf(arc, bar, top).forEach { it.set(if (on) 1f else 0f) }
        if (on) {
            arc.to(1f, 400, Out)
            bar.to(1f, 450, LateOut)
            top.to(1f, 360, Out)
            // The first time the light runs through all that was read, up to the place where the reader is.
            if (!greeted) {
                lamp.set(0f)
                lamp.to(rest, 900, late(Both))
            }
            greeted = true
        } else {
            bar.to(0f, 360, Sinks)
            arc.to(0f, 420, LateSinks)
            top.to(0f, 340, Sinks)
        }
    }

    // ---- The place of the reader.

    /** Where the lamp is seen, in chapters. */
    val lamp = Ease(scope, 0f)
    /** Where the reader is, whatever the finger does with the lamp. */
    var rest by mutableFloatStateOf(0f)
        private set
    /** The chapters that stand up because one of them is read. */
    private val risen = Risen(0)
    private val turns = Ease(scope, 1f)

    /** The reader is there now; `at once` before anything was seen. */
    fun follow(place: Float, atOnce: Boolean = false) {
        val chapter = place.toInt()
        rest = place
        if (atOnce || still) {
            risen.set(chapter)
            turns.set(1f)
            if (!pulls) lamp.set(place)
            return
        }
        if (chapter != risen.goal) {
            // From the heights that are seen now: who steps quickly through the book shall see no chapter leap.
            risen.go(turns.at)
            risen.turn(chapter)
            val quick = turns.moves
            turns.set(0f)
            turns.to(1f, 340, if (quick) Out else Both)
        }
        if (!pulls) run()
    }

    /** The lamp goes from where it is seen to the place of the reader: with a page to the next one, a little longer through the whole book. */
    private fun run() {
        val far = abs(rest - lamp.at) / (chapters.coerceAtLeast(1))
        // One that runs already and is sent further runs on, and does not start softly again and again.
        if (still) lamp.set(rest) else lamp.to(rest, (250 + 330 * sqrt(far.coerceAtMost(0.5f))).toInt(), if (lamp.moves) Out else Both)
    }

    /** How many chapters there are, for the time of long ways. */
    var chapters = 0

    // ---- The finger on the book.

    /** Where it is along the book and how high over the line; what it was last stays while the glass closes. */
    var finger by mutableFloatStateOf(0f)
        private set
    var up by mutableFloatStateOf(0f)
        private set
    var held by mutableStateOf(false)
        private set
    /** It takes the lamp along. */
    var pulls by mutableStateOf(false)
        private set
    private var from = 0f
    private var glass by mutableFloatStateOf(0f)
    /** How far the chapters are open under it, and how much of the plate over it is seen. */
    val power = Ease(scope, 0f)
    val plate = Ease(scope, 0f)
    private var closing: Job? = null

    /**
     * How far the pulled lamp still is from its place at the finger, along the book. It flies to the hand that takes it, and onto a flag and away
     * from it; otherwise this is 0, and the lamp goes with the finger in every frame.
     */
    private val behind = Ease(scope, 0f)
    /** What the finger meant last while it pulled, and how the chapters stood then. */
    private var meant: Aim? = null
    private var laid: Ranks? = null

    fun press(s: Float, up: Float, ranks: Ranks) {
        closing?.cancel()
        val near = followed(glass, s, ranks.width, ranks.measures.open)
        // A glass that still lies here stays where it is, so that the neighbour can be pressed at its large size. Elsewhere it opens anew.
        if (power.at < 0.05f || abs(near - glass) > 1f) {
            power.set(0f)
            glass = s
        }
        from = s
        finger = s
        this.up = up
        held = true
        pulls = false
        if (still) power.set(1f) else power.to(1f, ANSWER_MILLIS, Out)
        if (still) plate.set(1f) else plate.to(1f, 150, Out)
    }

    fun slide(s: Float, up: Float, ranks: Ranks, back: Float?, marks: FloatArray) {
        if (!held) return
        val before = meant.takeIf { pulls }
        val seen = lampAt(stand(ranks), before)
        if (abs(s - from) > SLIP) pulls = true
        finger = s
        this.up = up
        glass = followed(glass, s, ranks.width, ranks.measures.open)
        if (!pulls) return
        val now = aim(ranks, back, marks)
        meant = now
        laid = ranks
        if (still) behind.set(0f) else if (before == null || !now.follows(before)) {
            behind.set(seen - at(ranks, now))
            behind.to(0f, if (before == null) 130 else 90, Out)
        }
    }

    /** The place of a pulled lamp: under the finger, or on the thing that it means. */
    private fun at(ranks: Ranks, aim: Aim): Float = if (aim.free) finger else ranks.s(aim.place)

    /** Where the lamp is seen along the book. `aim`: what the finger means, for one that pulls it. */
    fun lampAt(ranks: Ranks, aim: Aim?): Float =
        if (pulls && aim != null) (at(ranks, aim) + behind.at).coerceIn(0f, ranks.width) else ranks.s(lamp.at)

    /** The place whose percent stands under the lamp: what is told of the finger, as soon as the lamp has come to it. */
    fun toldPlace(ranks: Ranks, aim: Aim?): Float =
        if (!pulls || aim == null) lamp.at else if (abs(behind.at) < 1f) aim.place else ranks.place(lampAt(ranks, aim))

    /** The finger is lifted. The reader goes where it meant and tells [follow] of it. */
    fun lift() {
        drop()
        if (still) plate.set(0f) else plate.to(0f, 220, Out)
        closing?.cancel()
        // On e-ink each change is a flash of the screen: there one has to do.
        if (still) close() else closing = scope.launch {
            delay(LINGER_MILLIS)
            close()
        }
        run()
    }

    private fun close() = if (still) power.set(0f) else power.to(0f, 340, Both)

    /** Nothing of the finger is left: it was taken away, or the strip goes. */
    fun leave() {
        closing?.cancel()
        drop()
        if (still) plate.set(0f) else plate.to(0f, 160, Out)
        close()
        run()
    }

    /** The lamp is the reader's again, and runs on from where it is seen. */
    private fun drop() {
        val ranks = laid
        if (pulls && ranks != null) lamp.set(ranks.place(lampAt(stand(ranks), meant)))
        held = false
        pulls = false
        meant = null
        laid = null
    }

    // ---- What is seen of it all in this frame.

    /** Asked for while drawing or placing: whoever asks is told again when something of it has moved. */
    fun stand(ranks: Ranks): Ranks {
        risen.go(turns.at)
        ranks.stand(risen, finger, glass, power.at)
        return ranks
    }

    fun aim(ranks: Ranks, back: Float?, marks: FloatArray): Aim = aimAt(stand(ranks), finger, up, pulls, rest, back, marks)
}

@Composable
internal fun rememberStripState(key: Any): StripState {
    val scope = rememberCoroutineScope()
    return remember(key) { StripState(scope) }
}
