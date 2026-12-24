package dev.orbit.reader.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CoverGridTest {
    private fun books(range: IntRange) = range.map { Book("b$it", "Книга $it", "Автор", "", "", null, Way.Unread, 0f, 0, false, 40, null, null) }
    private val air = CardAir(arc = 22f, name = 42f) { _, _ -> 78f }
    private fun plan(groups: List<Group>, view: Float = 1208f, high: Float = 610f) = coversOf(groups, "Все книги", view, high, air)

    @Test
    fun fewBooksAreLargeAndAllOfThemAreSeenManyScroll() {
        for ((view, high, count) in listOf(Triple(1208f, 610f, 10), Triple(1208f, 610f, 11), Triple(1044f, 580f, 11), Triple(728f, 1000f, 11), Triple(1208f, 610f, 1))) {
            val plan = plan(listOf(Group("Серия", books(1..count))), view, high)
            assertTrue("$count in $view: ${plan.card} ${plan.high}", plan.high <= high && plan.card > 106f)
            assertTrue(plan.cells.all { it.x >= 0f && it.x + plan.card <= view + 0.1f })
        }
        val crowd = plan(listOf(Group("", books(1..60))))
        assertTrue(crowd.high > 610f && crowd.card <= 108f)
    }

    @Test
    fun noCoverLiesAloneInTheLastRow() {
        // With large letters ten books do not fit any more: nine and one would look as if something was missing.
        val large = CardAir(arc = 22f, name = 44f) { _, _ -> 118f }
        for (high in listOf(520f, 560f, 610f, 660f)) for (count in listOf(10, 11, 12, 19)) {
            val plan = coversOf(listOf(Group("Серия", books(1..count))), "Все книги", 1208f, high, large)
            val last = count - (count - 1) / plan.columns * plan.columns
            assertTrue("$count in $high: ${plan.columns} columns, $last in the last row", count <= plan.columns || last * 2 >= plan.columns)
        }
    }

    @Test
    fun onAPhoneThreeStandInARow() {
        for (view in listOf(320f, 350f, 371f)) {
            val plan = plan(listOf(Group("Серия", books(1..11))), view, 700f)
            assertEquals(3, plan.columns)
            assertEquals(view, plan.cells[2].x + plan.card, 0.1f)
            assertEquals(0f, plan.cells[3].x, 0.01f)
        }
    }

    @Test
    fun aGroupBreaksAtTheEndOfARowAndItsNameIsToldOnce() {
        val plan = plan(listOf(Group("Море", books(1..2)), Group("Город", books(3..13))))
        val columns = plan.columns
        assertEquals(listOf(Triple(0, 1, "Море"), Triple(2, columns - 1, "Город"), Triple(columns, 12, "Город")), plan.runs.map { Triple(it.first, it.last, it.name) })
        assertEquals(listOf(true, true, false), plan.runs.map { it.told })
        // A row in which no group begins needs less room above it.
        val first = plan.cells[0].y
        val second = plan.cells[columns].y
        assertEquals(42f, first, 0.01f)
        assertEquals(first + plan.card * 1.5f + 78f + 22f, second, 0.1f)
        // The rows stand in the middle.
        assertEquals(1208f, plan.cells[0].x + plan.cells[columns - 1].x + plan.card, 0.5f)
    }

    @Test
    fun aBookWithTwoTagsLiesThereTwice() {
        val both = books(1..3)
        val plan = plan(listOf(Group("Море", both), Group("Проза", both.take(1))))
        assertEquals(BookKey("b1", 1), plan.cells[3].key)
        assertEquals(0, plan.cells.indexOf(plan.find("b1")))
        assertTrue(plan(emptyList()).cells.isEmpty() && plan(listOf(Group("Пусто", emptyList()))).runs.isEmpty())
    }

    @Test
    fun aLongNameGetsSmallerLettersAndMoreLinesInsteadOfItsAuthor() {
        val width: (String) -> Float = { it.length * 0.5f }
        fun title(name: String, card: Float, letters: Float = 1f) = cardTitle(name, card, letters, width).let { Triple(it.size, it.lines, it.author) }
        assertEquals(Triple(17f, 1, true), title("Маяк", 130f))
        assertEquals(Triple(17f, 2, false), title("Северный маяк над озером", 130f))
        assertEquals(Triple(14.5f, 3, false), title("Тихий дом у самой реки и старый яблоневый сад", 130f))
        assertEquals(Triple(13.5f, 4, false), title("Повелитель сквозняков и другие смешные рассказы", 130f))
        // Larger letters of the system take more lines.
        assertEquals(2, title("Точка тишины", 115f, 1.3f).second)
        // A long word gets smaller letters and is not broken.
        assertEquals("Предназначение", cardTitle("Предназначение", 100f, 1f, width).text)
        assertTrue(cardTitle("Предназначение", 85f, 1f, width).let { it.size < 13f && it.text == "Предназначение" })
    }

    @Test
    fun aNameThatDoesNotFitEndsWithAWholeWord() {
        val width: (String) -> Float = { it.length * 0.5f }
        assertEquals("Точка тишины", cardTitle("Точка тишины", 118f, 1f, width).text)
        val long = "Краткая история почти всего на свете, рассказанная для тех, кто никогда не любил длинных книг"
        val lines = cardTitle(long, 118f, 1f, width).text.lines()
        assertEquals(4, lines.size)
        assertTrue(lines.last().endsWith("…"))
        // Every line has a little air: letters are drawn a hair wider than they are measured.
        assertTrue(lines.all { width(it) * 13.5f <= 118f * 0.985f })
        val words = long.split(' ')
        assertEquals(words.take(lines.joinToString(" ").split(' ').size), lines.joinToString(" ").dropLast(1).split(' '))
    }

    @Test
    fun anArcIsHighestInItsMiddleAndLiesOnItsEnds() {
        assertEquals(100f, bowAt(10f, 10f, 210f, 100f, 9f), 0.01f)
        assertEquals(91f, bowAt(110f, 10f, 210f, 100f, 9f), 0.01f)
        assertEquals(100f, bowAt(210f, 10f, 210f, 100f, 9f), 0.01f)
        assertEquals(100f, bowAt(5f, 5f, 5f, 100f, 9f), 0.01f)
    }
}
