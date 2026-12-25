package dev.orbit.reader.stats

import dev.orbit.reader.core.BookReport
import dev.orbit.reader.say.Language
import dev.orbit.reader.say.Say
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BookHeadTest {
    private fun book(percent: Float, seconds: Double, days: Int, speed: Int = 230, undated: Double = 0.0) = BookReport(
        "1", "Северный маяк", "Лев Островский", "", "", null, true, percent, seconds, 1000uL, speed, null, null, days.toUInt(), 0uL, 0uL, null, null, emptyList(), null,
        List(24) { 0.0 }, emptyList(), undated, 0uL,
    )

    private fun facts(book: BookReport, chapters: Int = 34, whole: Int = 500, left: Int = 330) = bookFacts(book, chapters, whole, left).map { "${it.value} ${it.about}".replace(NBSP, " ") }

    @Test
    fun aBookThatIsReadTellsItsTime() {
        assertEquals(listOf("3 ч 26 мин за 8 дней", "5 ч 30 мин осталось", "230 слов в минуту"), facts(book(0.34f, 12_360.0, 8)))
        // Reading without days: "for 2 days" would be too few.
        assertEquals("3 ч 26 мин прочитано", facts(book(0.34f, 12_360.0, 2, undated = 9000.0))[0])
    }

    @Test
    fun aNewBookTellsItsLength() {
        assertEquals(listOf("34 главы", "8 ч 20 мин на всю книгу"), facts(book(0f, 0.0, 0, speed = 0)))
        // One chapter is no number to tell, and nobody can guess the time without a speed.
        assertTrue(facts(book(0f, 0.0, 0, speed = 0), chapters = 1, whole = 0, left = 0).isEmpty())
    }

    /** The number of the chapters is drawn apart from its word: together they are one phrase of the table, in every language. */
    @Test
    fun aNumberStandsOverItsWord() {
        fun chapters(count: Int) = bookFacts(book(0f, 0.0, 0, speed = 0), count, 0, 0).single()
        assertEquals(listOf(BookFact("21", "глава"), BookFact("34", "главы"), BookFact("1200", "глав")), listOf(21, 34, 1200).map(::chapters))
        Say.language = Language.En
        try {
            assertEquals(listOf(BookFact("34", "chapters"), BookFact("1200", "chapters")), listOf(34, 1200).map(::chapters))
        } finally {
            Say.language = Language.Ru
        }
    }

    @Test
    fun aFinishedBookHasNothingLeft() {
        assertEquals(listOf("3 ч 26 мин за 8 дней", "34 главы", "230 слов в минуту"), facts(book(0.998f, 12_360.0, 8), left = 0))
        assertEquals("Читать снова", readingWords(0.998f))
        assertEquals("Читать дальше", readingWords(0.34f))
        assertEquals("Начать читать", readingWords(0f))
    }

    @Test
    fun tenMinutesMakeASpeed() {
        // Whoever has leafed through a few pages reads 1 800 words in a minute, and is told nothing about it.
        assertEquals(listOf("2 мин за 1 день", "5 ч 30 мин осталось"), facts(book(0.01f, 120.0, 1, speed = 1800)))
        assertEquals("230 слов в минуту", facts(book(0.05f, 600.0, 1)).last())
        assertEquals(0 to 230, toldSpeed(599.0, 230) to toldSpeed(600.0, 230))
    }

    @Test
    fun aPlaceFromElsewhereHasNoTimeOfItsOwn() {
        // The place came with the exchange, not a minute was counted here.
        assertEquals(listOf("5 ч 30 мин осталось", "34 главы"), facts(book(0.34f, 0.0, 0, speed = 0)))
    }

    // ---- The letters on the back of a book.

    @Test
    fun largeLettersOnThickBacks() {
        for (tall in listOf(20f, 28f, 42f, 58f, 84f, 108f)) for (under in listOf(true, false)) {
            val sizes = titleSizes(tall, under, narrow = false)
            assertTrue("$tall $under", sizes.isNotEmpty())
            // All lines and what stands under them fit onto the back; the last try is the least that can be read.
            for ((size, lines) in sizes.dropLast(1)) assertTrue("$tall: $size x $lines", size * lines * 1.17f <= tall - (if (under) 31f else 9f) + 0.1f)
            assertTrue(sizes.all { it.first in 15f..27f })
        }
        assertTrue(titleSizes(84f, true, false).first().first > titleSizes(42f, false, false).last().first)
    }
}
