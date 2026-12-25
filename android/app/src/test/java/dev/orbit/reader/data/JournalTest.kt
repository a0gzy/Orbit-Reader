package dev.orbit.reader.data

import java.time.LocalDate
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Rule
import org.junit.Test

class JournalTest {
    @get:Rule val russian = RussianClock()

    private val day = LocalDate.of(2026, 12, 21)
    private fun line(hour: Int, minute: Int, words: String) = Line(russian.at(hour, minute, day), words)

    /** Time and words are two things from the beginning: nothing in the words can be taken for the time. */
    @Test
    fun aLineHasItsTimeBesideItsWords() {
        fun told(line: Line) = clock(line.at) to line.words
        assertEquals("12:40" to "Позиция отправлена: Маяк", told(line(12, 40, "Позиция отправлена: Маяк")))
        assertEquals("12:40" to "Без времени", told(line(12, 40, "Без времени")))
        assertEquals("12:41" to "Позиция синхронизирована с Dropbox · 12:40", told(line(12, 41, "Позиция синхронизирована с Dropbox · 12:40")))
        // Where there is one line for both a sign stands between them.
        assertEquals("12:40 · Позиция отправлена: Маяк", lineTold(line(12, 40, "Позиция отправлена: Маяк")))
        assertEquals("12:40 · Нет связи", lineTold(line(12, 40, "Нет связи")))
    }

    /** Whatever the device speaks, the clock is the same. */
    @Test
    fun theTimeHasAlwaysFourFigures() {
        val line = line(9, 12, "Позиция отправлена: Маяк, 34 %")
        assertEquals("09:12 · Позиция отправлена: Маяк, 34 %", lineTold(line))
        Locale.setDefault(Locale.forLanguageTag("es-ES"))
        assertEquals("09:12 · Позиция отправлена: Маяк, 34 %", lineTold(line))
    }

    @Test
    fun theNewestStandsFirst() {
        val log = listOf(line(9, 12, "Dropbox подключён"), line(12, 40, "Нет связи"), line(12, 41, "Позиция отправлена при сворачивании")).fold(emptyList(), ::noted)
        assertEquals(listOf("Позиция отправлена при сворачивании", "Нет связи", "Dropbox подключён"), log.map { it.words })
    }

    @Test
    fun theSameWithinOneMinuteStandsThereOnce() {
        val log = noted(emptyList(), line(12, 40, "Нет связи"))
        // One minute of the clock is meant, not sixty seconds: what is seen would be the same line twice.
        assertSame(log, noted(log, Line(log[0].at + 59_999, "Нет связи")))
        assertEquals(2, noted(log, Line(log[0].at + 60_000, "Нет связи")).size)
        assertEquals(2, noted(log, Line(log[0].at, "Dropbox подключён")).size)
        // Something else stands between them: then it happened again.
        val between = noted(log, Line(log[0].at, "Dropbox подключён"))
        assertEquals(listOf("Нет связи", "Dropbox подключён", "Нет связи"), noted(between, log[0]).map { it.words })
    }

    @Test
    fun theOldestGoWhenThereAreManyLines() {
        val log = (0..59).map { line(12, it, "Строка $it") }.fold(emptyList(), ::noted)
        assertEquals(40, log.size)
        assertEquals("Строка 59" to "Строка 20", log.first().words to log.last().words)
    }
}
