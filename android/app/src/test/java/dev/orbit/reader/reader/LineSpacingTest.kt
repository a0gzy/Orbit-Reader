package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LineSpacingTest {
    private val style = PageStyle(536, 750, 21f, 1.4f, true, 1f)

    @Test
    fun anIllustrationFitsUnderTheLastLineOfText() {
        val map = TextMap("Last line.\n\n\uFFFC\n\nNext.", false)
        val at = map.display.indexOf('\uFFFC')
        for (factor in listOf(1.1f, 1.4f, 2.2f)) {
            val spacing = LineSpacing(map, style.copy(lineSpacing = factor), 24)
            val lead = spacing.rowHeight(24, at, picture = false)
            val picture = spacing.rowHeight(534, at + 2, picture = true)
            assertEquals(534 + spacing.body, picture)
            assertTrue(lead + picture <= style.pageHeight)
            assertEquals(style.pageHeight, lead + spacing.pictureLimit(at))
        }
    }

    @Test
    fun coversAndConsecutivePicturesUseTheWholePage() {
        val map = TextMap("\uFFFC\n\n\uFFFC", false)
        val spacing = LineSpacing(map, style, 24)
        assertEquals(style.pageHeight, spacing.pictureLimit(0))
        assertEquals(style.pageHeight, spacing.pictureLimit(2))
        assertEquals(style.pageHeight, spacing.rowHeight(style.pageHeight, map.display.length, picture = true))
    }

    @Test
    fun spacingIsAddedOnlyOnceAtTheParagraphEnd() {
        val map = TextMap("Long line\nshort\n\n\nLast", false)
        val spacing = LineSpacing(map, style.copy(paragraphSpacing = 0.5f), 24)
        assertEquals(34, spacing.rowHeight(24, 5, picture = false))
        assertEquals(34, spacing.rowHeight(24, 10, picture = false))
        assertEquals(51, spacing.rowHeight(24, map.display.indexOf("Last"), picture = false))
        assertEquals(24, spacing.rowHeight(24, map.display.length, picture = false))
    }
}
