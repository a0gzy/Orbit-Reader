package dev.orbit.reader.reader

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntOffset
import dev.orbit.reader.core.ChapterInfo
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.SearchHit
import dev.orbit.reader.core.TocItem
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.ToolButton
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the layers of the reader say and where they stand. */
class ReaderWordsOnScreenTest {
    private val outline = Outline(
        "Маяк", "", "r", listOf(ChapterInfo("Обложка", 10u, 0uL), ChapterInfo("Глава 1. Лёд", 990u, 10uL), ChapterInfo("Глава 12. Ветер", 1000u, 1000uL)),
        listOf(TocItem("Глава 1. Лёд", 1u, 0u), TocItem("Глава 2. Чужая лампа", 1u, 490u), TocItem("Глава 12. Ветер", 2u, 0u)), 2000uL,
    )

    @Test
    fun theContentsCountThePlacesInTheBook() {
        val entries = contentsOf(outline)
        assertEquals(listOf("1", "2", "12"), entries.map { it.name.number })
        assertEquals("Чужая лампа", entries[1].name.name)
        assertEquals(listOf(0.005f, 0.25f, 0.5f), entries.map { it.share })
        // Without a table of contents the chapters themselves stand there.
        assertEquals(listOf("Обложка", "Лёд", "Ветер"), contentsOf(outline.copy(toc = emptyList())).map { it.name.name })
    }

    @Test
    fun aPlaceBelongsToTheLineBeforeIt() {
        val entries = contentsOf(outline)
        // The cover stands before the first line; two lines begin in one chapter.
        assertEquals(listOf(-1, 0, 0, 1, 2, 2), listOf(0 to 5, 1 to 0, 1 to 489, 1 to 490, 2 to 0, 2 to 900).map { (chapter, offset) -> lineAt(entries, chapter, offset) })
    }

    @Test
    fun aChapterIsFoundByItsNumberOrAWord() {
        val entries = contentsOf(outline)
        fun found(typed: String) = sought(entries, typed).map { it.value.name.number }
        assertEquals(listOf("1", "2", "12"), found("  "))
        assertEquals(listOf("1", "12"), found("1"))
        assertEquals(listOf("12"), found("12"))
        // "ё" is "е", and small letters are large ones.
        assertEquals(listOf("1"), found("ЛЕД"))
        assertEquals(emptyList<String>(), found("маяк"))
        // The place in the whole list is kept: the open chapter is known by it.
        assertEquals(2, sought(entries, "ветер").single().index)
    }

    @Test
    fun foundPlacesStandUnderTheNamesOfTheirChapters() {
        fun hit(chapter: UInt) = SearchHit(chapter, 0u, "Глава $chapter", "", 0u, 0u, 0f)
        val lines = foundLines(listOf(hit(2u), hit(2u), hit(5u)))
        assertEquals(listOf("Глава 2", null, null, "Глава 5", null), lines.map { (it as? FoundLine.Of)?.section })
        assertEquals(listOf(0, 1, 2), lines.filterIsInstance<FoundLine.Place>().map { it.index })
        assertTrue(foundLines(emptyList()).isEmpty())
    }

    @Test
    fun theBarOfChosenWordsLiesBesideThem() {
        fun at(words: Rect) = besideWords(words, 300, 60, 1000, 700, 14, 8)
        assertEquals(IntOffset(350, 226), at(Rect(400f, 300f, 600f, 330f)))
        // On the first line there is no room above, so it goes below.
        assertEquals(IntOffset(8, 84), at(Rect(20f, 40f, 120f, 70f)))
        // At the right edge it stays inside of the window.
        assertEquals(692, at(Rect(960f, 300f, 990f, 330f)).x)
        // Words that fill the page leave no place: then it stands at the top.
        assertEquals(8, at(Rect(20f, 10f, 900f, 690f)).y)
    }

    @Test
    fun itSaysWhereThePlaceIsKept() {
        assertEquals("Сохранено на устройстве", kept(false, false, false, null).words)
        assertEquals("Обмен с Dropbox…", kept(true, true, false, "Синхронизировано в 12:40").words)
        assertEquals("Синхронизировано в 12:40", kept(true, false, false, "Синхронизировано в 12:40").words)
        assertFalse(kept(true, false, false, "Синхронизировано в 12:40").wrong)
        assertTrue(kept(true, false, true, "Войдите в Dropbox заново").wrong)
        assertTrue(kept(true, false, false, "Нет связи с Dropbox (12:40)").wrong)
        assertFalse(kept(true, false, false, null).wrong)
    }

    private val state = ToolState(auto = false, warm = false, eink = false, scroll = false, dark = true, lock = ScreenLock.Free, syncing = false)

