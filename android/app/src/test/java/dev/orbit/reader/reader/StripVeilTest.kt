package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class StripVeilTest {
    /** Lines of these heights, each with its own place in the text: a heading, an empty line of half the height, a picture. */
    private val heights = listOf(66, 21, 42, 42, 42, 21, 900, 42, 42)
    private val edges = heights.runningFold(0) { sum, high -> sum + high }
    private val whole = edges.last()
    private fun lineAt(y: Int) = edges.indexOfLast { it <= y }.coerceAtMost(heights.size - 1)
    private fun placeAt(y: Int) = lineAt(y) * 60 + 7

    @Test
    fun aLineIsFoundByThePlacesInIt() {
        val line = LineFinder()
        for (y in 0 until whole) {
            line.find(y, whole, 2000, ::placeAt)
            val at = lineAt(y)
            assertEquals("$y", edges[at] to edges[at + 1], line.top to line.bottom)
        }
        // Beyond the text the last line answers, and a text of one line is that line.
        line.find(whole + 500, whole, 2000, ::placeAt)
        assertEquals(whole, line.bottom)
        line.find(0, 40, 2000) { 0 }
        assertEquals(0 to 40, line.top to line.bottom)
    }

    @Test
    fun aPageBeginsWhereItsFirstPlaceStands() {
        for (at in heights.indices) assertEquals(edges[at], heightOf(at * 60 + 7, whole, ::placeAt))
        assertEquals(0, heightOf(0, whole, ::placeAt))
        assertEquals(whole, heightOf(99_999, whole, ::placeAt))
    }

    @Test
    fun aLineIsThereOrNotUnderTheUpperLine() {
        // On a page that stands no line is half there, and none touches the words above it.
        for (away in -60..60) assertTrue("$away", sunkAbove(away.toFloat(), false) == if (away < 5) 1f else 0f)
        // Text that is scrolled passes the edge without a leap.
        val passing = (-30..60).map { sunkAbove(it.toFloat(), true) }
        assertEquals(1f, passing.first(), 0f)
        assertEquals(0f, passing.last(), 0f)
        assertTrue(passing.zipWithNext().all { (a, b) -> b <= a && a - b < 0.12f })
    }

    @Test
    fun theLastLinesGrowPaleBeforeTheHorizon() {
        for (scrolls in listOf(false, true)) {
            val away = (-40..120).map { sunkBelow(it.toFloat(), 0.3f, scrolls) }
            assertEquals(1f, away.first(), 0f)
            assertEquals(0f, away.last(), 0f)
            assertTrue(away.zipWithNext().all { (a, b) -> b <= a })
            // Whatever is seen of a line at rest can be read.
            if (!scrolls) assertTrue(away.all { it == 1f || it <= 0.3f }) else assertTrue(away.zipWithNext().all { (a, b) -> a - b < 0.1f })
        }
        // On e-ink a line is there or not.
        assertEquals(setOf(0f, 1f), (-40..120).map { sunkBelow(it.toFloat(), 0f, false) }.toSet())
    }

    @Test
    fun theGroundTakesTheLowestLinesFirst() {
        for (deep in listOf(0f, 0.3f, 1f)) {
            assertEquals(0f, risen(0f, deep), 0f)
            assertEquals(1f, risen(1f, deep), 0f)
            assertTrue((0..100).map { risen(it / 100f, deep) }.zipWithNext().all { (a, b) -> b >= a })
        }
        assertTrue(risen(0.4f, 1f) > risen(0.4f, 0.5f) && risen(0.7f, 0.5f) > risen(0.7f, 0f))
    }
}
