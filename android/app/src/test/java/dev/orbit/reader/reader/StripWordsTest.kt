package dev.orbit.reader.reader

import androidx.compose.runtime.BroadcastFrameClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The way back after a jump: where it stands and what it says in every frame. */
class StripWordsTest {
    private val clock = BroadcastFrameClock()
    private val job = Job()
    private val scope = CoroutineScope(Dispatchers.Unconfined + clock + job)
    private val offer = Offer()
    private var last: Job? = null
    private var time = 1_000_000_000L

    @After
    fun stop() = job.cancel()

    /** As an effect does it: a new target ends the way to the old one. */
    private fun go(to: BackWords?, still: Boolean = false) {
        last?.cancel()
        last = scope.launch { offer.go(to, still) }
    }

    private fun pass(millis: Int, see: () -> Unit = {}) = repeat(millis / 16 + 1) {
        time += 16_000_000
        clock.sendFrame(time)
        see()
    }

    private fun words(percent: Int, s: Float, lamp: Float) = BackWords("Вернуться на $percent %", "$percent %", "Вернуться на $percent %", s, lamp, 95f)

    @Test
    fun itComesWhereItStays() {
        val first = words(12, 200f, 600f)
        go(first)
        pass(400) {
            assertEquals(200f, offer.at.value, 0f)
            assertEquals(first, offer.words)
        }
        assertEquals(1f, offer.there.value, 0f)
    }

    @Test
    fun onTheSameSideOfTheLampItGlides() {
        go(words(12, 200f, 600f))
        pass(400)
        go(words(55, 500f, 800f))
        var before = 200f
        pass(400) {
            assertEquals(1f, offer.there.value, 0f)
            assertTrue("$before to ${offer.at.value}", offer.at.value in before..500f)
            before = offer.at.value
        }
        assertEquals(500f, offer.at.value, 0f)
        assertEquals("55 %", offer.words?.percent)
    }

    @Test
    fun itNeverRunsThroughThePercentAndNeverSaysNewWordsAtTheOldPlace() {
        go(words(55, 500f, 800f))
        pass(400)
        go(words(80, 900f, 300f))
        var gone = false
        pass(700) {
            if (offer.at.value == 500f) assertEquals("55 %", offer.words?.percent) else {
                assertEquals(900f, offer.at.value, 0f)
                assertEquals("80 %", offer.words?.percent)
            }
            if (offer.there.value < 0.03f) gone = true
        }
        assertTrue(gone)
        assertEquals(1f, offer.there.value, 0f)
        assertEquals(900f, offer.at.value, 0f)
    }

    @Test
    fun itsWordsAreThereAsLongAsItIsSeen() {
        go(words(12, 200f, 600f))
        pass(400)
        go(null)
        pass(300) { assertEquals("12 %", offer.words?.percent) }
        assertEquals(0f, offer.there.value, 0f)
        // On e-ink there is no way between there and not there.
        go(words(70, 700f, 300f), still = true)
        assertEquals(listOf(1f, 700f), listOf(offer.there.value, offer.at.value))
        go(null, still = true)
        assertEquals(0f, offer.there.value, 0f)
    }

    @Test
    fun theWholeSentenceStandsOnlyWhereItLeavesThePercentAlone() {
        val frame = stripFrame(1280f, 752f, Covered(top = 24f, bottom = 24f), StripWants(700f, 340f, 130f, 1f))
        for (lamp in 0..1000 step 20) for (ring in 0..1000 step 20) {
            val s = wayBackAt(ring.toFloat(), lamp.toFloat(), frame.line.width, 95f, frame.beside(95f), frame.backOver)
            if (wayBackFits(ring.toFloat(), lamp.toFloat(), frame.line.width, 95f, frame)) assertTrue("$ring, $lamp: $s", abs(s - lamp) >= 95f + frame.percent * 0.95f)
        }
    }
}
