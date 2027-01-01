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
            val lead = spacing.rowHeight(at, 0)
            val picture = spacing.rowHeight(at + 2, 1, picture = 534)
            assertEquals(534 + spacing.body, picture)
            assertTrue(lead + picture <= style.pageHeight)
            // The tallest rounded row must fit, including a fractional line advance.
            val totals = (0..99).map { spacing.rowHeight(at, it) + spacing.pictureLimit(at) }
            assertEquals(style.pageHeight, totals.max())
            assertTrue(totals.min() >= style.pageHeight - 1)
        }
    }

    @Test
    fun coversAndConsecutivePicturesUseTheWholePage() {
        val map = TextMap("\uFFFC\n\n\uFFFC", false)
        val spacing = LineSpacing(map, style, 24)
        assertEquals(style.pageHeight, spacing.pictureLimit(0))
        assertEquals(style.pageHeight, spacing.pictureLimit(2))
        assertEquals(style.pageHeight, spacing.rowHeight(map.display.length, 0, picture = style.pageHeight))
    }

    @Test
    fun spacingIsAddedOnlyOnceAtTheParagraphEnd() {
        val map = TextMap("Long line\nshort\n\n\nLast", false)
        val spacing = LineSpacing(map, style.copy(paragraphSpacing = 0.5f), 24)
        assertEquals(34, spacing.rowHeight(5, 0))
        assertEquals(33, spacing.rowHeight(10, 1))
        assertEquals(51, spacing.rowHeight(map.display.indexOf("Last"), 2))
        assertEquals(24, spacing.rowHeight(map.display.length, 3))
    }

    @Test
    fun aLongParagraphHasOnePitchAndEveryHundredthChangesIt() {
        val map = TextMap("words ".repeat(120) + "\n\nNext", false)
        for (tick in 100..220) {
            val spacing = LineSpacing(map, style.copy(lineSpacing = tick / 100f, paragraphSpacing = 0f), 24)
            val rows = (0 until 100).map { spacing.rowHeight((it + 1) * 6, it) }
            assertTrue(rows.max() - rows.min() <= 1)
            assertEquals(24 * tick, rows.sum())
        }
    }

    @Test
    fun changingTheParagraphGapOnlyMovesTheNextParagraph() {
        val map = TextMap("Words words words\n\nNext", false)
        for (tick in 0..50) {
            val spacing = LineSpacing(map, style.copy(lineSpacing = 1.25f, paragraphSpacing = tick / 20f), 32)
            assertEquals(40, spacing.rowHeight(6, 0))
            assertEquals(40 + tick * 2, spacing.rowHeight(map.display.indexOf("Next"), 1))
            assertEquals(60, spacing.rowHeight(6, 0, heading = 48))
        }
    }
}
