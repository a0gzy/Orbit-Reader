package dev.orbit.reader.reader

import androidx.compose.runtime.BroadcastFrameClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StripStateTest {
    private val clock = BroadcastFrameClock()
    private val job = Job()
    private val state = StripState(CoroutineScope(Dispatchers.Unconfined + clock + job)).apply { chapters = 34 }
    private var time = 1_000_000_000L

    private val ranks = Ranks(IntArray(34) { 900 + it * 37 % 400 }, 1000f, Measures())

    @After
    fun stop() = job.cancel()

    /** Lets so many milliseconds pass, in frames of 16. */
    private fun pass(millis: Int) = repeat(millis / 16 + 1) {
        time += 16_000_000
        clock.sendFrame(time)
    }

    private val none = FloatArray(0)
    private fun aim(on: Ranks = ranks) = state.aim(on, null, none)
    private fun slide(s: Float, on: Ranks = ranks) = state.slide(s, 0f, on, null, none)
    /** Where the lamp is seen along the book. */
    private fun lamp(on: Ranks = ranks) = state.lampAt(state.stand(on), aim(on))

    @Test
    fun whatStandsLowestGoesFirstAndComesLast() {
        state.follow(11.4f, atOnce = true)
        state.show(true)
        pass(120)
        assertTrue("${state.arc.at} ${state.bar.at}", state.arc.at > state.bar.at && state.bar.at > 0f && state.top.at > 0f)
        assertFalse(state.bare)
        pass(500)
        assertEquals(3f, state.arc.at + state.bar.at + state.top.at, 0.001f)
        state.show(false)
        pass(120)
        assertTrue(state.bar.at < state.arc.at)
        // It turns round on its way, from where it is.
        val half = state.bar.at
        state.show(true)
        pass(0)
        assertTrue(state.bar.at >= half - 0.01f)
        state.show(false)
        pass(600)
        assertTrue(state.bare)
    }

    @Test
    fun theFirstTimeTheLightRunsThroughAllThatWasRead() {
        state.follow(11.4f, atOnce = true)
        assertEquals(11.4f, state.lamp.at, 0f)
        state.show(true)
        pass(200)
        assertTrue("${state.lamp.at}", state.lamp.at < 6f)
        pass(900)
        assertEquals(11.4f, state.lamp.at, 0.001f)
        state.show(false)
        pass(500)
        state.show(true)
        pass(50)
        assertEquals(11.4f, state.lamp.at, 0.001f)
    }

    @Test
    fun onEInkNothingMovesByItself() {
        state.still = true
        state.follow(11.4f, atOnce = true)
        state.show(true)
        assertEquals(3f, state.arc.at + state.bar.at + state.top.at, 0f)
        state.follow(20f)
        assertEquals(20f, state.lamp.at, 0f)
        state.press(300f, 0f, ranks)
        assertEquals(1f, state.power.at, 0f)
        state.show(false)
        assertTrue(state.bare && state.power.at == 0f)
    }

    @Test
    fun aFingerTakesTheLampAlongAndLetsItGoWhereItIsLifted() {
        state.follow(11.4f, atOnce = true)
        state.press(600f, 0f, ranks)
        pass(250)
        assertEquals(What.Chapter, aim().what)
        // The glass has moved the chapters a little, and the lamp with them.
        val home = ranks.s(11.4f)
        // As long as it only presses, the lamp stays where the reader is.
        slide(603f)
        assertFalse(state.pulls)
        assertEquals(home, lamp(), 1f)
        slide(640f)
        assertTrue(state.pulls)
        // It flies to the hand that takes it, and is there soon.
        assertEquals(home, lamp(), 1f)
        pass(60)
        assertTrue("${lamp()}", lamp() > home + 60f && lamp() < 640f)
        pass(100)
        val meant = aim()
        assertEquals(640f, lamp(), 0.01f)
        assertEquals(meant.place, state.toldPlace(ranks, meant), 0f)
        // The reader goes there; the lamp runs on from where it is seen.
        val seen = lamp()
        state.follow(meant.place)
        state.lift()
        assertEquals(seen, ranks.apply(state::stand).s(state.lamp.at), 0.5f)
        pass(400)
        assertEquals(meant.place, state.lamp.at, 0.001f)
        assertFalse(state.held || state.pulls)
    }

    @Test
    fun aRunningFingerHasTheLampInEveryFrame() {
        // One move in every frame, as a finger does it: in volumes of hundreds of chapters nothing may lag behind.
        for ((count, width, step) in listOf(Triple(257, 371f, 1.6f), Triple(257, 1000f, 4f), Triple(34, 1000f, 9f))) {
            val book = Ranks(IntArray(count) { 900 + it * 37 % 400 }, width, Measures(open = 34f))
            state.chapters = count
            state.follow(count * 0.12f, atOnce = true)
            state.press(width * 0.25f, 0f, book)
            pass(220)
            var before = lamp(book)
            for (frame in 1..90) {
                val finger = (width * 0.25f + frame * step).coerceAtMost(width)
                slide(finger, book)
                pass(0)
                val now = lamp(book)
                // As soon as it has come there it sits at the finger, whatever the glass does with the chapters around it.
                if (frame > 15) assertEquals("$count, frame $frame", finger, now, 0.01f)
                assertTrue("$count, frame $frame: from $before to $now", now >= before - 0.01f)
                before = now
            }
            state.leave()
            pass(900)
        }
    }

    @Test
    fun theLampFallsIntoAFlagAndOutOfItWithoutALeap() {
        val marks = floatArrayOf(20.4f)
        state.follow(11.4f, atOnce = true)
        val flag = ranks.apply(state::stand).s(20.4f)
        fun seen() = state.lampAt(state.stand(ranks), state.aim(ranks, null, marks))
        state.press(flag - 60f, 0f, ranks)
        pass(220)
        var before = Float.NaN
        var held = 0
        for (step in 0..240) {
            state.slide(flag - 60f + step / 2f, 0f, ranks, null, marks)
            pass(0)
            val now = seen()
            if (step > 40) assertTrue("$step: from $before to $now", now - before in -0.6f..4f)
            if (state.aim(ranks, null, marks).what == What.Mark) held++
            before = now
        }
        assertTrue("$held", held > 15)
    }

    @Test
    fun whoStepsQuicklyDoesNotLeaveTheLampBehind() {
        state.follow(10.3f, atOnce = true)
        var before = state.lamp.at
        for (chapter in 11..16) {
            state.follow(chapter.toFloat())
            pass(110)
            // It is never far behind, though every step sends it further before it has come there.
            if (chapter > 11) assertTrue("$chapter: ${state.lamp.at}", state.lamp.at > before + 0.35f && state.lamp.at > chapter - 1.2f)
            before = state.lamp.at
        }
        pass(600)
        assertEquals(16f, state.lamp.at, 0.001f)
        assertEquals(1f, ranks.apply(state::stand).standing(16), 0f)
    }

    @Test
    fun newsInTheMiddleOfAGestureDoNotTakeTheLampOutOfTheFinger() {
        state.follow(11.4f, atOnce = true)
        state.stand(ranks)
        state.press(600f, 0f, ranks)
        slide(700f)
        pass(150)
        val held = lamp()
        // Another device has read on: the reader is elsewhere now.
        state.follow(3.2f)
        pass(300)
        assertEquals(held, lamp(), 0.01f)
        assertTrue(aim().free)
        // The gesture is broken off: the lamp goes to where the reader is, from where it is seen.
        val seen = lamp()
        state.leave()
        assertEquals(seen, ranks.apply(state::stand).s(state.lamp.at), 0.5f)
        pass(700)
        assertEquals(3.2f, state.lamp.at, 0.001f)
        assertEquals(0f, state.power.at, 0f)
    }

    @Test
    fun theChaptersStayOpenForAMomentAfterAJump() {
        state.follow(11.4f, atOnce = true)
        state.stand(ranks)
        state.press(600f, 0f, ranks)
        pass(250)
        state.follow(aim().place)
        state.lift()
        pass(600)
        assertEquals(1f, state.power.at, 0f)
        assertEquals(0f, state.plate.at, 0f)
        // The neighbour is pressed at its large size: nothing moves under the finger.
        val before = state.stand(ranks).edgesNow()
        state.press(630f, 0f, ranks)
        pass(50)
        state.stand(ranks)
        assertTrue(before.zip(ranks.edgesNow()).all { (a, b) -> kotlin.math.abs(a - b) < 0.5f })
    }

    private fun Ranks.edgesNow() = (0 until count).map { from(it) }
}
