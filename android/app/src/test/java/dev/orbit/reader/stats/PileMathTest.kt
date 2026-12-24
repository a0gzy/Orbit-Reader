package dev.orbit.reader.stats

import java.util.Random
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PileMathTest {
    @Test
    fun pileFillsItsHeight() {
        val heights = spineHeights(listOf(100.0, 60.0, 30.0, 25.0, 20.0), 300f, 36f, 104f)
        assertEquals(300f, heights.sum(), 0.5f)
        assertTrue(heights.zipWithNext().all { (a, b) -> a >= b })
        assertTrue(heights.all { it in 35.9f..104.1f })
    }

    @Test
    fun noBookIsThinnerThanItsTitle() {
        // One long book and fifty that were only opened.
        val heights = spineHeights(listOf(500_000.0) + List(50) { 60.0 }, 51 * 45f, 36f, 104f)
        assertTrue(heights.all { it >= 35.9f })
        assertEquals(104f, heights.first(), 0.1f)
        assertEquals(1, spineHeights(listOf(12.0), 60f, 36f, 104f).size)
        assertEquals(60f, spineHeights(listOf(12.0), 60f, 36f, 104f).single(), 0.1f)
        assertTrue(spineHeights(emptyList(), 60f, 36f, 104f).isEmpty())
        // Totals can be unknown, for example for books without time.
        assertEquals(listOf(50f, 50f), spineHeights(listOf(0.0, 0.0), 100f, 36f, 104f))
    }

    @Test
    fun moreTimeIsNeverThinner() {
        val random = Random(5)
        repeat(200) {
            val times = List(1 + random.nextInt(14)) { random.nextInt(200_000).toDouble() }.sortedDescending()
            val heights = spineHeights(times, times.size * 54f, 36f, 104f)
            assertTrue("$times $heights", heights.zipWithNext().all { (a, b) -> a >= b - 0.01f })
            assertTrue("$times $heights", heights.all { it in 35.9f..104.1f })
        }
    }

    @Test
    fun namesKeepTheirPlace() {
        assertEquals(spineHash("Часовщик"), spineHash("Часовщик"))
        // Neighbours of a series must not lie exactly on each other.
        val shifts = (1..11).map { spineHash("v$it" + "Долгая серия. Том $it") % 6 }
        assertTrue("$shifts", shifts.toSet().size >= 3)
    }
}
