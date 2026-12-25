package dev.orbit.reader.stats

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CalendarTest {
    private val today = 20261222

    /** No-break spaces matter on the screen, not in these comparisons. */
    private fun plain(text: String) = text.replace(NBSP, " ").replace(THIN, " ")

    @Test
    fun countsDays() {
        assertEquals(20270101, addDays(20261231, 1))
        assertEquals(20240229, addDays(20240301, -1))
        assertEquals(7, daysBetween(20261228, 20270104))
        assertEquals(-1, daysBetween(today, 20261221))
        assertEquals(1, weekday(today))
        assertEquals(6, weekday(20261227))
    }

    @Test
    fun findsBoundsOfPeriods() {
        assertEquals(20261221 to 20261227, boundsOf(Span.Week, today))
        assertEquals(20261221 to 20261227, boundsOf(Span.Week, 20261227))
        assertEquals(20261228 to 20270103, boundsOf(Span.Week, 20270101))
        assertEquals(20280201 to 20280229, boundsOf(Span.Month, 20280215))
        assertEquals(20260101 to 20261231, boundsOf(Span.Year, today))
    }

    @Test
    fun shiftsPeriods() {
        assertEquals(20261130, shift(Span.Day, 20261201, -1))
        assertEquals(20261214, shift(Span.Week, today, -1))
        // The 31st of a month has no counterpart in the next one, nothing may be skipped.
        assertEquals(20270201, shift(Span.Month, 20270131, 1))
        assertEquals(20250101, shift(Span.Year, today, -1))
        assertTrue(isCurrent(Span.Week, 20261227, today))
        assertFalse(isCurrent(Span.Week, 20261220, today))
        assertTrue(isCurrent(Span.All, 20200101, today))
    }

    @Test
    fun namesPeriods() {
        fun name(span: Span, date: Int) = periodName(span, date, today).let { plain(it.title) to plain(it.detail) }
        assertEquals("Сегодня" to "вторник, 22 декабря", name(Span.Day, today))
        assertEquals("Вчера" to "понедельник, 21 декабря", name(Span.Day, 20261221))
        assertEquals("22 декабря 2025" to "понедельник", name(Span.Day, 20251222))
        assertEquals("Эта неделя" to "21–27 декабря", name(Span.Week, today))
        assertEquals("Прошлая неделя" to "14–20 декабря", name(Span.Week, 20261216))
        assertEquals("30 ноября – 6 декабря" to "неделя", name(Span.Week, 20261203))
        assertEquals("Декабрь 2026" to "этот месяц", name(Span.Month, today))
        assertEquals("Май 2026" to "", name(Span.Month, 20260505))
        assertEquals("2025 год" to "", name(Span.Year, 20250505))
    }

    @Test
    fun monthsAndDaysHaveTheirNames() {
        assertEquals(listOf("январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"), (1..12).map(::monthName))
        assertEquals(listOf("понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"), (20261221..20261227).map(::weekdayName))
        // The title of a month begins with a capital, the date of a day with the name of the day.
        for (month in 1..12) assertEquals(monthName(month) + " 2026", plain(monthTitle(202600 + month)).lowercase())
        for (day in 20261221..20261227) assertEquals("${weekdayName(day)}, ${plain(dayMonth(day, today))}", plain(fullDay(day, today)))
    }

    @Test
    fun saysBothYearsOverNewYear() {
        assertEquals("28 декабря 2026 – 3 января 2027", plain(range(20261228, 20270103, 20270102)))
    }
}
