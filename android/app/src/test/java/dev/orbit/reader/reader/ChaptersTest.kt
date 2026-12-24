package dev.orbit.reader.reader

import dev.orbit.reader.core.ChapterInfo
import dev.orbit.reader.core.Outline
import dev.orbit.reader.stats.NBSP
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChaptersTest {
    /** A title page, a chapter in three files, and one in a single file. */
    private val cut = Chapters(intArrayOf(100, 40_000, 30_000, 10_000, 20_000)) { it == 2 || it == 3 }

    @Test
    fun aChapterThatWasCutIsOne() {
        assertEquals(3, cut.count)
        assertEquals(listOf(0, 1, 1, 1, 2), (0 until 5).map(cut::of))
        assertEquals(listOf(0..0, 1..3, 4..4), (0 until 3).map(cut::files))
        assertEquals(listOf(100, 80_000, 20_000), (0 until 3).map(cut::length))
        assertEquals(40_000 + 700, cut.before(2, 700))
        assertEquals(0.001f, cut.span(3).start, 0.0005f)
        assertEquals(0.8f, cut.span(1).endInclusive, 0.001f)
    }

    @Test
    fun aPlaceInAChapterLiesInOneOfItsFiles() {
        assertEquals(1 to 0, cut.place(1, 0))
        assertEquals(1 to 39_000, cut.place(1, 39_000))
        assertEquals(2 to 5, cut.place(1, 40_005))
        assertEquals(3 to 9_999, cut.place(1, 79_999))
        // The end of a chapter is not yet the next one, and nobody goes further than the book.
        assertEquals(3 to 10_000, cut.place(1, 80_000))
        assertEquals(4 to 20_000, cut.place(9, 20_000))
        assertEquals(listOf(0 to 0, 1 to 0, 2 to 7, 4 to 20_000, 4 to 20_000, 0 to 0), listOf(0L, 100L, 40_107L, 100_100L, 900_000L, -4L).map(cut::at))
        // A picture alone in its file is a single character, and is found all the same.
        val pictures = Chapters(intArrayOf(1, 900, 1, 30_000, 1, 12_000)) { it == 1 || it > 2 }
        assertEquals(listOf(0 to 0, 2 to 0, 3 to 0, 4 to 0), listOf(pictures.place(0, 0), pictures.place(1, 0), pictures.place(1, 1), pictures.place(1, 30_001)))
        assertEquals(2 to 0, pictures.at(901))
    }

    @Test
    fun whereEveryFileIsAChapterNothingChanges() {
        val lengths = intArrayOf(10, 12_000, 0, 18_000)
        val plain = Chapters(lengths) { false }
        assertEquals(4, plain.count)
        for (file in lengths.indices) {
            assertEquals(file, plain.of(file))
            assertEquals(file..file, plain.files(file))
            assertEquals(lengths[file], plain.length(file))
            for (into in listOf(0, 1, lengths[file] / 2, lengths[file])) assertEquals(file to into.coerceAtMost(lengths[file]), plain.place(file, into))
            assertEquals(7, plain.before(file, 7))
        }
        val none = Chapters(IntArray(0)) { false }
        assertEquals(listOf(0, 0, 0 to 0), listOf(none.count, none.of(3), none.place(1, 5)))
        assertTrue(none.files(0).isEmpty() && none.at(5) == 0 to 0 && none.span(0) == 0f..0f)
    }

    @Test
    fun theFirstFileBeginsAChapterWhateverIsSaidOfIt() {
        val book = Outline("Маяк", "", "r", listOf(ChapterInfo("Начало", 5u, 0uL, true), ChapterInfo("Начало", 5u, 5uL, true), ChapterInfo("Глава 1", 90u, 10uL)), emptyList(), 100uL)
        val chapters = chaptersOf(book)
        assertEquals(listOf(0..1, 2..2), (0 until chapters.count).map(chapters::files))
    }

    @Test
    fun aSentenceIsNoHeading() {
        for (line in listOf(
            "Глава 6", "ГЛАВА 12. Лёд", "Глава 5 Лёд", "Часть II", "Часть первая", "ГЛАВА ПЯТАЯ, в которой никто не спит", "Глава двадцать первая", "Глава тринадцатая. Лёд", "Книга вторая: Берег", "Том 3",
            "Пролог", "Эпилог. Двадцать лет спустя", "Предисловие", "Chapter 3: Ice", "Chapter One", "PART TWO", "Epilogue",
        )) assertTrue(line, saysChapter(line))
        for (line in listOf(
            "Книга лежала на столе.", "Книга была старой.", "Часть пути он прошёл пешком.", "Часть команды спустилась на берег.", "Том молчал.", "Том старый.", "Глава семьи встал.", "Глава первая из тех, что он прочёл, была о море.",
            "Пролог к этой истории он знал.", "Part of the way he walked.", "Утром шторм ушёл на восток.", "Глава 6. " + "лёд ".repeat(40),
        )) assertFalse(line, saysChapter(line))
        // The title of the chapter, whole, shorter or with more behind it; and sentences that only begin with it.
        for ((line, title) in listOf("Глава 5" to "Глава 5. Лёд", "ГЛАВА 5. ЛЁД" to "Глава 5", "Глава 5  Лёд" to "Глава 5", "1. Море" to "1", "Лёд" to "Лёд", "Маяк — повесть" to "Маяк")) assertTrue(line, saysTitle(line, title))
        for ((line, title) in listOf("19 октября 1811 года" to "1", "1 декабря" to "1", "Лёд трещал всю ночь." to "Лёд", "Отливом унесло лодку" to "Отлив", "" to "Лёд", "Утро" to "")) assertFalse(line, saysTitle(line, title))
    }

    @Test
    fun theStripCountsChaptersAndLeadsToFiles() {
        val strip = StripBook(
            intArrayOf(100, 40_000, 30_000, 10_000, 20_000), intArrayOf(20, 8_000, 6_000, 2_000, 4_000),
            listOf("Начало", "Лёд", "Лёд", "Лёд", "Паром"), listOf(0, 1, 1, 1, 2),
        ) { it == 2 || it == 3 }
        assertEquals(3, strip.count)
        // Counted as in the contents: the title page is no chapter.
        assertEquals(listOf(-1, 1, 2), strip.numbers.toList())
        assertEquals(listOf("Начало", "Глава${NBSP}1. Лёд", "Глава${NBSP}2. Паром"), List(3) { strip.title(it) })
        assertEquals(listOf(20, 16_000, 4_000), strip.widths.toList())
        assertEquals(80, strip.minutes(1, 200))
        assertEquals(40 to 60, strip.minutesLeft(1.5f, 200))
        // A place under the finger is found again within a few characters.
        for ((file, offset) in listOf(1 to 0, 1 to 20_000, 1 to 39_000, 2 to 100, 2 to 15_000, 3 to 9_000, 4 to 0)) {
            val (there, at) = strip.spot(strip.place(file, offset))
            assertEquals(file, there)
            assertEquals(offset.toFloat(), at.toFloat(), 3f)
        }
        assertEquals((100 + 40_000 + 15_000) / 100_100f, strip.share(strip.place(2, 15_000)), 0.0001f)
        assertEquals(1, strip.place(3, 10_000).toInt())
    }
}
