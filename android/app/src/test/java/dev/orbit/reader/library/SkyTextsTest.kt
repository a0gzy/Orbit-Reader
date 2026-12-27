package dev.orbit.reader.library

import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.MapChapter
import dev.orbit.reader.stats.ChapterName
import org.junit.Assert.assertEquals
import org.junit.Test

class SkyTextsTest {
    private fun card(percent: Float, started: Boolean = percent > 0) =
        BookCard("b", "Хроники побережья. Том 1. Северный маяк", "Лев Островский", "EPUB", "", null, 4u, 1uL, started, percent, 0uL, "Хроники побережья", 1f, emptyList(), false, "", 0u)
    private val map = BookMap(listOf("Глава 1. Причал", "Глава 2. Сто двенадцать ступеней", "Глава 3. Лёд", "Глава 4. Весть").map { MapChapter(it, 6000u, 0u) }, 1u, 0.5f, 200)
    private fun plain(told: Told) = (listOf(told.line) + told.facts.map { "${it.figure} ${it.about}" }).map { it.replace('\u00A0', ' ') }

    @Test
    fun whatIsSaidAboutABookInEveryState() {
        fun told(book: Book, spot: Spot? = null) = plain(toldOf(book, OrbitPath(map, book.percent, book.way), spot))
        assertEquals(listOf("Глава 2. Сто двенадцать ступеней", "15 мин до конца главы", "1 ч 15 мин до конца книги"), told(bookOf(card(0.375f))))
        assertEquals(listOf("Ещё не начата", "4 главы", "2 ч чтения"), told(bookOf(card(0f))))
        assertEquals(listOf("Прочитана", "4 главы", "2 ч чтения"), told(bookOf(card(1f))))
        assertEquals(listOf("Глава 3. Лёд", "30 мин до конца главы", "1 ч до конца книги"), told(bookOf(card(0f)), Spot(2)))
        // In the last chapter both would be the same.
        assertEquals(listOf("Глава 4. Весть", "30 мин до конца книги"), told(bookOf(card(0.375f)), Spot(3)))
    }

    @Test
    fun fixedPagesShowTheCurrentAndTotalPagesWithoutAnEstimate() {
        val pages = BookMap((1..4).map { MapChapter(it.toString(), 0u, 0u) }, 1u, 0f, 200)
        for (format in listOf("PDF", "CBZ")) {
            val book = bookOf(card(0.25f).copy(format = format))
            val path = OrbitPath(pages, book.percent, book.way)
            val length = dev.orbit.reader.say.many("ui.page.count", 4)
            assertEquals(length, lengthOf(book, 0))
            for (spot in listOf(null, Spot(3))) {
                val page = dev.orbit.reader.say.t("ui.page", "n" to if (spot == null) 2 else 4)
                assertEquals(listOf(dev.orbit.reader.say.sentence(page), length.replace('\u00A0', ' ')), plain(toldOf(book, path, spot)))
            }
        }
    }

    @Test
    fun aBookInDropboxAndOneThatIsStillBeingRead() {
        val far = bookOf(remote("Город под отливом.epub", size = 2_400_000uL), null)
        assertEquals(listOf("Лежит в Dropbox", "2,4 МБ EPUB"), plain(toldOf(far, null, null)))
        assertEquals("Скачать", actOf(far, away = false))
        assertEquals("Скачиваем…", actOf(far, away = false, coming = true))
        assertEquals(Told(""), toldOf(bookOf(card(0.3f)), null, null))
        assertEquals("Город под отливом, в Dropbox", saidOf(far).replace('\u00A0', ' '))
    }

    @Test
    fun theLampSaysWhatItDoes() {
        assertEquals(listOf("Начать читать", "Читать дальше", "Читать снова", "Читать отсюда"), listOf(actOf(bookOf(card(0f)), false), actOf(bookOf(card(0.4f)), false), actOf(bookOf(card(1f)), false), actOf(bookOf(card(1f)), true)))
    }

    @Test
    fun theWayBackIsSaidAsOneSaysIt() {
        fun back(percent: Float, told: Int) = backOf(bookOf(card(percent)), told).replace('\u00A0', ' ')
        assertEquals(listOf("В начало", "Вернуться на 34 %", "Вернуться", "Вернуться"), listOf(back(0f, 0), back(0.34f, 34), back(1f, 100), back(0.004f, 0)))
    }

    /** On two lines neither a series is torn from its number nor a chapter from its name. */
    @Test
    fun whatStandsOnTwoLines() {
        val book = bookOf(card(0.4f))
        assertEquals("Лев Островский\n«Хроники побережья», книга\u00A01", originApart(book))
        assertEquals(null, originApart(bookOf(card(0.4f).copy(series = null, seriesIndex = null))))
        val path = OrbitPath(BookMap(listOf("Пролог", "Глава 3", "Глава 12. Сто двенадцать ступеней").map { MapChapter(it, 6000u, 0u) }, 0u, 0f, 200), 0f, Way.Unread)
        assertEquals(listOf("Пролог", "Глава\u00A03", "Глава\u00A012. Сто двенадцать ступеней"), (0..2).map(path::title))
        assertEquals(listOf(null, null, "Глава\u00A012\nСто двенадцать ступеней"), (0..2).map { chapterApart(path.name(it)) })
        // Nothing is cut out of a line: a name may look like a number with a name itself.
        assertEquals("Глава\u00A05\nГлава\u00A06. Лёд", chapterApart(ChapterName("5", "Глава\u00A06. Лёд")))
        assertEquals(null, chapterApart(ChapterName("", "Глава\u00A06. Лёд")))
    }

    /** Where no chapter is told there is none to be written on two lines. */
    @Test
    fun theLineKnowsWhichChapterItTellsOf() {
        fun told(book: Book, spot: Spot? = null) = toldOf(book, OrbitPath(map, book.percent, book.way), spot)
        assertEquals(ChapterName("2", "Сто двенадцать ступеней"), told(bookOf(card(0.375f))).chapter)
        assertEquals(ChapterName("3", "Лёд"), told(bookOf(card(0f)), Spot(2)).chapter)
        for ((line, one) in listOf("Прочитана" to told(bookOf(card(1f))), "Ещё не\u00A0начата" to told(bookOf(card(0f))), "" to Told(""))) {
            assertEquals(line, one.line)
            assertEquals(null, chapterApart(one.chapter))
        }
    }

    @Test
    fun neighboursTellTheirNumberNameAndState() {
        assertEquals("Книга 1, Северный маяк, 40 %", saidOf(bookOf(card(0.4f))).replace('\u00A0', ' '))
        assertEquals(listOf("Не начата", "Прочитана"), listOf(stateOf(bookOf(card(0f))), stateOf(bookOf(card(1f)))).map { it.replace('\u00A0', ' ') })
    }
}
