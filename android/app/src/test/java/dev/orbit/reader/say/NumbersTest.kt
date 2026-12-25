package dev.orbit.reader.say

import dev.orbit.reader.stats.Span
import dev.orbit.reader.stats.briefWords
import dev.orbit.reader.stats.dayMonth
import dev.orbit.reader.stats.days
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.fullDay
import dev.orbit.reader.stats.hourRange
import dev.orbit.reader.stats.monthTitle
import dev.orbit.reader.stats.monthYear
import dev.orbit.reader.stats.onWeekday
import dev.orbit.reader.stats.percent
import dev.orbit.reader.stats.periodName
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.range
import dev.orbit.reader.stats.roughDuration
import dev.orbit.reader.stats.shortDay
import dev.orbit.reader.stats.shortWords
import dev.orbit.reader.stats.wordsParts
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Numbers, times and dates say in every language what they say in the program for Windows: text/tests/numbers.<language>.json. */
class NumbersTest {
    private val today = 20261222
    private val root = File(System.getProperty("orbit.root") ?: "../..")

    @After
    fun russianAgain() {
        Say.language = Language.Ru
    }

    /** What our functions say for the numbers of a row; null when the app has none that means the same. */
    private fun said(name: String, row: List<String>): String? {
        val number = row[0].toDouble()
        val whole = number.toInt()
        return when (name) {
            "grouped" -> grouped(whole.toLong())
            "decimal" -> decimal(number)
            "span" -> duration(whole * 60.0)
            "rough" -> roughDuration(whole)
            "seconds" -> duration(number)
            "percent" -> t("ui.percent", "n" to progress((number / 100).toFloat()))
            "share" -> percent(number)
            "days" -> days(whole)
            "day_month" -> dayMonth(whole, today)
            "full_day" -> fullDay(whole, today)
            "month_title" -> monthTitle(whole / 100)
            "month_year" -> monthYear(whole / 100, 0)
            "range" -> range(whole, row[1].toInt(), today)
            "hours" -> hourRange(whole, row[1].toInt() - whole)
            // The charts have a place after the comma longer, "12,4 тыс.", and in May "1 май"; the other names have nobody who says them.
            else -> null
        }
    }

    @Test
    fun `numbers and dates look as in the program for Windows`() {
        val there = Language.entries.filter { Say.has(it) }
        assertTrue("$there", there.containsAll(listOf(Language.Ru, Language.En)))
        for (language in there) {
            Say.language = language
            var rows = 0
            for (line in root.resolve("text/tests/numbers.${language.code}.json").readLines()) {
                val name = Regex("""^\s*"([a-z_]+)":""").find(line)?.groupValues?.get(1) ?: continue
                for (row in Regex("""\[([^\[\]]+)]""").findAll(line).map { cells(it.groupValues[1]) }) {
                    val told = said(name, row.dropLast(1)) ?: continue
                    assertEquals("$language $name $row", plain(row.last()), plain(told))
                    rows++
                }
            }
            assertTrue("$language $rows", rows > 30)
        }
    }

    /** What stands in a row [20, 23, "20–23 ч"]. */
    private fun cells(row: String): List<String> = Regex(""""([^"]*)"|[\d.]+""").findAll(row).map { found -> found.groupValues[1].ifEmpty { found.value } }.toList()

    private fun plain(text: String) = text.replace('\u202F', ' ').replace('\u00A0', ' ')

    @Test
    fun `English writes dates and large numbers its own way`() {
        Say.language = Language.En
        assertEquals("Tue, 22 December", plain(shortDay(today, today)))
        assertEquals("December 2026", plain(monthTitle(202612)))
        assertEquals("Today" to "Tuesday, 22 December", periodName(Span.Day, today, today).let { plain(it.title) to plain(it.detail) })
        assertEquals(listOf("940", "45.9k", "312k", "5.5M"), listOf(940L, 45_864, 312_124, 5_521_102).map(::shortWords))
        assertEquals("53,566" to "words", wordsParts(53_566).single().let { it.number to it.unit })
    }

    /** Its tables have the words for ten thousand and for a hundred million where the others have those for a thousand and a million. */
    @Test
    fun `Chinese counts in ten thousands`() {
        Say.language = Language.Zh
        assertEquals("9,999", shortWords(9_999))
        if (!Say.has(Language.Zh)) return
        for ((told, begins) in listOf(shortWords(45_864) to "4.6万", briefWords(390_112) to "39万", shortWords(250_000_000) to "2.5亿", briefWords(250_000_000) to "2.5亿"))
            assertTrue("$told, not $begins", plain(told).replace(" ", "").startsWith(begins))
    }

    @Test
    fun `a week has seven days in every list`() {
        for (language in Language.entries.filter { Say.has(it) }) {
            Say.language = language
            assertEquals(7, (20261221..20261227).map(::onWeekday).toSet().size)
            assertEquals(12, (1..12).map { monthYear(202600 + it, today) }.toSet().size)
        }
    }
}
