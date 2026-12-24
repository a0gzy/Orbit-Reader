package dev.orbit.reader.stats

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class YearMathTest {
    @Test
    fun everyDayHasItsOwnCell() {
        // 2012 is a leap year that begins on a Sunday: 54 columns. 2018 begins on a Monday, 2026 on a Thursday.
        for ((year, weeks) in listOf(2012 to 54, 2018 to 53, 2024 to 53, 2026 to 53, 2028 to 53, 2040 to 54)) {
            val grid = YearGrid(year)
            assertEquals("$year", weeks, grid.weeks)
            val cells = (0 until grid.days).map { grid.week(it) * 7 + grid.row(it) }
            assertEquals(grid.days, cells.toSet().size)
            for (index in 0 until grid.days) {
                assertEquals(index, grid.indexAt(grid.week(index), grid.row(index)))
                assertEquals(index, grid.index(grid.date(index)))
                assertEquals(weekday(grid.date(index)), grid.row(index))
            }
        }
    }

    @Test
    fun knowsTheEdgesOfTheYear() {
        val grid = YearGrid(2026)
        assertEquals(20260101, grid.date(0))
        assertEquals(20261231, grid.date(grid.days - 1))
        assertEquals(3, grid.offset)
        assertEquals(0, grid.week(grid.index(20260104)))
        assertEquals(1, grid.week(grid.index(20260105)))
        assertEquals(-1, grid.index(20251231))
        assertEquals(365, grid.index(20270101))
        assertEquals(366, YearGrid(2028).days)
    }

    @Test
    fun monthsFollowEachOther() {
        for (year in listOf(2026, 2028)) {
            val grid = YearGrid(year)
            assertEquals(0, grid.monthStart(1))
            assertEquals(grid.days, grid.monthStart(13))
            for (index in 0 until grid.days) assertEquals(grid.date(index) / 100 % 100, grid.monthOf(index))
        }
    }

    @Test
    fun fingerFindsTheCellThatIsDrawnThere() {
        val shape = YearRingShape(53, 100f, 152f)
        for (week in 0 until 53) for (row in 0..6) {
            val angle = shape.angle(week + 0.5f)
            val radius = shape.inner + (row + 0.5f) * shape.row
            val x = ringX(radius, angle)
            val y = ringY(radius, angle)
            assertEquals(week * 7 + row, ringCell(shape.weekAt(x, y), shape.rowAt(x, y), 53))
        }
        // January begins right of the top, December ends left of it.
        assertTrue(ringX(100f, shape.angle(0f)) > 0 && ringY(100f, shape.angle(0f)) < 0)
        assertTrue(ringX(100f, shape.angle(53f)) < 0 && ringY(100f, shape.angle(53f)) < 0)
    }

    @Test
    fun fingerBesideTheRingMeansItsEdge() {
        assertEquals(10 * 7 + 6, ringCell(10.4f, 11f, 53))
        assertEquals(10 * 7, ringCell(10.4f, -4f, 53))
        assertEquals(0, ringCell(-0.8f, 0.5f, 53))
        assertEquals(52 * 7, ringCell(53.6f, 0.5f, 53))
    }

    @Test
    fun wavingHandKeepsTheWeekday() {
        // Along the ring with the hand wavering by a row to each side: the weeks pass, the weekday stays.
        var cell = ringCell(5.5f, 3.5f, 53)
        for (step in 0..60) cell = followRing(cell, 5.5f + step / 10f, 3.5f + (if (step % 2 == 0) 1f else -1f), 53)
        assertEquals(11, cell / 7)
        assertEquals(3, cell % 7)
    }

    @Test
    fun everyWeekdayCanBeReached() {
        for (target in 0..6) {
            var cell = ringCell(8.5f, 3.5f, 53)
            val way = target + 0.5f - 3.5f
            for (step in 1..20) cell = followRing(cell, 8.5f, 3.5f + way * step / 20 + (if (way > 0) 0.4f else if (way < 0) -0.4f else 0f), 53)
            assertEquals(target, cell % 7)
        }
    }

    @Test
    fun weekDoesNotFlickerOnItsEdge() {
        var cell = ringCell(8.9f, 2.5f, 53)
        for (place in listOf(9.05f, 8.95f, 9.08f, 8.9f)) cell = followRing(cell, place, 2.5f, 53)
        assertEquals(8, cell / 7)
        assertEquals(9, followRing(cell, 9.3f, 2.5f, 53) / 7)
    }

    @Test
    fun gapBelongsToTheSideOneCameFrom() {
        // Over the top of the ring December does not become January before the finger has left the gap.
        assertEquals(52, followRing(52 * 7, 53.8f, 0.5f, 53) / 7)
        assertEquals(52, followRing(52 * 7, -0.9f, 0.5f, 53) / 7)
        assertEquals(0, followRing(0, 53.9f, 0.5f, 53) / 7)
        assertEquals(1, followRing(52 * 7, 1.4f, 0.5f, 53) / 7)
    }

    @Test
    fun lensKeepsOrderAndPlace() {
        for (focus in listOf(0.5f, 2f, 20.3f, 51f, 52.5f)) {
            val places = (0..530).map { ringLens(it / 10f, focus, 1.7f, 4.5f, 53) }
            assertTrue("$focus", places.zipWithNext().all { (a, b) -> b > a })
            assertEquals(0f, places.first(), 1e-3f)
            assertEquals(53f, places.last(), 1e-3f)
            // Far from the lens nothing moves.
            for (index in places.indices) if (abs(index / 10f - focus) > 4.5f) assertEquals(index / 10f, places[index], 1e-3f)
        }
        val wide = ringLens(21f, 20.5f, 1.7f, 4.5f, 53) - ringLens(20f, 20.5f, 1.7f, 4.5f, 53)
        assertTrue("$wide", wide > 2f)
        assertEquals(7.3f, ringLens(7.3f, 8f, 0f, 4.5f, 53), 0f)
    }

    @Test
    fun scaleHasFourSteps() {
        fun check(minutes: List<Int>) {
            val scale = ringScale(minutes.map { it * 60.0 })
            assertEquals(3, scale.size)
            assertTrue("$scale", scale.zipWithNext().all { (a, b) -> b > a })
        }
        check(emptyList())
        check(listOf(71))
        check(List(200) { 30 })
        check(List(300) { 5 + it % 170 })
        check(List(40) { 900 })
        // About one day in ten is the lightest shade.
        val days = List(300) { 10.0 * 60 + it * 30 }
        val scale = ringScale(days)
        val top = days.count { heatLevel(it, scale) == 4 }
        assertTrue("$top of 300, $scale", top in 6..75)
    }

    @Test
    fun wordsKeepInsideOfTheirCircle() {
        assertEquals(200f, chordAt(100f, 0f), 0.01f)
        assertEquals(160f, chordAt(100f, 60f), 0.01f)
        assertEquals(160f, chordAt(100f, -60f), 0.01f)
        assertEquals(0f, chordAt(100f, 100f), 0f)
        // Two lines under the number, each in its longest wording.
        assertEquals(listOf(0, 0), linesInCircle(100f, 80f, 20f, listOf(listOf(90f), listOf(130f, 60f)), 6f))
        // The second line stands lower, where the circle is narrower: the shorter wording has room there.
        assertEquals(listOf(0, 1), linesInCircle(100f, 80f, 20f, listOf(listOf(90f), listOf(160f, 60f)), 6f))
        // No room for the second line in any wording: only the first one is written, and then none.
        assertEquals(listOf(0), linesInCircle(100f, 80f, 20f, listOf(listOf(90f), listOf(190f, 180f)), 6f))
        assertEquals(emptyList<Int>(), linesInCircle(50f, 80f, 20f, listOf(listOf(90f), listOf(60f)), 6f))
    }

    @Test
    fun pageKeepsItsScrolling() {
        assertTrue(sideways(10f, 4f))
        assertTrue(sideways(-10f, 9f))
        assertFalse(sideways(3f, 10f))
        assertFalse(sideways(0f, -10f))
    }
}
