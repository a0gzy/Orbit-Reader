package dev.orbit.reader.library

import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.library.BarPlan.AddAs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BarsTest {
    @Test
    fun aFilterLeavesOneStateAndComesBackToAll() {
        var shown = listOf(true, true, true)
        fun press(which: Int): List<Boolean> { shown = onlyThese(shown, which); return shown }
        assertEquals(listOf(false, true, false), press(1))
        assertEquals(listOf(true, true, false), press(0))
        assertEquals(listOf(true, false, false), press(1))
        assertEquals(listOf(true, true, true), press(0))
        assertEquals(listOf(true, false, false), press(0))
        assertEquals(listOf(true, true, false), press(1))
        assertEquals(listOf(true, true, true), press(2))
    }

    private fun bar(
        room: Float, right: Float = room, scene: Scene = Scene.Wide, small: Boolean = false, cloud: Boolean = true, letters: Float = 1f, status: Float = 190f, urgent: Boolean = false,
    ) =
        barPlan(room, right, scene, small, cloud, 72f * letters, 230f * letters, 142f * letters, status * letters, urgent)

    @Test
    fun onAWideScreenTheFieldAndTheButtonStandRightOfTheOrbit() {
        val large = bar(1208f, 533f)
        assertTrue(large.name && large.tabs && large.field && large.lock && large.settings)
        assertEquals(AddAs.Words, large.add)
        // While somebody types the button gives its words to the field, so the field does not get over the orbit.
        assertTrue("${large.grows}", large.grows in 80f..110f)
        // The words of the exchange would lie over the orbit.
        assertEquals(false, large.status)
        val small = bar(1028f, 446f)
        assertTrue(small.field)
        assertEquals(AddAs.Sign, small.add)
        // There is nothing to give: it takes only what is free.
        assertTrue("${small.grows}", small.grows <= 446f - 226f - 4 * 48f + 1f)
        assertTrue(bar(1700f, 1000f).status)
        // When Dropbox asks to sign in again the button gives way to it.
        val asks = bar(1208f, 533f, status = 100f, urgent = true)
        assertTrue(asks.status && asks.field)
        assertEquals(AddAs.Sign, asks.add)
        // On a tablet held upright search is a sign, or it would stand close to the names of the pages.
        assertEquals(false, bar(728f, scene = Scene.Tall).field)
    }

    @Test
    fun aPhoneKeepsSearchStatisticsDropboxAndAMenu() {
        val phone = bar(393f, scene = Scene.Phone)
        assertEquals(BarPlan(name = true, tabs = false, field = false, add = AddAs.Sign, status = false, lock = false, settings = false, stats = true, tools = false), phone)
        // The shelf has no line of its own there: it needs a button, and new books go into the menu.
        val tiny = bar(342f, scene = Scene.Phone, small = true)
        assertTrue(tiny.tools && tiny.add == AddAs.Menu)
        // Rather without the name of the program than one over the other.
        assertEquals(false, bar(318f, scene = Scene.Phone, letters = 1.3f).name)
    }

    @Test
    fun theToolsTakeAsManyWordsAsFit() {
        fun plan(room: Float, phone: Boolean = false) = toolsPlan(room, phone, groups = 604f, rare = 160f, more = 62f, cloud = 130f, states = 410f, signs = 190f, order = 160f)
        assertEquals(ToolsPlan.Whole, plan(1360f))
        assertEquals(ToolsPlan.Signs, plan(1208f))
        assertEquals(ToolsPlan.Few, plan(1044f))
        assertEquals(ToolsPlan.Least, plan(960f))
        assertEquals(ToolsPlan.Scrolls, plan(728f))
        assertEquals(ToolsPlan.Line, plan(411f, phone = true))
    }

    @Test
    fun theLineOfAPhoneEndsInTheMiddleOfAWord() {
        val words = listOf(65f, 41f, 50f, 29f, 72f, 50f, 53f)
        for (letters in listOf(1f, 1.15f, 1.3f)) for (screen in listOf(360f, 384f, 393f, 411f, 430f, 480f)) {
            val room = screen - 98f
            val gap = lineGap(words.map { it * letters }, 6f, room)
            var x = 6f
            val cut = words.map { it * letters }.firstNotNullOfOrNull { word -> (x + 14f).let { from -> x = from + word + 14f + gap; if (room > from && room < from + word) (room - from) to word else null } }
            // Enough of it is seen before the line has faded, and one sees that it goes on.
            assertTrue("$screen at $letters: gap $gap, $cut", cut != null && cut.first >= 10f && cut.second - cut.first >= 3.9f && gap <= 22f)
        }
        // On a phone that lies the line begins under the names of the groups, a little to the left of its own edge.
        val low = lineGap(words, -10f, 247f)
        var x = -10f
        assertTrue("$low", words.any { word -> (x + 14f).let { from -> x = from + word + 14f + low; 247f >= from + 10f && 247f <= from + word - 3.9f } })
        // Nothing helps where everything fits.
        assertEquals(0f, lineGap(listOf(20f, 20f), 6f, 400f), 0f)
    }

    @Test
    fun theShelfIsCalledByWhatWasChosenFromIt() {
        val all = listOf(true, true, true)
        assertEquals("Все книги", shelfName(ShelfGroup.ALL, all, onlyCloud = false))
        assertEquals("Избранное", shelfName(ShelfGroup.FAVORITES, all, onlyCloud = false))
        assertEquals("Прочитанные", shelfName(ShelfGroup.ALL, listOf(false, false, true), onlyCloud = false))
        assertEquals("Читаю, прочитанные", shelfName(ShelfGroup.SERIES, listOf(false, true, true), onlyCloud = false))
        assertEquals("Избранное, неначатые", shelfName(ShelfGroup.FAVORITES, listOf(true, false, false), onlyCloud = false))
        assertEquals("Только в Dropbox", shelfName(ShelfGroup.ALL, listOf(false, false, true), onlyCloud = true))
    }

    @Test
    fun theSignOfDropboxTellsHowItGoes() {
        assertEquals(Exchange.Off, exchangeOf(signedIn = false, syncing = false, refused = false))
        assertEquals(Exchange.Refused, exchangeOf(signedIn = true, syncing = true, refused = true))
        assertEquals(Exchange.Running, exchangeOf(signedIn = true, syncing = true, refused = false))
        assertEquals(Exchange.Failed, exchangeOf(signedIn = true, syncing = false, refused = false, failed = true))
        assertEquals(Exchange.Fine, exchangeOf(signedIn = true, syncing = false, refused = false))
        assertNull(statusWords(Exchange.Off, "Синхронизировано"))
        assertEquals("Войти заново", statusWords(Exchange.Refused, null))
        assertEquals("Синхронизировано в 12:40", statusWords(Exchange.Fine, "Синхронизировано в 12:40"))
        assertNull(statusWords(Exchange.Fine, "Позиция планшета принята: Тысяча звёзд над озером, 71 %"))
    }

    @Test
    fun theMenuOffersWhatCanBeDoneWithABook() {
        val here = bookOf(
            BookCard(
                id = "a", title = "Маяк", author = "Лев Островский", format = "EPUB", description = "", coverPath = null, chapters = 21u, size = 1uL, started = false, percent = 0f,
                updatedAt = 0uL, series = null, seriesIndex = null, tags = emptyList(), favorite = false, category = "", rating = 0u.toUByte(),
            )
        )
        val waits = bookOf(RemoteBook(name = "Маяк.epub", size = 2_400_000uL, rev = "", contentHash = null, serverModified = "", bookId = null), null)
        val done = ArrayList<String>()
        val hands = Hands(read = { _, _ -> done += "read" }, remove = { done += "remove" }, fetch = { _, opens -> done += if (opens) "fetch and read" else "fetch" })
        val lines = menuOf(here, hands)
        assertEquals(listOf("Читать", "О книге", "Информация", "В избранное", "Убрать с полки"), lines.map { it.words })
        // What cannot be undone at once stands apart and looks different.
        assertTrue(lines.last().apart && lines.last().wrong && lines.count { it.wrong } == 1)
        lines.first().action()
        // Into Dropbox only for somebody who is signed in.
        assertTrue(menuOf(here, Hands(upload = {})).any { it.words == "Сохранить в Dropbox" })
        val other = menuOf(waits, hands)
        assertEquals(listOf("Скачать и читать", "Только скачать", "Все файлы в Dropbox", "Убрать с полки"), other.map { it.words })
        assertEquals("2,4 МБ", other.first().hint!!.replace('\u00A0', ' '))
        (other.take(2) + other.last()).forEach { it.action() }
        assertEquals(listOf("read", "fetch and read", "fetch", "remove"), done)
    }

    @Test
    fun itIsToldWhatHidesTheBooks() {
        assertEquals(Unseen.Search, unseenBecause("маяк", ShelfGroup.FAVORITES))
        assertEquals(Unseen.Favorites, unseenBecause(" ", ShelfGroup.FAVORITES))
        assertEquals(Unseen.Filters, unseenBecause("", ShelfGroup.SERIES))
        // There are favourites, a filter hides them: then nobody has to be told how to mark one.
        assertEquals(Unseen.Filters, unseenBecause("", ShelfGroup.FAVORITES, liked = true))
        assertEquals(Unseen.Search, unseenBecause("маяк", ShelfGroup.FAVORITES, liked = true))
    }

    @Test
    fun whatABookIsInWords() {
        fun book(way: Way, percent: Float = 0f, stars: Int = 0, title: String = "Маяк", chapters: Int = 21) =
            Book("a", title, "Лев Островский", "Хроники", "2", null, way, percent, stars, false, chapters, null, null)
        assertEquals("Маяк, Лев Островский, «Хроники», книга 2, прочитано 34 %", spoken(book(Way.Reading, 0.34f)).replace('\u00A0', ' '))
        assertEquals("Маяк, Лев Островский, «Хроники», книга 2, прочитана, оценка 4", spoken(book(Way.Finished, 1f, 4)))
        assertEquals("21 глава", lengthOf(book(Way.Unread)).replace('\u00A0', ' '))
        assertEquals("21 глава, 19 ч", lengthOf(book(Way.Unread), 1150).replace('\u00A0', ' '))
        assertEquals("21 глава, 2 ч 40 мин", lengthOf(book(Way.Unread), 163).replace('\u00A0', ' '))
        assertEquals("3 ч", lengthOf(book(Way.Unread, chapters = 0), 180).replace('\u00A0', ' '))
        assertEquals("", lengthOf(book(Way.Unread, chapters = 0)))
    }
}
