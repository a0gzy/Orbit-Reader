package dev.orbit.reader.library

import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.core.ShelfGroup
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MergeTest {
    private fun here(id: String, series: String = "", number: Float? = null, author: String = "Лев Островский") = bookOf(
        BookCard(
            id = id, title = id, author = author, format = "EPUB", description = "", coverPath = null, chapters = 10u, size = 1uL, started = false, percent = 0f, updatedAt = 0uL,
            series = series.ifEmpty { null }, seriesIndex = number, tags = emptyList(), favorite = false, category = "", rating = 0u.toUByte()
        )
    )

    private fun ghost(name: String, series: String? = null, number: Float? = null) = bookOf(
        RemoteBook(name = "$name.epub", size = 1uL, rev = "", contentHash = null, serverModified = "", bookId = null),
        RemotePeek(title = name, author = "Лев Островский", series = series, seriesIndex = number, coverPath = null)
    )

    private fun names(groups: List<Group>) = groups.map { group -> group.name + ": " + group.books.joinToString(" ") { it.title } }

    @Test
    fun aVolumeStandsAtItsPlaceInTheSeries() {
        val shelf = listOf(Group("Хроники", listOf(here("a", "Хроники", 1f), here("c", "Хроники", 10f))), Group("Без серии", listOf(here("x"))))
        val all = withGhosts(shelf, listOf(ghost("b", "Хроники", 2.5f), ghost("z", "Хроники", 11f), ghost("y")), ShelfGroup.SERIES)
        assertEquals(listOf("Хроники: a b c z", "Без серии: x y"), names(all))
    }

    @Test
    fun aNewSeriesStandsWhereItsNameBelongs() {
        val shelf = listOf(Group("Том 2", listOf(here("a", "Том 2", 1f))), Group("Без серии", listOf(here("x"))))
        val all = withGhosts(shelf, listOf(ghost("b", "Том 10", 1f), ghost("c", "Альфа", 1f)), ShelfGroup.SERIES)
        assertEquals(listOf("Альфа: c", "Том 2: a", "Том 10: b", "Без серии: x"), names(all))
        assertEquals(listOf("Б: c", "Без серии: y"), names(withGhosts(emptyList(), listOf(ghost("y"), ghost("c", "Б", 1f)), ShelfGroup.SERIES)))
    }

    /** Files that know no series: only their titles do. */
    @Test
    fun titlesTellTheSeries() {
        val (one, two, ten, lone) = named(listOf(here("Северный путь. Том 1. Первый лёд"), here("Северный путь. Том 2. Долгая ночь"), here("Северный путь. Том 10. Возвращение"), here("Маяк")))
        assertEquals(listOf("Северный путь" to "1", "Северный путь" to "2", "Северный путь" to "10", "" to ""), listOf(one, two, ten, lone).map { it.series to it.number })
        assertEquals("Долгая ночь", two.name)
        assertEquals("Лев Островский. «Северный путь», книга\u00A02", two.origin)
        assertEquals("Северный путь" to 10f, ten.face.let { it.series to it.number })
        val shelf = listOf(Group("Хроники", listOf(here("a", "Хроники", 1f))), Group("Без серии", listOf(ten, lone, one, two)))
        assertEquals(listOf("Северный путь: 1 2 10", "Хроники: 1", "Без серии: "), withGhosts(shelf, emptyList(), ShelfGroup.SERIES).map { group -> group.name + ": " + group.books.joinToString(" ") { it.number } })
        // Nothing of it when the shelf is divided in another way.
        assertEquals(shelf, withGhosts(shelf, emptyList(), ShelfGroup.AUTHOR))
        // All of them volumes: nobody is left without a series.
        assertEquals(listOf("Северный путь"), withGhosts(listOf(Group("Без серии", listOf(two, one))), emptyList(), ShelfGroup.SERIES).map { it.name })
    }

    /** One volume was given another series by hand: the others whose titles begin like its own go with it. */
    @Test
    fun aSeriesNamedByHandCountsForAll() {
        val books = named(listOf(here("Северный путь. Том 1. Первый лёд", "North Way", 1f), here("Северный путь. Том 2. Долгая ночь"), here("Северный путь. Том 3. Берега", "Другое", 7f)))
        assertEquals(listOf("North Way" to "1", "North Way" to "2", "Другое" to "7"), books.map { it.series to it.number })
        val same = here("a", "Хроники", 1f)
        assertTrue(named(listOf(same)).single() === same)
    }

    @Test
    fun theyHaveNoStarsAndNobodyLikesThemYet() {
        val shelf = listOf(Group("Избранное", listOf(here("a"))))
        assertEquals(shelf, withGhosts(shelf, listOf(ghost("b")), ShelfGroup.FAVORITES))
        assertEquals(listOf("★★★★★: a", "Без оценки: b"), names(withGhosts(listOf(Group("★★★★★", listOf(here("a")))), listOf(ghost("b")), ShelfGroup.RATING)))
        assertEquals(listOf(": a b"), names(withGhosts(listOf(Group("", listOf(here("a")))), listOf(ghost("b")), ShelfGroup.ALL)))
        assertEquals(listOf("EPUB: a b"), names(withGhosts(listOf(Group("EPUB", listOf(here("a")))), listOf(ghost("b")), ShelfGroup.FORMAT)))
        val packed = bookOf(RemoteBook("c.fb2.zip", 1uL, "", null, "", null), null)
        assertEquals(listOf("EPUB: a", "FB2: c"), names(withGhosts(listOf(Group("EPUB", listOf(here("a")))), listOf(packed), ShelfGroup.FORMAT)))
    }

    @Test
    fun namesAreSortedAsByHand() {
        assertEquals(listOf("Том 1", "том 2", "Том 02 б", "Том 10", "Я"), listOf("Я", "Том 10", "Том 02 б", "том 2", "Том 1").sortedWith(::natural))
        assertTrue(natural("Маяк", "Маяк 2") < 0 && natural("а", "А") == 0)
    }

    @Test
    fun aBookHasTheNeighboursItStandsBeside() {
        val (a, b, c) = listOf(here("a"), here("b"), here("c"))
        // With two tags a book stands there twice.
        val row = listOf(a, b, a, c)
        assertEquals(a to c, neighbours(row, "b"))
        assertEquals(null to b, neighbours(row, "a"))
        assertEquals(null to null, neighbours(row, "gone"))
    }

    @Test
    fun anHourIsFilledFromItsBeginning() {
        val pieces = piecesOf(listOf(7 to listOf("a" to 900.0, "b" to 0.0, "c" to 1800.0), 20 to listOf("a" to 3700.0)))
        assertEquals(listOf(7f to 7.25f, 7.25f to 7.75f, 20f to 21f), pieces.map { it.from to it.to })
        assertEquals(listOf("a", "c", "a"), pieces.map { it.book })
        assertTrue(piecesOf(emptyList()).isEmpty())
    }

    @Test
    fun aFilterLeavesOneKindAndComesBackToAll() {
        var shown = listOf(true, true, true)
        fun press(which: Int) = pressed(shown, which).also { shown = it }
        assertEquals(listOf(false, true, false), press(1))
        assertEquals(listOf(true, true, false), press(0))
        assertEquals(listOf(true, false, false), press(1))
        assertEquals(listOf(true, true, true), press(0))
        press(0)
        press(1)
        assertEquals(listOf(true, true, true), press(2))
    }

    @Test
    fun aBookSaysItsNameOnlyOnce() {
        val book = bookOf(RemoteBook("Долгая серия. Том 4. Наблюдатель звёзд.epub", 1uL, "", null, "", null), RemotePeek("Долгая серия. Том 4. Наблюдатель звёзд", "Автор", "Долгая серия", 4f, null))
        assertEquals("Наблюдатель звёзд", book.name)
        assertEquals("Автор. «Долгая серия», книга\u00A04", book.origin)
        // As long as nobody has looked into the file.
        assertEquals("Книга", bookOf(RemoteBook("Книга.fb2", 1uL, "", null, "", null), null).title)
    }
}
