package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LampWayTest {
    /** Two pages beside each other: a full line and a short one on the left, one on the right. */
    private val way = LampWay(listOf(listOf(LampLine(0f, 400f, 20f, 40), LampLine(0f, 100f, 50f, 10)), listOf(LampLine(10f, 410f, 20f, 50))))

    @Test
    fun itGoesFromLineToLineAndFromPageToPage() {
        assertEquals(LampSpot(0f, 0f, 20f), way.at(0f))
        assertEquals(LampSpot(0f, 200f, 20f), way.at(0.2f))
        assertEquals(LampSpot(0f, 50f, 50f), way.at(0.45f))
        assertEquals(LampSpot(10f, 210f, 20f, 1), way.at(0.75f))
        // At the end it stands under the last word, and never goes further.
        assertEquals(LampSpot(10f, 410f, 20f, 1), way.at(1f))
        assertEquals(way.at(1f), way.at(3f))
    }

    @Test
    fun everyLetterTakesTheSameTime() {
        var last = way.at(0f)!!
        for (step in 1..100) {
            val now = way.at(step / 100f)!!
            // One letter is ten pixels wide on the left, and eight on the right.
            if (now.y == last.y && now.column == last.column) assertEquals(if (now.column == 0) 10f else 8f, now.x - last.x, 0.01f)
            else assertTrue("$last $now", now.x <= 10.01f)
            last = now
        }
    }

    @Test
    fun whereNothingIsToReadThereIsNoLamp() {
        assertNull(LampWay(emptyList()).at(0.5f))
        assertNull(LampWay(listOf(emptyList(), emptyList())).at(0f))
    }
}