    @Test
    fun everyButtonHasASignAndShortWords() {
        val states = listOf(state, state.copy(auto = true, warm = true, eink = true, scroll = true, dark = false, lock = ScreenLock.Portrait, syncing = true, found = 3))
        for (state in states) for (button in ToolButton.entries) {
            assertTrue("$button", toolWord(button, state).length in 3..10)
            assertTrue("$button", toolSentence(button, state).length > 4)
            // Only the device that turns is drawn in another way.
            assertTrue("$button", toolSign(button, state).isNotEmpty())
        }
        // What is switched on is lit.
        val lit = setOf(ToolButton.Auto, ToolButton.Filter, ToolButton.Eink, ToolButton.Scroll, ToolButton.Rotation, ToolButton.Sync, ToolButton.Search)
        assertEquals(lit, ToolButton.entries.filter { isOn(it, states[1]) }.toSet())
        assertEquals("Ночь", toolWord(ToolButton.DayNight, state.copy(dark = false)))
        // A tick stands only beside a switch, and never beside words that say the opposite.
        val orders = listOf("Выключить", "Остановить", "Разрешить", "Включить")
        for (button in ToolButton.entries.filter(::isSwitch)) for (state in states) assertFalse("$button", toolSentence(button, state).split(' ').first() in orders)
        assertEquals("Тёплый свет", toolSentence(ToolButton.Filter, states[1]))
        assertFalse(isSwitch(ToolButton.Search) || isSwitch(ToolButton.Sync) || isSwitch(ToolButton.DayNight))
    }

    @Test
    fun noWordOfAButtonIsLongerThanItsRoom() {
        // The bar is measured with all words a button may have: each of its states has to be among them.
        val states = listOf(state, state.copy(auto = true, warm = true, eink = true, scroll = true, dark = false, lock = ScreenLock.Landscape, syncing = true))
        for (button in ToolButton.entries) for (state in states) assertTrue("$button", toolWord(button, state) in toolWords(button))
    }

    @Test
    fun aLongMenuStandsInTwoColumnsOrShowsThatItGoesOn() {
        // Thirteen lines on a tablet, on a phone that lies, on a small one.
        assertEquals(0, firstColumn(13, 48, 720, 300, 1260))
        assertEquals(7, firstColumn(13, 48, 379, 300, 885))
        assertEquals(0, firstColumn(13, 48, 608, 300, 340))
        assertEquals(0, firstColumn(3, 48, 100, 300, 885))
        // What fits stays whole; of what does not a last line is seen going under the end.
        assertEquals(700, cutHeight(List(9) { 48 }, 6, 700))
        val high = cutHeight(List(13) { 48 }, 6, 608)
        assertTrue("$high", high <= 608 && (high - 6) % 48 == 38)
        // A thin line between two groups takes room of its own.
        assertEquals(6 + 7 * 48 + 59 * 4 / 5, cutHeight(List(13) { if (it == 7) 59 else 48 }, 6, 420))
    }

    @Test
    fun theToolsForChosenWordsFitIntoTheWindow() {
        val usual = listOf(58f, 63f, 33f, 64f)
        assertEquals(WordRow(9f, 64f, true), wordRow(usual, 395f))
        // Larger letters: closer together, and then without the cross.
        val large = usual.map { it * 1.3f }
        for ((words, room) in listOf(usual to 344f, large to 395f, large to 344f)) {
            val row = wordRow(words, room)
            assertTrue("$row", row.wide(words) <= room && row.least >= 48f)
        }
        assertFalse(wordRow(large, 344f).cross)
        // Nothing fits any more: then the row is pushed.
        assertEquals(WordRow(3f, 48f, false), wordRow(large, 200f))
    }

    @Test
    fun theButtonsStandCloserBeforeTheyHaveToBePushed() {
        val sizes = BarSizes(wide = List(7) { 100f }, words = listOf(34f, 40f, 55f, 41f, 34f, 26f, 28f))
        assertEquals(7 * 48f + 7f + 16f, sizes.narrowBar, 0.01f)
        assertEquals(48f, sizes.narrow(391f)[0], 0f)
        assertEquals(45f, sizes.narrow(345f)[0], 0f)
        assertEquals(42f, sizes.narrow(325f)[0], 0f)
        // Too many of them: each has its full width again, and the row is pushed.
        assertEquals(48f, sizes.narrow(250f)[0], 0f)
    }

    @Test
    fun theUpperLineGrowsWithTheLetters() {
        // 32 and 18 dp for its two rows, as they are measured, and a little air.
        assertEquals(58.2f, upperHigh(true, 1f), 0.1f)
        assertEquals(56f, upperHigh(false, 1f), 0.1f)
        assertEquals(73.3f, upperHigh(true, 1.3f), 0.1f)
    }
}
