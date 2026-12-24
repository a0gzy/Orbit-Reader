package dev.orbit.reader.stats

import dev.orbit.reader.core.BookReport
import org.junit.Assert.assertEquals
import org.junit.Test

class BookStoryTest {
    private val today = 20261223

    private fun book(
        percent: Float, seconds: Double, words: Long, first: Int? = null, last: Int? = null, active: Int = 0, undated: Double = 0.0, speed: Int = 221,
    ) = BookReport(
        id = "b", title = "Книга", author = "", series = "", number = "", coverPath = null, onShelf = true, percent = percent,
        seconds = seconds, words = words.toULong(), wordsPerMinute = speed, firstDay = first?.toUInt(), lastDay = last?.toUInt(),
        activeDays = active.toUInt(), totalWords = 100_000uL, wordsLeft = 0uL, minutesLeft = null, finishDate = null, days = emptyList(),
        bestDay = null, hours = List(24) { 0.0 }, devices = emptyList(), undatedSeconds = undated, undatedWords = 0uL,
    )

    private fun plain(text: String) = text.replace(NBSP, " ").replace(THIN, " ")
    private fun told(book: BookReport) = plain(unmarked(bookStory(book, today)))
    private fun notes(book: BookReport, length: Long = 100_000, mapped: Boolean = length > 0) = bookNotes(book, length, mapped).map(::plain)

    @Test
    fun tellsAboutABookThatIsBeingRead() {
        val book = book(0.46f, 12_360.0, 45_753, 20261215, 20261223, 8)
        // Its time, its days and its speed stand in large figures above: here is what they leave out.
        assertEquals("Читаете с 15 декабря, прочитано 45 753 слова", told(book))
        assertEquals(emptyList<String>(), notes(book))
        // Begun today: "since today" would say nothing.
        assertEquals("Всего 200 слов", told(book(0.01f, 65.0, 200, 20261223, 20261223, 1, speed = 0)))
        // Begun in another year, that is said.
        assertEquals("Читаете с 30 декабря 2025, прочитано 45 753 слова", told(book(0.46f, 12_360.0, 45_753, 20251230, 20261223, 8)))
        // With reading from before the days were counted nobody knows when it began.
        assertEquals("Всего 45 753 слова", told(book(0.46f, 12_360.0, 45_753, 20261215, 20261223, 8, undated = 9000.0)))
    }

    @Test
    fun tellsHowLongAFinishedBookTook() {
        val book = book(0.999f, 32_520.0, 100_000, 20260927, 20261103, 24)
        assertEquals("Прочитана за 38 дней, с 27 сентября по 3 ноября, всего 100 000 слов", told(book))
        // In one day there is no "from" and "to".
        assertEquals("Всего 26 000 слов", told(book(1f, 7200.0, 26_000, 20261223, 20261223, 1)))
        // With reading from before the days were counted nobody knows when it began.
        assertEquals("Всего 100 000 слов", told(book(1f, 32_520.0, 100_000, 20261103, 20261105, 3, undated = 9000.0)))
    }

    @Test
    fun saysWhatIsMissingInTheNumbers() {
        assertEquals(listOf("Дни тогда ещё не считались. Графики появятся, когда вы продолжите."), notes(book(0.3f, 9000.0, 33_300, undated = 9000.0)))
        assertEquals(listOf("Дни тогда ещё не считались, поэтому графиков нет."), notes(book(1f, 9000.0, 99_000, undated = 9000.0)))
        assertEquals(
            listOf("Ещё до учёта по дням вы читали её 2 ч 30 мин, на графиках этого времени нет."),
            notes(book(0.4f, 12_000.0, 40_000, 20261220, 20261223, 3, undated = 9000.0))
        )
        assertEquals(
            listOf("До вашего места 62 000 слов, остальные прочитаны не в Orbit или пролистаны."),
            notes(book(0.62f, 3600.0, 14_000, 20261220, 20261223, 3))
        )
        assertEquals(listOf("Сколько времени ушло на эту книгу, здесь не записано."), notes(book(0.62f, 0.0, 0)))
        assertEquals(listOf("Текста книги на этом устройстве нет, поэтому карты глав и прогноза здесь не будет."), notes(book(0f, 0.0, 0), 0))
        // A book of pictures has chapters, but no words in them: its map is there, and that is enough.
        assertEquals(emptyList<String>(), notes(book(0f, 0.0, 0), 0, mapped = true))
        assertEquals("", told(book(0f, 0.0, 0)))
        assertEquals(emptyList<String>(), notes(book(0f, 0.0, 0)))
    }
}
