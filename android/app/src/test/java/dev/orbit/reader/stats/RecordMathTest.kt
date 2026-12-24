package dev.orbit.reader.stats

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RecordMathTest {
    private fun plain(text: String) = unmarked(text).replace(NBSP, " ").replace(THIN, " ")
    private fun dates(from: Int, count: Int) = (0 until count).map { addDays(from, it) }

    @Test
    fun findsTheLongestRow() {
        val dates = dates(20261225, 12)
        val seconds = listOf(600.0, 600.0, 0.0, 90.0, 70.0, 600.0, 61.0, 59.0, 600.0, 600.0, 600.0, 0.0)
        // Over New Year; a minute is needed, 59 seconds break the row.
        assertEquals(DayRun(20261228, 20261231, 4), longestDayRun(dates, seconds))
        assertNull(longestDayRun(dates, List(12) { 0.0 }))
        assertEquals(DayRun(20261225, 20270105, 12), longestDayRun(dates, List(12) { 60.0 }))
        // Of equal rows the last one: it is the one that is remembered.
        assertEquals(20260104, longestDayRun(dates(20260101, 5), listOf(60.0, 60.0, 0.0, 60.0, 60.0))?.from)
    }

    @Test
    fun knowsTheFavouriteHour() {
        assertEquals(22, recordHour(List(24) { if (it == 22) 5000.0 else 100.0 }))
        assertNull(recordHour(List(24) { 0.0 }))
        assertNull(recordHour(List(24) { if (it == 7) 300.0 else 0.0 }))
    }

    @Test
    fun speedGoesByWeeksAndThenByMonths() {
        val short = dates(20260105, 28)
        val weeks = speedPoints(short, List(28) { 1800.0 }, List(28) { 6900L })
        assertEquals(4, weeks.size)
        assertTrue(weeks.all { it.speed == 230 })
        assertEquals(20260105 to 20260111, weeks.first().from to weeks.first().to)
        val long = dates(20250101, 700)
        val months = speedPoints(long, List(700) { 1800.0 }, List(700) { 6900L })
        assertEquals(23, months.size)
        assertEquals(20250131, months.first().to)
    }

    @Test
    fun littleReadingSaysNothingAboutSpeed() {
        val days = dates(20260105, 14)
        val points = speedPoints(days, List(14) { if (it < 7) 60.0 else 900.0 }, List(14) { 4000L })
        assertEquals(1, points.size)
        assertTrue(speedPoints(days, List(14) { 900.0 }, List(14) { 0L }).isEmpty())
    }

    @Test
    fun figuresFitOverAColumn() {
        assertEquals("27", monthFigure(27.4 * 3600, 0, false))
        assertEquals("2,6", monthFigure(2.6 * 3600, 0, false))
        assertEquals("10", monthFigure(9.96 * 3600, 0, false))
        assertEquals("0,1", monthFigure(90.0, 0, false))
        assertEquals("", monthFigure(0.0, 0, false))
        assertEquals("636", monthFigure(1.0, 636_117, true))
        assertEquals("0,4", monthFigure(1.0, 412, true))
    }

    @Test
    fun numbersOfTheRingAreShort() {
        assertEquals("5,5 млн слов", plain(briefWords(5_521_102)))
        assertEquals("1 млн слов", plain(briefWords(1_004_000)))
        assertEquals("390 тыс. слов", plain(briefWords(390_112)))
        assertEquals("71 266 слов", plain(briefWords(71_266)))
        assertEquals(listOf("940", "45,9 тыс.", "2 тыс.", "100 тыс.", "312 тыс.", "1 млн", "1,3 млн"),
            listOf(940L, 45_864, 1_990, 99_960, 312_124, 999_700, 1_250_000).map { plain(shortWords(it)) })
        assertEquals("45 мин", plain(legendTime(45)))
        assertEquals("1,5 ч", plain(legendTime(90)))
        assertEquals("3 ч", plain(legendTime(180)))
    }

    @Test
    fun axisDoesNotExaggerate() {
        val lines = listOf(listOf(230, 231, 229), listOf(180, 262), listOf(90, 600), listOf(4, 9), listOf(225, 225), listOf(220, 9_000), listOf(1, 400_000))
        for (speeds in lines) {
            val axis = speedAxis(speeds)
            assertTrue("$speeds $axis", axis.size in 3..6)
            assertTrue("$speeds $axis", axis.first() <= speeds.min() && axis.last() >= speeds.max())
            assertTrue("$speeds $axis", axis.last() - axis.first() >= 20 && axis.first() >= 0)
        }
    }

    @Test
    fun saysWhatTheLineShows() {
        fun line(vararg speeds: Int) = speeds.mapIndexed { index, speed -> SpeedPoint(20260105 + index, 20260105 + index, speed, 3600.0) }
        assertEquals("Ровная, около 231 слова в минуту", plain(speedSentence(line(230, 232, 231, 231))))
        // The same at both ends, but not between them.
        assertEquals("Обычно 240 слов в минуту, от 220 до 260", plain(speedSentence(line(240, 260, 220, 240))))
        assertEquals("Обычно 225 слов в минуту, под конец на 25 % быстрее, чем в начале", plain(speedSentence(line(200, 225, 250))))
        assertEquals("Обычно 222 слова в минуту, под конец на 16 % медленнее, чем в начале", plain(speedSentence(line(240, 224, 202))))
    }

    @Test
    fun leafingIsNotReading() {
        // Four weeks from a Monday on: one with too little reading, and one in which a book was leafed through.
        val dates = (0 until 28).map { addDays(20261102, it) }
        val seconds = dates.map { if (it in 20261109..20261115) 60.0 else 1800.0 }
        val points = speedPoints(dates, seconds, dates.map { if (it in 20261116..20261122) 60_000L else 6_600L })
        assertEquals(listOf(20261102 to 220, 20261123 to 220), points.map { it.from to it.speed })
        assertEquals(emptyList<SpeedPoint>(), speedPoints(emptyList(), emptyList(), emptyList()))
    }

    @Test
    fun onlyFairMonthsCompete() {
        // Two days in February, a month as the others, and one that was leafed through.
        val speeds = listOf(400.0, 230.0, 240.0, 3000.0)
        val hours = listOf(2.6, 34.0, 41.0, 20.0).map { it * 3600 }
        assertEquals(listOf(1, 2), comparableMonths(speeds, hours, listOf(2, 21, 25, 18)))
        assertEquals(emptyList<Int>(), comparableMonths(emptyList(), emptyList(), emptyList()))
    }

    @Test
    fun smoothLineStaysBetweenItsPoints() {
        val xs = listOf(0f, 1f, 2f, 3f, 4f, 7f, 8f)
        val ys = listOf(5f, 9f, 9f, 2f, 2.5f, 8f, 7f)
        val slopes = speedSlopes(xs, ys)
        for (index in 0 until xs.lastIndex) {
            val step = xs[index + 1] - xs[index]
            for (part in 0..20) {
                val t = part / 20f
                val a = ys[index]
                val b = ys[index + 1]
                val value = (2 * t * t * t - 3 * t * t + 1) * a + (t * t * t - 2 * t * t + t) * step * slopes[index] +
                    (-2 * t * t * t + 3 * t * t) * b + (t * t * t - t * t) * step * slopes[index + 1]
                assertTrue("$index $t $value", value in minOf(a, b) - 0.01f..maxOf(a, b) + 0.01f)
            }
        }
        assertEquals(0f, slopes[1], 0f)
        assertTrue(speedSlopes(listOf(1f), listOf(1f)).single() == 0f)
    }
}
