package dev.orbit.reader.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PageFrameTest {
    private fun frame(width: Float, height: Float, spread: Boolean = true, scroll: Boolean = false, margins: Float = 1f, gutter: Float = 1f, topBottom: Float = 1f) =
        pageFrame(width, height, spread, scroll, margins, gutter, topBottom)

    @Test
    fun theScreenIsDividedAsWhileReading() {
        val tablet = frame(1280f, 752f)
        assertEquals(2, tablet.columns)
        assertEquals(568f, tablet.wide, 0.01f)
        assertEquals(664f, tablet.high, 0.01f)
        assertEquals(44f + 568f + 56f, tablet.left(1), 0.01f)
        // Both pages and all margins fill the screen exactly.
        for (margins in listOf(0.3f, 1f, 2.5f)) for (gutter in listOf(0.2f, 1f, 3f)) frame(1100f, 720f, margins = margins, gutter = gutter).let {
            assertEquals(1100f, it.left(1) + it.wide + it.side, 0.01f)
        }
        assertEquals(1, frame(1280f, 752f, spread = false).columns)
        assertEquals(1, frame(1280f, 752f, scroll = true).columns)
        assertEquals(1, frame(800f, 1232f).columns)
        assertEquals(367f, frame(411f, 905f).wide, 0.01f)
        // Whatever is set, something of the page is left.
        assertTrue(frame(320f, 300f, margins = 2.5f, topBottom = 2.5f).run { wide > 0 && high > 0 })
    }

    private val screens = listOf(1280f to 752f, 1100f to 720f, 800f to 1232f, 411f to 905f, 905f to 411f)
    private val windows = listOf(475f to 606f, 368f to 560f, 438f to 540f, 411f to 230f, 405f to 349f)

    @Test
    fun fromAfarTheWholeScreenLiesInTheWindow() {
        for ((w, h) in screens) for ((wide, high) in windows) {
            val far = Sight.far(frame(w, h), wide, high, 10f)
            assertTrue(far.x >= 9.99f && far.y >= 9.99f)
            assertEquals(wide / 2, far.x + far.wide / 2, 0.01f)
            assertEquals(high / 2, far.y + far.high / 2, 0.01f)
            assertEquals(w, far.right, 0f)
        }
    }

    /** The page beside the settings of a screen, in a window of this size. */
    private fun sheet(w: Float, h: Float, wide: Float, high: Float, spread: Boolean = true, scroll: Boolean = false): PageFrame {
        val large = w >= 600f
        fun of(width: Float, height: Float) = pageFrame(width, height, spread, scroll, 1f, 1f, 1f, large)
        return sheetFrame(of(w, h), wide, high) { width, height -> of(width, height) }
    }

    @Test
    fun oneWholePageHangsBesideTheSettings() {
        // Of two pages it is the left one as it is, down to the middle of the margin between them.
        val two = sheet(1280f, 752f, 475f, 606f)
        assertEquals(frame(1280f, 752f), two)
        val seen = Sight.sheet(two, 475f, 606f)
        assertEquals(640f, seen.right, 0f)
        assertEquals(752f, seen.bottom, 0f)
        assertEquals(two.left(0) + two.wide + two.gutter / 2, seen.right, 0.01f)
        // Nothing of any page is ever cut off, and its letters stay readable.
        for ((w, h) in screens) for ((wide, high) in windows) for (spread in listOf(true, false)) for (scroll in listOf(true, false)) {
            val page = sheet(w, h, wide, high, spread, scroll)
            val sight = Sight.sheet(page, wide, high)
            assertTrue("$w x $h in $wide x $high", sight.x >= -0.01f && sight.y >= -0.01f && sight.x + sight.wide <= wide + 0.01f && sight.y + sight.high <= high + 0.01f)
            if (page.columns == 1) assertTrue("$w x $h in $wide x $high: ${sight.scale}", sight.scale >= 0.6f)
        }
    }

    @Test
    fun aPageThatIsTooWideIsShownNarrower() {
        val real = frame(1280f, 752f, spread = false)
        val page = sheet(1280f, 752f, 475f, 606f, spread = false)
        assertEquals(1, page.columns)
        assertTrue(page.width < real.width && page.width > 500f)
        // Its margins are those of the large screen.
        assertEquals(real.side, page.side, 0f)
        assertEquals(real.top, page.top, 0f)
        // A phone that is held upright is small enough as it is.
        assertEquals(frame(411f, 905f), sheet(411f, 905f, 405f, 700f))
    }

    @Test
    fun onItsWayThePaperNeverLeavesTheWindow() {
        for ((w, h) in screens) for ((wide, high) in windows) {
            val page = frame(w, h)
            for (from in listOf(Sight.sheet(page, wide, high), Sight.close(page, wide, high))) {
                val to = Sight.far(page, wide, high, 12f)
                assertEquals(from, from.towards(to, 0f))
                assertEquals(to, from.towards(to, 1f))
                for (step in 0..20) from.towards(to, step / 20f).let {
                    assertTrue("$w x $h in $wide x $high at $step", it.x >= -0.1f && it.y >= -0.1f && it.x + it.wide <= wide + 0.1f && it.y + it.high <= high + 0.1f)
                    assertTrue(it.right <= w + 0.1f && it.bottom <= h + 0.1f)
                }
            }
        }
    }

    private val chapter = (1..40).joinToString("\n\n") { "Абзац $it. " + "слово ".repeat(20).trim() }

    @Test
    fun thePageBeginsWhereTheReaderIs() {
        val from = sampleOf("Глава", chapter, 0.5f)!!
        assertTrue(from.text.startsWith("Абзац 21.") || from.text.startsWith("Абзац 20."))
        assertTrue(sampleOf("Глава", chapter, 0f)!!.text.startsWith("Абзац 1."))
        assertEquals("Глава", from.title)
        // Only the beginning of a chapter has its heading.
        assertTrue(!from.opens && sampleOf("Глава", chapter, 0f)!!.opens && !OWN_SAMPLE.opens)
        assertTrue(sampleOf("Глава", chapter, 0f, most = 1000)!!.text.length in 1000..1200)
    }

    @Test
    fun nearTheEndItBeginsEarlier() {
        val last = sampleOf("", chapter, 1f)!!
        assertTrue(last.text.endsWith(chapter.takeLast(100)))
        assertTrue(last.text.length >= 1500)
        assertTrue("\n\n" in last.text && "\n\n\n" !in last.text)
    }

    @Test
    fun picturesAreLeftOutAndTooLittleIsNothing() {
        assertNull(sampleOf("", "\uFFFC", 0f))
        assertNull(sampleOf("", "", 0.7f))
        assertNull(sampleOf("Часть", "Часть первая", 0f))
        val shown = sampleOf("", "\uFFFC\n\n" + "слово ".repeat(80) + "\n\n\uFFFC\n\n" + "дело ".repeat(80), 0f)!!
        assertTrue('\uFFFC' !in shown.text && shown.text.startsWith("слово"))
        // A short chapter is shown as a whole, wherever the reader is in it.
        assertTrue(sampleOf("", "слово ".repeat(80), 1f)!!.text.startsWith("слово"))
    }

    @Test
    fun theLineOfTheBookNeedsItsMargin() {
        // The same step of the slider at which ReaderScreen leaves it out.
        assertTrue(lineFits(1f) && lineFits(2.5f) && !lineFits(0.95f) && !lineFits(0.6f))
        for (step in 12..50) (step * 0.05f).let { assertEquals("$it", lineFits(it), pageFrame(411f, 905f, true, false, 1f, 1f, it).lined) }
    }

    @Test
    fun thereIsAlwaysSomethingToRead() {
        assertNotNull(OWN_SAMPLE)
        assertTrue(OWN_SAMPLE.text.length > 4000 && "\n\n\n" !in OWN_SAMPLE.text)
        // Two pages side by side must not say the same.
        val pieces = OWN_SAMPLE.text.split("\n\n")
        assertEquals(pieces.size, pieces.distinct().size)
        assertTrue(pieces.none { it != it.trim() })
    }
}
