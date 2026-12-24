package dev.orbit.reader.reader

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class StripShapeTest {
    private val tablet = Measures()
    private val phone = Measures(open = 34f, wave = 84f)

    /** Chapters of different lengths. */
    private fun words(count: Int) = IntArray(count) { 900 + it * 37 % 400 }

    /** A book of so many chapters with one that is read, and the finger over a place. */
    private fun ranks(count: Int, chapter: Int, finger: Float? = null, width: Float = 1000f, measures: Measures = tablet) =
        Ranks(words(count), width, measures).apply { stand(Risen(chapter), finger ?: 0f, finger ?: 0f, if (finger == null) 0f else 1f) }

    @Test
    fun theBookLiesUnderThePage() {
        val line = Horizon(140f, 1000f, 640f, 28f)
        assertEquals(140f, line.x(0f), 0.1f)
        assertEquals(640f, line.y(0f), 0.1f)
        assertEquals(1140f, line.x(1000f), 0.1f)
        assertEquals(640f, line.y(1000f), 0.1f)
        assertEquals(612f, line.y(500f), 0.1f)
        // Beside the book the line goes on down.
        assertTrue(line.y(-140f) > 650f && line.y(1140f) > 650f)
        // Higher places lie further out, as on a globe.
        assertTrue(line.x(1000f, 30f) > 1142f)
        assertEquals(30f, line.y(500f) - line.y(500f, 30f), 0.1f)
        // A chapter is straight; the whole book follows the bow, and between two steps the line is nowhere far from it.
        assertEquals(1, line.steps(10f, 40f))
        for (bow in listOf(line, Horizon(10f, 300f, 52f, 13f))) {
            val wide = bow.width / bow.steps(0f, bow.width)
            assertTrue(wide * wide / (8 * bow.radius) < 0.06f)
        }
    }

    @Test
    fun theOneThatIsReadStandsWithRoomForItsNumber() {
        for ((count, chapter) in listOf(34 to 11, 97 to 40, 257 to 164, 257 to 0, 257 to 256, 1500 to 700)) for ((width, measures) in listOf(1000f to tablet, 371f to phone)) {
            val book = ranks(count, chapter, width = width, measures = measures)
            assertEquals("$count", measures.stands, book.highs[chapter], 0.01f)
            assertTrue("$count: ${book.wide(chapter)}", roomFor("${chapter + 1}".length, 20f) <= book.wide(chapter))
            assertEquals(1, book.highs.count { it > measures.lies })
        }
        // One chapter is no wall.
        assertTrue(ranks(1, 0).highs[0] < 15f)
    }

    @Test
    fun chaptersRiseUnderTheFingerAndOpenAmongHundreds() {
        for (count in listOf(34, 257)) {
            val book = ranks(count, 3, 700f)
            val under = book.chapterAt(700f)
            assertEquals(tablet.rises, book.highs[under], 0.01f)
            assertTrue(book.highs[under + 1] > 20f && book.highs[under + 9] < 12f)
            val shown = (0 until count).count { book.highs[it] > 20f && roomFor("${it + 1}".length, 15f) <= book.wide(it) }
            assertTrue("$count: $shown", shown in 3..8)
        }
        // On a phone at least the one under the finger has room for its number, and close to the end a finger still hits every one.
        for ((finger, least) in listOf(60f to roomFor(2, 14f), 150f to roomFor(3, 14f), 300f to roomFor(3, 14f), 340f to 14f)) {
            val book = ranks(257, 90, finger, 371f, phone)
            assertTrue("$finger: ${book.wide(book.chapterAt(finger))}", book.wide(book.chapterAt(finger)) >= least)
        }
    }

    @Test
    fun hundredsOnAPhoneGrowTogether() {
        assertEquals(0f, gapOf(1.44f, 257), 0f)
        assertTrue(gapOf(36f, 257) == 1.2f && gapOf(36f, 34) == 2f)
        assertTrue(gapOf(3.9f, 257) in 0.9f..1.2f)
        val book = ranks(257, 90, width = 371f, measures = phone)
        assertEquals(book.from(21), book.to(20), 0f)
    }

    @Test
    fun aPlaceOfTheBookIsSeenAtOnePlace() {
        for ((count, finger) in listOf(34 to null, 257 to null, 257 to 420f, 1 to null)) {
            val book = ranks(count, 0, finger)
            var before = -1f
            for (step in 0..500) {
                val place = step / 500f * count
                val s = book.s(place)
                assertTrue("$count: $place", s >= before && s <= 1000f)
                before = s
            }
            // There and back; places in a gap belong to the end of the chapter before it.
            for (chapter in 0 until count) {
                val place = chapter + 0.4f
                assertEquals("$count", place, book.place(book.s(place)), 0.02f)
                assertEquals(chapter, book.place(book.from(chapter) + 0.001f).toInt())
            }
        }
    }

    @Test
    fun theLampRollsWithoutAStep() {
        for ((count, chapter) in listOf(34 to 11, 257 to 164)) {
            val book = ranks(count, chapter, 400f)
            val high = (0..4000).map { book.highAt(it / 4f) }
            val step = high.zipWithNext { a, b -> abs(a - b) }.max()
            assertTrue("$count: $step", step < 1.6f)
            assertEquals(tablet.stands, book.highAt(book.from(chapter) + 1f), 0.01f)
        }
    }

    @Test
    fun theRulerHasRoundNumbersWithRoomBetweenThem() {
        assertEquals(10, rulerStep(34, 1000f, 90f))
        assertEquals(50, rulerStep(257, 1000f, 90f))
        assertEquals(10, rulerStep(34, 371f, 58f))
        assertEquals(50, rulerStep(257, 371f, 58f))
        assertEquals(1, rulerStep(8, 1000f, 90f))
        assertEquals(5, rulerStep(8, 371f, 58f))
        assertEquals(1000, rulerStep(5000, 371f, 58f))
    }

    @Test
    fun theWayBackFindsRoomAlsoAtTheEnds() {
        fun at(ring: Float, lamp: Float) = wayBackAt(ring, lamp, 1120f, 84f, 140f, 0f)
        assertEquals(300f, at(300f, 700f), 0f)
        assertEquals(180f, at(300f, 320f), 0f)
        assertEquals(460f, at(340f, 320f), 0f)
        // From the first pages into the first chapters, and the same at the end.
        assertEquals(185f, at(0f, 45f), 0f)
        assertEquals(935f, at(1120f, 1075f), 0f)
        assertEquals(84f, at(0f, 700f), 0f)
        assertEquals(1036f, at(1120f, 200f), 0f)
        // On a phone, wherever the lamp is: inside of the window and beside the percent.
        for (lamp in 0..371 step 7) for (ring in 0..371 step 7) {
            val middle = wayBackAt(ring.toFloat(), lamp.toFloat(), 371f, 82f, 108f, 14f)
            assertTrue("$ring $lamp: $middle", middle - 82f >= -14.01f && middle + 82f <= 385.01f && abs(middle - lamp) >= 107.9f)
        }
    }
}
