package dev.orbit.reader.reader

import dev.orbit.reader.stats.NBSP
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class StripBookTest {
    private val book = StripBook(
        intArrayOf(10, 12_000, 6_000, 18_000), intArrayOf(0, 2_000, 1_000, 3_000),
        listOf("Обложка", "Глава 1. Сто двенадцать ступеней", "Глава 2", "Глава 3. Последний паром"),
    )

    @Test
    fun aPlaceIsAChapterAndAPartOfIt() {
        assertEquals(1.5f, book.place(1, 6_000), 0.001f)
        assertEquals(1 to 6_000, book.spot(1.5f))
        // The end of a chapter is not yet the next one.
        assertEquals(1, book.place(1, 12_000).toInt())
        assertEquals(3, book.place(9, 0).toInt())
        assertEquals(0f, book.share(0f), 0f)
        assertEquals(0.5f, book.share(3f), 0.001f)
        assertEquals(1f, book.share(4f), 0.001f)
        assertEquals((10 + 6_000) / 36_010f, book.share(1.5f), 0.0001f)
        assertEquals(0f, StripBook(IntArray(0), null, emptyList()).share(0.4f), 0f)
    }

    @Test
    fun theMinutesGoOnToTheEndOfTheChapterAndOfTheBook() {
        assertEquals(5 to 25, book.minutesLeft(1.5f, 200))
        assertEquals(0 to 0, book.minutesLeft(3.9999f, 200))
        assertEquals(10, book.minutes(1, 200))
        assertEquals(0, book.minutes(0, 200))
        // As long as the words are not counted the chapters are as wide as their text is long, and nobody speaks of minutes.
        val early = StripBook(intArrayOf(10, 20), null, listOf("Глава 1", "Глава 2"))
        assertNull(early.minutesLeft(0f, 200))
        assertEquals(20, early.widths[1])
        assertNull(StripBook(intArrayOf(10, 20), intArrayOf(5), listOf("", "")).minutesLeft(0f, 200))
    }

    @Test
    fun itSaysNumbersAndNames() {
        assertEquals("Обложка", book.title(0))
        assertEquals("Глава${NBSP}1. Сто двенадцать ступеней", book.title(1))
        assertEquals("Глава${NBSP}2", book.title(2))
        assertEquals(listOf(-1, 1, 2, 3), book.numbers.toList())
        assertEquals("34,2$NBSP%", exactPercent(0.3421f))
        assertEquals(99, wholePercent(0.9994f))
        assertEquals(100, wholePercent(0.9996f))
        assertEquals("<1${NBSP}мин", minutesShort(0))
        assertEquals("7${NBSP}ч${NBSP}14${NBSP}мин", minutesShort(434))
        assertEquals("Вернуться на${NBSP}34$NBSP%", wayBackWords(0.341f, 0.71f))
        assertEquals("Вернуться на${NBSP}34,1$NBSP%", wayBackWords(0.341f, 0.348f))
        assertEquals("34$NBSP%", wayBackWords(0.341f, 0.71f, whole = false))
        // Always one place, or the numbers at the foot of the page would tremble.
        assertEquals(listOf("34,0$NBSP%", "0,0$NBSP%", "100,0$NBSP%"), listOf(0.34f, 0f, 1f).map(::exactPercent))
        assertEquals("Закладка, глава 12, 34 %", listed("Закладка", null, "глава 12", "", "34 %"))
        assertEquals("", listed(null))
    }

    // ---- What a finger means.

    private fun ranks(count: Int, read: Int, finger: Float? = null, width: Float = 1000f) = Ranks(IntArray(count) { 900 + it * 37 % 400 }, width, Measures())
        .apply { stand(Risen(read), finger ?: 0f, finger ?: 0f, if (finger == null) 0f else 1f) }

    @Test
    fun aPressMeansWhatIsSeenThere() {
        val ranks = ranks(34, 11)
        val marks = floatArrayOf(3.2f, 20.05f)
        fun at(s: Float, up: Float) = aimAt(ranks, s, up, false, 11.2f, 5f, marks)
        assertEquals(Aim(What.Here, 11.2f), at(ranks.s(11.2f) + 5f, 38f))
        assertEquals(Aim(What.Mark, 20.05f, 1), at(ranks.s(20.05f) + 4f, 18f))
        assertEquals(Aim(What.Back, 5f), at(ranks.s(5f) - 6f, 16f))
        // Lower, on the chapters themselves, nothing stands before them, and beside the book are its ends.
        assertEquals(Aim(What.Chapter, 20f), at(ranks.s(20.05f) + 4f, 4f))
        assertEquals(Aim(What.Chapter, 11f), at(ranks.s(11.2f), 10f))
        assertEquals(Aim(What.Chapter, 0f), at(-80f, 0f))
        assertEquals(Aim(What.Chapter, 33f), at(5000f, 0f))
    }

    @Test
    fun aFingerThatPullsMeansThePlaceUnderIt() {
        val ranks = ranks(8, 2, 700f)
        fun at(s: Float) = aimAt(ranks, s, 0f, true, 2.4f, null, floatArrayOf(5.6f))
        // The beginning of a chapter is a notch, behind it every place of the chapter can be reached.
        assertEquals(Aim(What.Chapter, 4f), at(ranks.from(4) + 10f))
        val just = at(ranks.from(4) + 16.1f)
        assertTrue("$just", just.what == What.Place && just.place - 4f < 0.01f)
        assertTrue(at(ranks.to(4) - 0.1f).let { it.what == What.Place && it.place > 4.99f && it.place < 5f })
        // So are bookmarks and the place where the lamp was taken.
        assertEquals(Aim(What.Mark, 5.6f, 0), at(ranks.s(5.6f) + 4f))
        assertEquals(Aim(What.Here, 2.4f), at(ranks.s(2.4f) - 4f))
        var before = -1f
        for (step in 0..4000) {
            val aim = at(step / 4f)
            // The lamp never runs back while the finger goes on, but for the last way into a notch.
            assertTrue("$step: $before, $aim", aim.place >= before - 0.09f)
            before = aim.place
        }
    }

    @Test
    fun aFingerThatWentAwayMeansNothing() {
        val ranks = ranks(34, 11, 700f)
        for (pulls in listOf(false, true)) assertEquals(Aim(What.Here, 11.2f), aimAt(ranks, 700f, 170f, pulls, 11.2f, 5f, FloatArray(0)))
        // A little over the chapters it still means them: nobody pulls a lamp along a bow in a straight line.
        assertEquals(What.Chapter, aimAt(ranks, ranks.from(22) + 5f, 120f, true, 11.2f, 5f, FloatArray(0)).what)
    }

    @Test
    fun amongHundredsItMeansTheChapter() {
        for (width in listOf(1000f, 371f)) for (finger in listOf(100f, 200f, 310f)) {
            val ranks = ranks(257, 90, finger, width)
            for (step in -20..20) {
                val aim = aimAt(ranks, finger + step, 0f, true, 90.4f, null, FloatArray(0))
                assertTrue(aim.what == What.Chapter || aim.what == What.Here)
                if (aim.what == What.Chapter) assertTrue(abs(ranks.chapterAt(finger + step) - aim.place) < 0.01f)
            }
        }
    }

    @Test
    fun betweenTwoAimsIsAStepOnlyAtAThing() {
        val (chapter, place) = Aim(What.Chapter, 4f) to Aim(What.Place, 5.3f)
        assertTrue(place.follows(chapter) && chapter.follows(place) && chapter.follows(chapter))
        val mark = Aim(What.Mark, 5.6f, 1)
        assertTrue(!mark.follows(place) && !place.follows(mark) && mark.follows(Aim(What.Mark, 5.6f, 1)) && !mark.follows(Aim(What.Mark, 7f, 2)))
        assertTrue(!Aim(What.Here, 2f).follows(place) && Aim(What.Here, 2f).follows(Aim(What.Here, 2f)))
    }
}
