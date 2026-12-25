package dev.orbit.reader.library

import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.core.ShelfSection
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

    private fun ghost(name: String, series: String? = null, number: Float? = null, author: String = "Лев Островский") = bookOf(
        remote("$name.epub"),
        RemotePeek(title = name, author = author, series = series, seriesIndex = number, coverPath = null)
    )

    /** The books that belong to none, as they come from the core: the app knows them by a flag and keeps no name for them. */
    private fun rest(vararg books: Book, by: ShelfGroup = ShelfGroup.SERIES) = Group("", books.toList(), rest = true, by)

    /** To be told apart here they are called as the core calls them. */
    private fun name(group: Group): String {
        if (!group.rest) return group.name
        assertEquals("", group.name)
        return mapOf(ShelfGroup.SERIES to "Без серии", ShelfGroup.TAG to "Без тегов", ShelfGroup.RATING to "Без оценки").getValue(group.by)
    }

    private fun names(groups: List<Group>) = groups.map { group -> name(group) + ": " + group.books.joinToString(" ") { it.title } }

    @Test
    fun aVolumeStandsAtItsPlaceInTheSeries() {
        val shelf = listOf(Group("Хроники", listOf(here("a", "Хроники", 1f), here("c", "Хроники", 10f))), rest(here("x")))
        val all = withGhosts(shelf, listOf(ghost("b", "Хроники", 2.5f), ghost("z", "Хроники", 11f), ghost("y")), ShelfGroup.SERIES)
        assertEquals(listOf("Хроники: a b c z", "Без серии: x y"), names(all))
    }

    @Test
    fun aNewSeriesStandsWhereItsNameBelongs() {
        val shelf = listOf(Group("Том 2", listOf(here("a", "Том 2", 1f))), rest(here("x")))
        val all = withGhosts(shelf, listOf(ghost("b", "Том 10", 1f), ghost("c", "Альфа", 1f)), ShelfGroup.SERIES)
        assertEquals(listOf("Альфа: c", "Том 2: a", "Том 10: b", "Без серии: x"), names(all))
        assertEquals(listOf("Б: c", "Без серии: y"), names(withGhosts(emptyList(), listOf(ghost("y"), ghost("c", "Б", 1f)), ShelfGroup.SERIES)))
    }

    /** The core says of a group whether its books belong to none; what it calls them then nobody reads here. */
    @Test
    fun theGroupsComeAsTheCoreHasMadeThem() {
        val books = listOf(here("a", "Без имени", 1f), here("b", "Хроники", 1f), here("x"), here("y")).associateBy { it.id }
        fun section(title: String, vararg ids: String, rest: Boolean = false) = ShelfSection(title, ids.map { books[it]?.card ?: here(it).card!! }, rest)
        val series = groupsOf(listOf(section("Без имени", "a"), section("Хроники", "b", "gone"), section("Нет таких", "gone"), section("Без серии", "x", "y", rest = true)), ShelfGroup.SERIES, books::get)
        assertEquals(listOf("Без имени: a", "Хроники: b", "Без серии: x y"), names(series))
        assertEquals(listOf(false, false, true) to setOf(ShelfGroup.SERIES), series.map { it.rest } to series.map { it.by }.toSet())
        // These are the very books of the app, and a tag may be called as the core calls books without a series.
        assertTrue(series[0].books.single() === books["a"])
        assertEquals(listOf("Без серии" to false), groupsOf(listOf(section("Без серии", "x")), ShelfGroup.TAG, books::get).map { it.name to it.rest })
        // A shelf that is not divided has one group, and that has no name either.
        assertEquals(listOf(Group("", listOf(books.getValue("a"), books.getValue("x")))), groupsOf(listOf(section("", "a", "x")), ShelfGroup.ALL, books::get))
    }

    /** Only the flag says that books belong to none. What somebody has called a series is its name, whatever it sounds like. */
    @Test
    fun aSeriesCalledWithoutSomethingKeepsItsNameAndItsPlace() {
        val shelf = listOf(Group("Без имени", listOf(here("a", "Без имени", 1f))), Group("Хроники", listOf(here("d", "Хроники", 1f))), rest(here("x")))
        val all = withGhosts(shelf, listOf(ghost("e", "Альфа", 1f), ghost("f", "Море", 1f), ghost("b", "Без имени", 2f), ghost("y")), ShelfGroup.SERIES)
        assertEquals(listOf("Альфа: e", "Без имени: a b", "Море: f", "Хроники: d", "Без серии: x y"), names(all))
        assertEquals(listOf(false, false, false, false, true), all.map { it.rest })
        // On a shelf where it comes out of Dropbox only, and with a name that is the very one of the core.
        val same = withGhosts(listOf(Group("Хроники", listOf(here("d", "Хроники", 1f)))), listOf(ghost("y"), ghost("b", "Без серии", 1f)), ShelfGroup.SERIES)
        assertEquals(listOf("Без серии" to false, "Хроники" to false, "" to true), same.map { it.name to it.rest })
        assertEquals(listOf("b", "d", "y"), same.map { it.books.single().title })
    }

    @Test
    fun everyGroupKnowsHowTheShelfIsDivided() {
        val ghosts = listOf(ghost("b", "Хроники", 1f), ghost("y"))
        for (by in ShelfGroup.entries) if (by != ShelfGroup.FAVORITES) assertEquals("$by", setOf(by), withGhosts(emptyList(), ghosts, by).map { it.by }.toSet())
        assertEquals(listOf("Без тегов: b y"), names(withGhosts(emptyList(), ghosts, ShelfGroup.TAG)))
        assertEquals(listOf("море: a", "Без тегов: x b y"), names(withGhosts(listOf(Group("море", listOf(here("a")), by = ShelfGroup.TAG), rest(here("x"), by = ShelfGroup.TAG)), ghosts, ShelfGroup.TAG)))
    }

    /** An author without a name is no rest: these books stand first, as the core puts them, and the others by their names after them. */
    @Test
    fun booksOfNobodyKnownStandFirst() {
        val shelf = listOf(Group("", listOf(here("a", author = "")), by = ShelfGroup.AUTHOR), Group("Лев Островский", listOf(here("b")), by = ShelfGroup.AUTHOR))
        val all = withGhosts(shelf, listOf(ghost("c", author = ""), ghost("d", author = "Глеб Тихонов"), ghost("e", author = " Марта Линд ")), ShelfGroup.AUTHOR)
        assertEquals(listOf(": a c", "Глеб Тихонов: d", "Лев Островский: b", "Марта Линд: e"), names(all))
        assertTrue(all.none { it.rest })
    }

    /** Files that know no series: only their titles do. */
    @Test
    fun titlesTellTheSeries() {
        val (one, two, ten, lone) = named(listOf(here("Северный путь. Том 1. Первый лёд"), here("Северный путь. Том 2. Долгая ночь"), here("Северный путь. Том 10. Возвращение"), here("Маяк")))
        assertEquals(listOf("Северный путь" to "1", "Северный путь" to "2", "Северный путь" to "10", "" to ""), listOf(one, two, ten, lone).map { it.series to it.number })
        assertEquals("Долгая ночь", two.name)
        assertEquals("Лев Островский. «Северный путь», книга\u00A02", two.origin)
        assertEquals("Северный путь" to 10f, ten.face.let { it.series to it.number })
        val shelf = listOf(Group("Хроники", listOf(here("a", "Хроники", 1f))), rest(ten, lone, one, two))
        assertEquals(listOf("Северный путь: 1 2 10", "Хроники: 1", "Без серии: "), withGhosts(shelf, emptyList(), ShelfGroup.SERIES).map { group -> name(group) + ": " + group.books.joinToString(" ") { it.number } })
        // Nothing of it when the shelf is divided in another way.
        assertEquals(shelf, withGhosts(shelf, emptyList(), ShelfGroup.AUTHOR))
        // All of them volumes: nobody is left without a series.
        assertEquals(listOf("Северный путь"), withGhosts(listOf(rest(two, one)), emptyList(), ShelfGroup.SERIES).map { it.name })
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
        val packed = bookOf(remote("c.fb2.zip"), null)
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
        val book = bookOf(remote("Долгая серия. Том 4. Наблюдатель звёзд.epub"), RemotePeek("Долгая серия. Том 4. Наблюдатель звёзд", "Автор", "Долгая серия", 4f, null))
        assertEquals("Наблюдатель звёзд", book.name)
        assertEquals("Автор. «Долгая серия», книга\u00A04", book.origin)
        // As long as nobody has looked into the file.
        assertEquals("Книга", bookOf(remote("Книга.fb2"), null).title)
    }
}
