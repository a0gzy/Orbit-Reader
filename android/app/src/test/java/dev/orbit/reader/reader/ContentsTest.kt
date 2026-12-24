package dev.orbit.reader.reader

import dev.orbit.reader.core.ChapterInfo
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.TocItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ContentsTest {
    /** As the core hands the contents over: names of parts, those with a line below them that lies deeper, are not counted. */
    private fun book(toc: List<TocItem>, chapters: Int = 4): Outline {
        var number = 0u
        val lines = toc.mapIndexed { at, line ->
            val over = at + 1 < toc.size && toc[at + 1].level > line.level
            line.copy(over = over, number = if (over || line.title == "Начало") 0u else ++number)
        }
        return Outline("Маяк", "Лев Островский", "r", List(chapters) { ChapterInfo("Глава ${it + 1}", 100u, (it * 100).toULong()) }, lines, (chapters * 100).toULong())
    }

    @Test
    fun chaptersLieInTheirParts() {
        val lines = contentsOf(book(listOf(
            TocItem("Часть первая. Берег", 0u, 0u, 1u), TocItem("Глава 1. Маяк", 0u, 0u, 2u), TocItem("Глава 2. Паром", 1u, 0u, 2u),
            TocItem("Часть вторая", 2u, 0u, 1u), TocItem("Глава 3. Лёд", 2u, 0u, 2u), TocItem("Примечания", 3u, 50u, 1u),
        )))
        assertEquals(listOf(true, false, false, true, false, false), lines.map { it.over })
        // Counted from the highest line there is.
        assertEquals(listOf(0, 1, 1, 0, 1, 0), lines.map { it.deep })
        assertEquals(listOf("", "1", "2", "", "3", ""), lines.map { it.name.number })
        assertEquals(listOf("Часть первая. Берег", "Маяк", "Паром", "Часть вторая", "Лёд", "Примечания"), lines.map { it.name.name })
        assertEquals(0.875f, lines.last().share, 0.0001f)
        // A part and its first chapter begin at the same place: the reader is in the chapter.
        assertEquals(1, lineAt(lines, 0, 10))
        assertEquals(4, lineAt(lines, 2, 0))
    }

    @Test
    fun partsAreNotCountedAmongTheChapters() {
        val lines = contentsOf(book(listOf(TocItem("Берег", 0u, 0u), TocItem("Маяк", 0u, 0u, 1u), TocItem("Паром", 1u, 0u, 1u), TocItem("Море", 2u, 0u), TocItem("Лёд", 2u, 0u, 1u))))
        assertEquals(listOf("", "1", "2", "", "3"), lines.map { it.name.number })
        // Looked for by its name a part is found, too.
        assertEquals(listOf(3), sought(lines, "море").map { it.index })
    }

    @Test
    fun whatStandsBeforeTheFirstChapterIsNone() {
        val lines = contentsOf(book(listOf(TocItem("Начало", 0u, 0u), TocItem("Лёд", 1u, 0u), TocItem("Паром", 2u, 0u))))
        assertEquals(listOf("" to "Начало", "1" to "Лёд", "2" to "Паром"), lines.map { it.name.number to it.name.name })
        assertEquals(listOf(false, false, false), lines.map { it.over })
        assertEquals(listOf("1 из 2", "1 из 2", "2 из 2"), listOf(0, 1, 2).map { countedTo(lines, it) })
    }

    @Test
    fun countsTheChaptersOfTheList() {
        // A plain text is one chapter to the core, whatever its headings say.
        val text = contentsOf(book(listOf(TocItem("Дом у воды", 0u, 0u), TocItem("Глава 1", 0u, 20u, 1u), TocItem("Глава 2", 0u, 60u, 1u)), chapters = 1))
        assertEquals("1 из 2", countedTo(text, lineAt(text, 0, 5)))
        assertEquals("2 из 2", countedTo(text, lineAt(text, 0, 70)))
        assertEquals("1 из 4", countedTo(contentsOf(book(emptyList())), -1))
    }

    @Test
    fun withoutPartsNothingIsDeeper() {
        val told = contentsOf(book(listOf(TocItem("Глава 1", 0u, 0u), TocItem("Глава 2", 1u, 0u))))
        val none = contentsOf(book(emptyList()))
        assertTrue((told + none).none { it.over || it.deep > 0 })
        assertEquals(listOf("1", "2", "3", "4"), none.map { it.name.number })
    }
}
