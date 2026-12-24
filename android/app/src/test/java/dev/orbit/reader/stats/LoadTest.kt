package dev.orbit.reader.stats

import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.core.ReportBook
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LoadTest {
    private fun book(id: String) = ReportBook(
        id = id, title = id, author = "", series = "", number = "", coverPath = null, seconds = 0.0, words = 0uL, percent = 0.5f, onShelf = true
    )

    /** A month: for every day the seconds of its books. */
    private fun month(first: Int, books: List<String>, vararg days: List<Double>) = ReadingReport(
        from = first.toUInt(), to = (first + days.size - 1).toUInt(),
        bars = days.mapIndexed { index, read ->
            ReportBar(
                key = (first + index).toUInt(), seconds = read.sum(), words = 0uL, devices = emptyList(), books = read,
                bookWords = read.map { (it * 4).toLong().toULong() }
            )
        },
        seconds = 0.0, words = 0uL, wordsPerMinute = 0, previousSeconds = 0.0, previousWords = 0uL, hasEarlier = false, hasLater = false,
        activeDays = 0u, days = 0u, bestDay = null, hours = emptyList(), weekHours = emptyList(), books = books.map(::book), devices = emptyList(),
        undatedSeconds = 0.0, undatedWords = 0uL, byDay = emptyList()
    )

    @Test
    fun everyDayBelongsToItsLongestBook() {
        val year = YearBooks(
            listOf(
                month(20261130, listOf("a", "b"), listOf(600.0, 500.0)),
                // Another order of the books in another month.
                month(20261201, listOf("b", "a", "c"), listOf(0.0, 0.0, 0.0), listOf(200.0, 100.0, 0.0), listOf(30.0, 20.0, 40.0)),
            )
        )
        assertEquals("a", year.top[20261130])
        assertNull(year.top[20261201])
        assertEquals("b", year.top[20261202])
        // Less than a minute gives a day no colour.
        assertNull(year.top[20261203])
        assertEquals(listOf(20261130, 20261202, 20261203), year.days["a"]?.map { it.date.toInt() })
        assertEquals(listOf(600.0, 100.0, 20.0), year.days["a"]?.map { it.seconds })
        assertEquals(400uL, year.days["a"]?.get(1)?.words)
        assertNull(year.days["d"])
    }

    @Test
    fun hoursMakeUpTheTimeOfTheirBooks() {
        fun day(whole: Double, times: List<Double>, vararg hours: List<Double>) = month(0, listOf("a", "b"), *hours).let { day ->
            day.copy(seconds = whole, books = day.books.zip(times) { book, seconds -> book.copy(seconds = seconds) }).addedUp().hoursAddedUp()
        }
        // 54:50 and 16:40 with one book are 1 h 11 min; what is less than a minute stays so.
        val one = day(4310.0, listOf(4290.0, 20.0), listOf(3290.0, 0.0), listOf(0.0, 0.0), listOf(1000.0, 20.0))
        assertEquals(listOf(4260.0, 20.0), one.books.map { it.seconds })
        assertEquals(listOf(listOf(3300.0, 0.0), listOf(0.0, 0.0), listOf(960.0, 20.0)), one.bars.map { it.books })
        assertEquals(listOf(3300.0, 0.0, 980.0), one.bars.map { it.seconds })
        // The minute that both books lack together went to the first of them: then its hours have it, too.
        val two = day(1270.0, listOf(650.0, 620.0), listOf(305.0, 0.0), listOf(345.0, 0.0), listOf(0.0, 620.0))
        assertEquals(listOf(660.0, 600.0), two.books.map { it.seconds })
        assertEquals(listOf(300.0, 360.0, 600.0), two.bars.map { it.seconds })
    }

    @Test
    fun placesSurviveTheSystem() {
        val places = listOf(
            Place(Span.Year, 0, 120, 7, 20, lit = "a book:1", day = 20261101, months = setOf(202605, 202511)),
            Place(Span.Day, 20261201, hour = 0, book = "a book:1", page = 812, read = 20261130),
            Place(Span.Month, closed = true, months = emptySet()),
            Place(Span.Week)
        )
        assertEquals(places, places.map { Place.read(it.write()) })
        assertNull(Place.read(Place(Span.Week).write().replaceFirst("1", "9")))
        assertNull(Place.read("1\n2\n3"))
        assertNull(Place.read(""))
    }
}
