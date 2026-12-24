package dev.orbit.reader.reader

import kotlin.math.abs
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LensTest {
    /** A volume of 257 chapters, the first one only a cover. */
    private val long = IntArray(257) { if (it == 0) 1 else 780 + it * 7919 % 640 }

    private fun laid(words: IntArray, width: Float, read: Int = 0, stands: Float = 0f, glass: Float = 0f, power: Float = 0f) =
        Lens(words, width, 36f).apply { lay(Risen(read, stands), glass, power) }.edges

    private fun FloatArray.widths() = FloatArray(size - 1) { this[it + 1] - this[it] }

    @Test
    fun theBookFillsItsWidth() {
        for ((words, width) in listOf(long to 1000f, long to 371f, intArrayOf(3900, 4700, 1, 5100) to 1000f, intArrayOf(5) to 900f, IntArray(1500) { 700 } to 371f)) {
            val edges = laid(words, width)
            assertEquals(words.size + 1, edges.size)
            assertEquals(width, edges.last(), 0.01f)
            assertTrue("$width", edges.widths().all { it > 0f })
        }
        assertArrayEquals(floatArrayOf(0f), laid(IntArray(0), 1000f), 0f)
        // A cover without words can still be seen.
        assertTrue(laid(long, 1440f)[1] >= 3.9f)
        // As wide as they are long.
        val two = laid(intArrayOf(1000, 3000), 400f)
        assertEquals(100f, two[1], 0.01f)
    }

    @Test
    fun theChapterThatIsReadIsOpenAtTheCostOfAllOthers() {
        for (width in listOf(1000f, 371f)) {
            val edges = laid(long, width, read = 40, stands = 1f)
            assertEquals(36f, edges[41] - edges[40], 0.01f)
            assertEquals(width, edges[257], 0.01f)
            assertTrue(edges.widths().all { it > 0.8f })
        }
        // While one goes over into the other both are half open.
        val lens = Lens(long, 1000f, 36f)
        lens.lay(Risen(40).apply { turn(90); go(0.5f) })
        assertEquals(18f, lens.edges[41] - lens.edges[40], 0.01f)
        assertEquals(18f, lens.edges[91] - lens.edges[90], 0.01f)
    }

    @Test
    fun whoStepsQuicklySeesNoChapterLeap() {
        val risen = Risen(10)
        fun heights() = (8..18).map(risen::of)
        // Three steps, each in the middle of the movement before it.
        for (next in 11..13) {
            val before = heights()
            risen.turn(next)
            risen.go(0f)
            assertEquals("$next", before, heights())
            risen.go(0.4f)
        }
        // Some are still on their way down, the last one on its way up.
        assertTrue("${heights()}", risen.of(10) in 0.1f..0.3f && risen.of(12) > 0.2f && risen.of(13) in 0.3f..0.5f)
        risen.go(1f)
        assertEquals(listOf(1f), heights().filter { it > 0f })
        assertEquals(1f, risen.of(13), 0f)
        // Many at once: the new one always finds a place.
        for (next in 20..60) {
            risen.turn(next)
            risen.go(0.1f)
            assertTrue("$next", risen.of(next) >= 0.099f)
        }
        // Coming back to one that still sinks it rises from there.
        risen.go(1f)
        risen.turn(61)
        risen.go(0.5f)
        risen.turn(60)
        assertEquals(0.5f, risen.of(60), 0.001f)
        risen.go(1f)
        assertEquals(1f, risen.of(60), 0f)
        assertEquals(0f, risen.of(61), 0f)
    }

    @Test
    fun whatIsUnderTheGlassStaysThereAndOpens() {
        val plain = laid(long, 1440f)
        for (x in listOf(300f, 555.5f, 1100f)) {
            val seen = laid(long, 1440f, glass = x, power = 1f)
            assertEquals(1440f, seen[257], 0.01f)
            assertTrue("$x", seen.widths().all { it > 0.9f })
            val chapter = chapterAt(plain, x)
            assertEquals("$x", chapter, chapterAt(seen, x))
            // Three figures have room in it and in its neighbours.
            for (near in chapter - 1..chapter + 1) assertTrue("$x: ${seen[near + 1] - seen[near]}", seen[near + 1] - seen[near] > 31f)
            // Far away nothing has moved.
            val far = chapterAt(plain, (x + 720f) % 1440f)
            assertEquals("$x", plain[far], seen[far], 0.5f)
        }
    }

    @Test
    fun onAPhoneItOpensAFewOfHundreds() {
        val plain = laid(long, 371f)
        for (x in listOf(40f, 185f, 330f)) {
            val seen = laid(long, 371f, glass = x, power = 1f)
            val chapter = chapterAt(plain, x)
            assertEquals("$x", chapter, chapterAt(seen, x))
            assertTrue("$x: ${seen[chapter + 1] - seen[chapter]}", seen[chapter + 1] - seen[chapter] > 21f)
            assertTrue("$x", seen.widths().all { it > 0.3f })
            assertEquals(371f, seen[257], 0.01f)
        }
    }

    @Test
    fun theChapterThatIsReadKeepsItsWidthUnderTheGlass() {
        val plain = laid(long, 1120f, read = 40, stands = 1f)
        val seen = laid(long, 1120f, read = 40, stands = 1f, glass = 420f, power = 1f)
        assertEquals(36f, seen[41] - seen[40], 0.01f)
        assertEquals(1120f, seen[257], 0.01f)
        assertTrue(seen[120] - seen[41] < plain[120] - plain[41] || seen[30] < plain[30])
    }

    @Test
    fun theGlassMovesWithoutJumps() {
        // On a phone two chapters share a dp: there the glass runs quicker over them, but it does not jump either.
        for ((width, steps, step) in listOf(Triple(1000f, 2, 9f), Triple(371f, 8, 5f))) {
            val lens = Lens(long, width, 36f)
            lens.lay(Risen(40), 0f, 1f)
            var before = lens.edges.copyOf()
            for (at in 1..(width * steps).toInt()) {
                lens.lay(Risen(40), at.toFloat() / steps, 1f)
                val most = lens.edges.indices.maxOf { abs(lens.edges[it] - before[it]) }
                assertTrue("$width: $at: $most", most < step)
                before = lens.edges.copyOf()
            }
        }
    }

    @Test
    fun wideChaptersNeedNoGlass() {
        val words = IntArray(30) { 4000 }
        assertArrayEquals(laid(words, 1440f), laid(words, 1440f, glass = 700f, power = 1f), 0.01f)
        assertArrayEquals(floatArrayOf(0f), laid(IntArray(0), 1440f, glass = 5f, power = 1f), 0f)
    }

    @Test
    fun theFingerTakesTheGlassAlongAndReachesTheEnds() {
        assertEquals(700f, followed(700f, 730f, 1440f, 36f), 0f)
        assertTrue(followed(700f, 900f, 1440f, 36f) > 800f)
        assertEquals(0f, followed(700f, 0f, 1440f, 36f), 0f)
        assertEquals(1440f, followed(700f, 1440f, 1440f, 36f), 0f)
        assertEquals(1, chapterAt(floatArrayOf(0f, 10f, 20f), 99f))
        assertEquals(0, chapterAt(floatArrayOf(0f), 5f))
        assertEquals(1, chapterAt(floatArrayOf(0f, 10f, 20f), 10f))
    }
}
