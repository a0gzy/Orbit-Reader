package dev.orbit.reader.stats

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ScalesTest {
    private fun plain(labels: List<String>) = labels.map { it.replace(NBSP, " ").replace(THIN, " ") }

    @Test
    fun timeAxisHasRoundSteps() {
        assertEquals(listOf("0", "15 мин", "30 мин", "45 мин"), plain(timeAxis(41 * 60.0).labels))
        assertEquals(listOf("0", "0,5 ч", "1 ч", "1,5 ч"), plain(timeAxis(80 * 60.0).labels))
        assertEquals(listOf("0", "1 ч", "2 ч", "3 ч", "4 ч"), plain(timeAxis(4 * 3600.0).labels))
        for (minutes in listOf(1, 3, 17, 59, 61, 299, 1441, 9000, 500_000)) {
            val axis = timeAxis(minutes * 60.0)
            assertTrue("$minutes", axis.top >= minutes * 60.0)
            assertTrue("$minutes", axis.ticks.size in 2..5)
        }
    }

    @Test
    fun wordsAxisHasRoundSteps() {
        assertEquals(listOf("0", "2 000", "4 000", "6 000"), plain(wordsAxis(5400.0).labels))
        assertEquals(listOf("0", "5 тыс.", "10 тыс.", "15 тыс."), plain(wordsAxis(14_200.0).labels))
        assertEquals(listOf("0", "0,5 млн", "1 млн", "1,5 млн"), plain(wordsAxis(1_300_000.0).labels))
        for (words in listOf(0, 1, 7, 999, 10_001, 8_000_000)) {
            assertTrue("$words", wordsAxis(words.toDouble()).top >= words)
        }
    }

    @Test
    fun labelsDoNotCollide() {
        val centers = List(10) { it * 10f }
        val ranks = List(10) { if (it % 5 == 0) 0 else 1 }
        assertEquals((0..9).toList(), fittingLabels(centers, List(10) { 6f }, ranks, 2f))
        assertEquals(listOf(0, 5), fittingLabels(centers, List(10) { 12f }, ranks, 2f))
        // Today is always named, and its neighbour gives way.
        assertEquals(listOf(0, 6), fittingLabels(centers, List(10) { 12f }, ranks, 2f, always = 6).sorted())
        // Too large even for the main labels.
        assertEquals(listOf(0), fittingLabels(centers, List(10) { 80f }, ranks, 2f))
    }

    @Test
    fun labelsStayInsideOfTheChart() {
        assertEquals(listOf(0f, 40f, 80f), listOf(-5f, 40f, 95f).map { it.within(80f) })
        // Wider than the chart: a split screen with the largest letters.
        assertEquals(0f, 40f.within(-12f))
    }

    @Test
    fun countsWordsInAMinuteLikeTheCore() {
        assertEquals(223, speedOf(11_544.0, 43_000))
        assertEquals(0, speedOf(59.0, 400))
        assertEquals(0, speedOf(0.0, 0))
    }

    @Test
    fun givesEveryDayItsShade() {
        val scale = listOf(15, 30, 60)
        assertEquals(listOf(0, 1, 2, 3, 4), listOf(59.0, 60.0, 900.0, 1800.0, 3600.0).map { heatLevel(it, scale) })
    }

    @Test
    fun findsTheFavouriteHours() {
        val hours = MutableList(24) { 0.0 }
        assertNull(peakHours(hours))
        hours[21] = 3000.0
        assertEquals(21 to 1, peakHours(hours))
        hours[22] = 3000.0
        hours[23] = 2000.0
        hours[9] = 2500.0
        assertEquals(21 to 3, peakHours(hours))
        // Around midnight too.
        hours[0] = 9000.0
        assertEquals(22 to 3, peakHours(hours))
    }
}
