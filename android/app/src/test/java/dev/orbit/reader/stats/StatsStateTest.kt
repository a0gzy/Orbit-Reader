package dev.orbit.reader.stats

import androidx.lifecycle.SavedStateHandle
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReadingStreak
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.core.ReportBook
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class StatsStateTest {
    private fun book(id: String, seconds: Double, percent: Float = 0.5f, series: String = "", number: String = "", onShelf: Boolean = true) =
        ReportBook(
            id = id, title = "Book $id", author = "", series = series, number = number, coverPath = null,
            seconds = seconds, words = 0uL, percent = percent, onShelf = onShelf
        )

    /** `months`: seconds of every book in every month, in the order of `books`. */
    private fun report(books: List<ReportBook>, vararg months: List<Double>) = ReadingReport(
        from = 20261001u, to = 20261222u,
        bars = months.mapIndexed { index, seconds ->
            ReportBar(
                key = (202610 + index).toUInt(), seconds = seconds.sum(), words = 0uL,
                devices = emptyList(), books = seconds, bookWords = emptyList()
            )
        },
        seconds = books.sumOf { it.seconds }, words = 0uL, wordsPerMinute = 0, previousSeconds = 0.0, previousWords = 0uL,
        hasEarlier = false, hasLater = false, activeDays = 0u, days = 0u, bestDay = null, hours = emptyList(), weekHours = emptyList(),
        books = books, devices = emptyList(), undatedSeconds = 0.0, undatedWords = 0uL, byDay = emptyList()
    )

    @Test
    fun findsTheBookThatIsRead() {
        val books = listOf(book("old", 9000.0), book("now", 600.0), book("done", 5000.0, percent = 1f), book("gone", 500.0, onShelf = false))
        val all = report(books, listOf(9000.0, 0.0, 0.0, 0.0), listOf(0.0, 600.0, 5000.0, 500.0))
        assertEquals("now", currentBook(all, null)?.id)
        // The one that was opened last, if it is not read to the end.
        assertEquals("old", currentBook(all, "old")?.id)
        assertEquals("now", currentBook(all, "done")?.id)
        val finished = report(listOf(book("a", 100.0, 1f), book("b", 200.0, 1f)), listOf(100.0, 200.0))
        assertEquals("a", currentBook(finished, "a")?.id)
        assertEquals("b", currentBook(finished, null)?.id)
        assertNull(currentBook(report(emptyList()), "a"))
    }

    private fun answer(span: Span, date: Int, seconds: Double) = Answer(span, date, report(listOf(book("a", seconds)), listOf(seconds)), false)

    private val today = 20261223

    /** A year with a lit book, a chosen day, an open month and a part of the bundle. */
    private fun busyYear(handle: SavedStateHandle = SavedStateHandle()) = StatsState(handle).apply {
        choose(Span.Year, 0)
        learn(answer(Span.Year, today, 500.0), today)
        light("a")
        chooseDay(20261101)
        chooseMonth(2026, 202605)
        more = 20
    }

    private fun StatsState.busy() = listOf(span, date, lit, day, months, more)

    @Test
    fun comesBackToTheSamePlace() {
        val state = busyYear()
        val was = state.busy()
        state.enter(Span.Day, 20261101)
        // The year is still on the page, without what was chosen in it.
        assertEquals(Span.Year, state.answer?.span)
        assertNull(state.lit)
        state.learn(answer(Span.Day, 20261101, 60.0), today)
        assertEquals(Span.Day, state.answer?.span)
        assertNull(state.day)

        state.leave()
        assertEquals(Span.Year to 0, state.span to state.date)
        // The day must not light up for a moment before it goes.
        assertNull(state.lit)
        state.learn(answer(Span.Year, today, 500.0), today)
        assertEquals(was, state.busy())
        assertFalse(state.deep)
    }

    @Test
    fun anAnswerThatComesTooLateSaysNothing() {
        val state = busyYear()
        state.enter(Span.Day, 20261101)
        state.leave()
        state.learn(answer(Span.Day, 20261101, 60.0), today)
        assertEquals(Span.Year, state.answer?.span)
        assertNull(state.lit)
    }

    @Test
    fun theNeighbourPeriodBeginsWithNothingChosen() {
        val state = busyYear()
        val scroll = state.scroll
        state.turn(20250101)
        state.learn(answer(Span.Year, 20250101, 300.0), today)
        assertEquals(listOf(Span.Year, 20250101, null, null, null, 0), state.busy())
        // The page stays as it is scrolled, a finger may be on it.
        assertTrue(scroll === state.scroll)
    }

    @Test
    fun comesBackToThePageOfABook() {
        val state = StatsState(SavedStateHandle())
        state.showBook("a")
        state.page.read = 20261221
        state.enter(Span.Day, 20261221)
        assertNull(state.book)
        // Another book on the way changes nothing for the first one.
        state.showBook("b")
        assertEquals(0, state.page.read)
        state.showBook(null)
        state.leave()
        assertEquals("a", state.book)
        assertEquals(20261221, state.page.read)
        assertEquals(Span.Week, state.span)
    }

    @Test
    fun theWayBackSurvivesTwoDaysOfADiary() {
        val state = StatsState(SavedStateHandle())
        state.learn(answer(Span.Week, today, 500.0), today)
        state.light("a")
        state.showBook("a")
        // Under the page of the book the week is still on its way when the next day is opened.
        for (day in listOf(20261221, 20261214)) {
            state.enter(Span.Day, day)
            state.leave()
        }
        state.showBook(null)
        state.learn(answer(Span.Week, today, 500.0), today)
        assertEquals("a", state.lit)
    }

    @Test
    fun survivesTheEndOfTheApp() {
        val handle = SavedStateHandle()
        val state = busyYear(handle)
        val was = state.busy()
        state.showBook("b")
        state.page.read = 20261130
        state.keep()
        val again = StatsState(handle)
        assertEquals(listOf(Span.Year, 0, "b", 20261130), listOf(again.span, again.date, again.book, again.page.read))
        again.learn(answer(Span.Year, today, 500.0), today)
        assertEquals(was, again.busy())
        // Closed by the reader, it begins anew.
        again.reset()
        again.keep()
        assertEquals(Span.Week, StatsState(handle).span)
        assertNull(StatsState(handle).book)
    }

    @Test
    fun otherNumbersMakeOldDaysOutOfDate() = runBlocking {
        val state = StatsState(SavedStateHandle())
        state.learn(answer(Span.Week, today, 500.0), today)
        state.reportOf(20261222) { report(emptyList()) }
        state.learn(answer(Span.Week, today, 500.0), today)
        assertTrue(state.known(20261222) != null)
        state.learn(answer(Span.Week, today, 700.0), today)
        assertNull(state.known(20261222))
    }

    @Test
    fun oneMonthOfEveryYearIsOpen() {
        val state = StatsState(SavedStateHandle())
        assertNull(state.months)
        state.chooseMonth(2026, 202605)
        state.chooseMonth(2025, 202511)
        state.chooseMonth(2026, 202607)
        assertEquals(setOf(202511, 202607), state.months)
        state.chooseMonth(2025, null)
        state.chooseMonth(2026, null)
        // Closed by the reader is not the same as never opened: then none opens by itself.
        assertEquals(emptySet<Int>(), state.months)
    }

    @Test
    fun theFirstDaysOpenWithToday() {
        val streak = ReadingStreak(current = 1u, best = 1u, todaySeconds = 60.0, todayWords = 0uL, days = emptyList())
        fun known(days: UInt) = Overview(
            20261223, streak, report(listOf(book("a", 600.0)), listOf(600.0)).copy(activeDays = days), 1, 0, emptyMap(), null, false
        )
        val state = StatsState(SavedStateHandle())
        state.learn(known(1u))
        assertEquals(Span.Day, state.span)
        // The next visit does not show the week first.
        state.reset()
        assertEquals(Span.Day, state.span)
        state.learn(known(30u))
        assertEquals(Span.Day, state.span)
        state.reset()
        assertEquals(Span.Week, state.span)
    }

    @Test
    fun coloursInTheOrderOfReading() {
        val books = listOf(
            book("late", 900.0), book("second", 700.0, series = "S", number = "2"), book("tenth", 100.0, series = "S", number = "10"),
            // More than its days hold: some of it was read before days were counted.
            book("before", 800.0),
        )
        val all = report(books, listOf(0.0, 700.0, 100.0, 100.0), listOf(900.0, 0.0, 0.0, 0.0))
        assertEquals(listOf("before", "second", "tenth", "late"), booksToColour(all, emptyList()).map { it.id })
    }
}
