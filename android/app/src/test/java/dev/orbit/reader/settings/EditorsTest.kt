package dev.orbit.reader.settings

import dev.orbit.reader.data.ToolButton
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

/** What the editors of the settings do to their data: the buttons under a page, the names, the colours of the own page. */
class EditorsTest {
    private val usual = listOf(ToolButton.DayNight, ToolButton.Chapters, ToolButton.Search)

    @Test
    fun aButtonGoesOverTheLineAndBack() {
        val order = ToolOrder.of(usual)
        assertEquals(usual, order.shown)
        assertEquals(ToolButton.entries.size + 1, order.all.size)
        val more = order.sent(ToolButton.Sync)
        assertEquals(usual + ToolButton.Sync, more.shown)
        val less = more.sent(ToolButton.Chapters)
        assertEquals(listOf(ToolButton.DayNight, ToolButton.Search, ToolButton.Sync), less.shown)
        // It is the first of the others: whoever pressed by mistake finds it where he looks.
        assertEquals(ToolButton.Chapters, less.all[less.all.indexOf(null) + 1])
        assertEquals(less.shown + ToolButton.Chapters, less.sent(ToolButton.Chapters).shown)
    }

    @Test
    fun aFingerTakesAButtonAnywhere() {
        val order = ToolOrder.of(usual)
        assertEquals(listOf(ToolButton.Search, ToolButton.DayNight, ToolButton.Chapters), order.moved(2, 0).shown)
        // Down over the line it is not shown any more, up from below it is.
        assertEquals(listOf(ToolButton.Chapters, ToolButton.Search), order.moved(0, 3).shown)
        assertEquals(4, order.moved(5, 1).shown.size)
        // Nothing gets lost and nothing comes twice, wherever it goes, and the line cannot be taken.
        var now = order
        val random = java.util.Random(5)
        repeat(500) {
            now = now.moved(random.nextInt(now.all.size), random.nextInt(now.all.size))
            assertEquals(ToolButton.entries.toSet(), now.all.filterNotNull().toSet())
            assertEquals(ToolButton.entries.size + 1, now.all.size)
        }
        assertEquals(order, order.moved(3, 0))
        assertEquals(order, order.moved(-1, 4))
        assertEquals(emptyList<ToolButton>(), ToolOrder.of(emptyList()).shown)
        assertEquals(ToolButton.entries, ToolOrder.of(ToolButton.entries).shown)
    }

    @Test
    fun namesAreReadAndWrittenWithoutLoss() {
        val text = "Санни = Sunny\n# мои заметки\nКэсси=Cassie\nпросто строка\nИмя ="
        val names = NameList.read(text)
        assertEquals(listOf("Санни" to "Sunny", "Кэсси" to "Cassie", "Имя" to ""), names.rows.map { it.from to it.to })
        assertEquals(listOf("# мои заметки", "просто строка"), names.other)
        // The same pairs for the reader, also the word that is left out on purpose.
        assertEquals(parseReplacements(text), parseReplacements(names.write()))
        assertTrue("# мои заметки" in names.write())
        assertEquals("", NameList.read("").write())
    }

    @Test
    fun aHalfWrittenNameWaits() {
        val names = NameList.read("Санни = Sunny").let { it.copy(rows = it.rows + NameRow("", "")) }
        val half = names.typed(1, true, "Неф")
        assertEquals("Санни = Sunny", half.write())
        assertEquals("Санни = Sunny\nНеф = Neph", half.typed(1, false, "Neph").write())
        // The sign between both sides cannot be typed into one of them.
        assertEquals("Санни = Sunny", names.typed(0, false, "Sunny").write())
        // Emptying the right side by hand is a beginning, too, and no wish to leave the word out.
        assertEquals("", names.typed(0, false, "").write())
    }

    @Test
    fun loadedNamesAreNotWrittenOver() {
        // Names were read, then others came with a file: what was never typed must not come back.
        val draft = NamesDraft("Тоня = Tonya")
        draft.seen("Аркадий = Arkady")
        assertEquals(null, draft.taken())
        assertEquals(listOf("Аркадий"), draft.list.rows.map { it.from })
        // Whoever loads others while he writes has said that they shall replace his.
        draft.type(draft.list.typed(0, true, "Арк"))
        draft.seen("Петрович = Petrovich")
        assertEquals(null, draft.taken())
        assertEquals(listOf("Петрович"), draft.list.rows.map { it.from })
    }

    @Test
    fun typedNamesAreKeptOnce() {
        val draft = NamesDraft("Тоня = Tonya")
        assertEquals(null, draft.taken())
        draft.type(draft.list.typed(0, false, "Tonia"))
        assertEquals("Тоня = Tonia", draft.taken())
        // The settings hold it now: that is no news, and nothing has to be written again.
        draft.seen("Тоня = Tonia")
        assertEquals(null, draft.taken())
        // A row that is only begun stays on the page though it is not kept yet.
        draft.type(draft.list.copy(rows = draft.list.rows + NameRow("Неф", "")))
        assertEquals(null, draft.taken())
        draft.seen("Тоня = Tonia")
        assertEquals(2, draft.list.rows.size)
    }

    @Test
    fun pastedLinesBecomeRows() {
        val names = NameList(listOf(NameRow("", "")), emptyList())
        val pasted = names.typed(0, true, "Санни = Sunny\nКэсси = Cassie\n")
        assertEquals(listOf("Санни" to "Sunny", "Кэсси" to "Cassie"), pasted.rows.map { it.from to it.to })
        assertEquals("a b", names.typed(0, true, "a\nb").rows[0].from)
    }

    @Test
    fun coloursGoToTheSlidersAndBack() {
        for (argb in listOf(0xFFF2EEE6, 0xFF2A2A2A, 0xFFFFFFFF, 0xFF000000, 0xFF0F2A4A, 0xFFD9C7A3, 0xFF123456, 0xFFFF0000, 0xFF00FF01, 0xFF0100FE).map { it.toInt() }) {
            val back = Hsv.of(argb).argb
            for (shift in listOf(16, 8, 0)) assertTrue(hexOf(argb) + " " + hexOf(back), abs((argb shr shift and 255) - (back shr shift and 255)) <= 1)
        }
        assertEquals(0xFFFF0000.toInt(), Hsv(360f, 1f, 1f).argb)
        assertEquals(0xFFFF0000.toInt(), Hsv(0f, 1f, 1f).argb)
    }

    @Test
    fun aGreyColourKeepsThePlaceOfItsHue() {
        val blue = Hsv(220f, 0.6f, 0.5f)
        val grey = blue.copy(strong = 0f)
        assertEquals(220f, grey.towards(grey.argb).hue, 0f)
        val black = blue.copy(light = 0f).towards(0xFF000000.toInt())
        assertEquals(220f, black.hue, 0f)
        assertEquals(0.6f, black.strong, 0f)
        assertEquals(120f, blue.towards(0xFF00FF00.toInt()).hue, 0.01f)
    }

    @Test
    fun aCodeIsReadWhenItIsWhole() {
        assertEquals("F2EEE6" to 0xFFF2EEE6.toInt(), hexTyped("#f2eee6"))
        assertEquals("F2E" to null, hexTyped("f2e"))
        assertEquals("ABCDEF" to 0xFFABCDEF.toInt(), hexTyped("абв ABCDEF01"))
        assertEquals("00000A", hexOf(0xFF00000A.toInt()))
    }
}
