package dev.orbit.reader.library

import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.BookEdit
import dev.orbit.reader.core.BookInfo
import dev.orbit.reader.say.Language
import dev.orbit.reader.say.Say
import dev.orbit.reader.stats.NBSP
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BookInfoTest {
    private val card = BookCard(
        "1", "Северный маяк", "Лев Островский", format = "EPUB", description = "", coverPath = null, chapters = 34u, size = 12_340_000uL, started = true, percent = 0.34f,
        updatedAt = 0uL, series = "Хроники побережья", seriesIndex = 2.5f, tags = listOf("море", "проза"), favorite = true, category = "Любимые", rating = 4u,
    )
    private val info = BookInfo(card, "Маяк", "Островский", null, null, "mayak.epub", 1uL, 13_380.0, 51_200uL)

    @Test
    fun theFieldsBeginWithWhatIsThere() {
        assertEquals(BookEdit("Северный маяк", "Лев Островский", "Хроники побережья", "2,5", "море, проза", true, "Любимые", 4u), card.asEdit())
        val bare = card.copy(series = null, seriesIndex = null, tags = emptyList())
        assertEquals("" to "", bare.asEdit().let { it.series to it.seriesIndex })
        assertEquals("", bare.asEdit().tags)
    }

    private val authors = listOf("Вера Ланская", "Лев Островский", "Марта Линд", "Нина Волкова")

    @Test
    fun offersWhatGoesOn() {
        // An empty field offers everything there is.
        assertEquals(authors, suggestions(authors, "", list = false))
        // What begins with it stands before what only has it somewhere.
        assertEquals(listOf("Лев Островский", "Вера Ланская", "Марта Линд", "Нина Волкова"), suggestions(authors, "л", list = false))
        assertEquals(listOf("Вера Ланская"), suggestions(authors, "лан", list = false))
        assertEquals(listOf("Нина Волкова"), suggestions(authors, "волк", list = false))
        assertTrue(suggestions(authors, "Ким", list = false).isEmpty())
        // A whole name stands there: it may be exchanged for another one, and is not offered itself.
        assertEquals(authors - "Марта Линд", suggestions(authors, "марта линд", list = false))
        assertEquals(12, suggestions(List(30) { "Автор $it" }, "", list = false).size)
    }

    @Test
    fun offersTagsOneByOne() {
        val tags = listOf("город", "звёзды", "море", "проза")
        assertEquals(tags, suggestions(tags, "", list = true))
        assertEquals(listOf("город", "звёзды", "проза"), suggestions(tags, "море, ", list = true))
        assertEquals(listOf("проза"), suggestions(tags, "Море, пр", list = true))
        // The last one is whole already: the next one may follow, with or without a comma.
        assertEquals(listOf("город", "звёзды"), suggestions(tags, "море, проза", list = true))
        // One nobody has used before is only a piece for as long as nobody knows better.
        assertTrue(suggestions(tags, "море, зима", list = true).isEmpty())
        // What counts is the place where one types, and not the end of the list.
        assertEquals(listOf("город"), suggestions(tags, "г, море", list = true, cursor = 1))
        assertEquals(listOf("звёзды"), suggestions(tags, "море, зв, проза", list = true, cursor = 8))
    }

    @Test
    fun takesWhatWasPressed() {
        val tags = listOf("город", "звёзды", "море", "проза")
        assertEquals("Марта Линд" to 10, taken(authors, "ма", "Марта Линд", list = false))
        assertEquals("Марта Линд" to 10, taken(authors, "Лев Островский", "Марта Линд", list = false))
        // One types on behind the comma.
        assertEquals("проза, " to 7, taken(tags, "пр", "проза", list = true))
        assertEquals("море, проза, " to 13, taken(tags, "море,пр", "проза", list = true))
        assertEquals("море, проза, " to 13, taken(tags, " море , , пр", "проза", list = true))
        // What is whole is not lost.
        assertEquals("море, проза, город, " to 20, taken(tags, "море, проза", "город", list = true))
        assertEquals("новое, город, " to 14, taken(tags, "новое, ", "город", list = true))
        // Nor what stands behind the cursor.
        assertEquals("море, звёзды, проза" to 14, taken(tags, "море, зв, проза", "звёзды", list = true, cursor = 8))
    }

    @Test
    fun aCommaTooManyIsNoTag() {
        assertEquals(listOf("море", "проза"), namesIn(" море ,, проза, "))
        assertTrue(namesIn(" , ").isEmpty())
    }

    @Test
    fun namesWhatWasChanged() {
        val was = card.asEdit()
        assertTrue(changesOf(was, was).isEmpty())
        assertEquals(listOf("название", "теги", "оценка"), changesOf(was, was.copy(title = "Маяк", tags = "море", rating = 5u)))
    }

    @Test
    fun tellsOnlyWhatIsKnown() {
        val all = knownOf(info, "2 декабря 2026 г.").associate { it.about to it.value }
        assertEquals("34$NBSP%", all["Прочитано"])
        assertEquals("3${NBSP}ч 43${NBSP}мин".replace(" ", NBSP), all["Время чтения"]!!.replace(" ", NBSP))
        assertEquals("51 200".replace(' ', '\u00a0'), all["Прочитано слов"]!!.replace(' ', '\u00a0').replace('\u202f', '\u00a0'))
        assertEquals("34${NBSP}главы", all["Длина"])
        assertEquals("EPUB, 12,3${NBSP}МБ", all["Файл"])
        assertEquals("mayak.epub", all["Имя файла"])
        assertEquals("2 декабря 2026 г.", all["Добавлена"])
        assertEquals(null, all["Повреждено"])
        assertEquals("2${NBSP}главы из${NBSP}36", knownOf(info.copy(card = card.copy(missing = 2u)), "").first { it.about == "Повреждено" }.value)
        val new = knownOf(info.copy(card = card.copy(started = false, percent = 0f, chapters = 0u), filename = "", readingSeconds = 20.0, wordsRead = 0uL), "")
        assertEquals(listOf("Файл"), new.map { it.about })
    }

    @Test
    fun tellsOfChaptersThatCannotBeRead() {
        assertEquals(null, damageOf(card))
        assertEquals("1${NBSP}глава из${NBSP}35 не${NBSP}читается", damageOf(card.copy(missing = 1u)))
        assertEquals("3${NBSP}главы из${NBSP}37 не${NBSP}читаются", damageOf(card.copy(missing = 3u)))
        // Chapters that are cut into many files, and a file more than chapters: the cover.
        assertEquals("6${NBSP}частей из${NBSP}126 не${NBSP}читаются", damageOf(card.copy(missing = 6u, chapters = 30u, files = 120u)))
        assertEquals("1${NBSP}глава из${NBSP}36 не${NBSP}читается", damageOf(card.copy(missing = 1u, files = 35u)))
    }

    @Test
    fun saysWhatRemovingDoes() {
        assertTrue("останется" in removalWords("Маяк", delete = false))
        assertFalse("удалена" in removalWords("Маяк", delete = false))
        assertTrue("удалена" in removalWords("Маяк", delete = true) && "закладки" in removalWords("Маяк", delete = true))
        assertTrue(removalWords("Маяк", delete = true).startsWith("«Маяк»"))
    }

    /** A heart is saved together with everything else about the book: a rounded number would be written with it, and a blank in it is no number at all. */
    @Test
    fun theNumberOfAVolumeStaysWhatItIs() {
        assertEquals(listOf("2", "2,5", "2,25", "1,01", "12,75", "0", "1000", "2024"), listOf(2f, 2.5f, 2.25f, 1.01f, 12.75f, 0f, 1000f, 2024f).map(::numberTyped))
        // One types it as the language writes it; the core takes both.
        Say.language = Language.En
        try {
            assertEquals(listOf("2.25", "1000"), listOf(2.25f, 1000f).map(::numberTyped))
        } finally {
            Say.language = Language.Ru
        }
    }
}
