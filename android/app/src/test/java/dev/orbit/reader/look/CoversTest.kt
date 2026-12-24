package dev.orbit.reader.look

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The same questions and answers as in palette.rs of the PC program: one book has one colour everywhere. */
class CoversTest {
    private fun cover(hue: Float, colour: Float, light: Float) = CoverMeasure(hue, colour, light, 0f, 0f, 0f)
    private fun given(cover: CoverMeasure?) = givePalettes(listOf(Volume("a", "Книга", null, null, cover))).getValue("a")
    private fun series(covers: List<CoverMeasure?>) = givePalettes(covers.mapIndexed { at, cover -> Volume("$at", "Том ${at + 1}", "Берег", at + 1f, cover) }).let { all -> covers.indices.map { all.getValue("$it") } }

    @Test
    fun theTableIsComplete() {
        assertEquals(14, PALETTES.size)
        assertTrue(PALETTES.withIndex().all { (at, palette) -> (palette.hue != null) == (at < HUES) && palette.colours.size == 33 })
    }

    @Test
    fun namesHaveTheNumbersOfThePc() {
        assertEquals(listOf(1_801_299_714u, 3_360_326_675u), listOf(nameHash("Orbit"), nameHash("x")))
    }

    @Test
    fun aCoverGetsThePaletteOfItsHue() {
        assertEquals(listOf(205f, 353f), listOf(given(cover(207.5f, 18f, 0.5f)), given(cover(350f, 70f, 0.5f))).map { PALETTES[it].hue })
        // Across the end of the circle.
        assertEquals(353f, PALETTES[given(cover(5f, 70f, 0.5f))].hue)
        // Grey covers have two of their own: for light and for dark ones.
        assertEquals(listOf(12, 13), listOf(given(cover(5f, 0.5f, 0.8f)), given(cover(5f, 0.5f, 0.2f))))
    }

    @Test
    fun neighboursInASeriesDiffer() {
        // Seven volumes with the same blue cover, seven grey ones, and those without a cover at all.
        for (one in listOf(cover(207f, 20f, 0.5f), cover(0f, 0.1f, 0.3f), null)) {
            val own = series(List(7) { one })
            assertTrue("$one: $own", own.zipWithNext().all { (a, b) -> a != b })
        }
        assertEquals(listOf(0, 1, 0), listOf(clothTone("a", 1f), clothTone("a", 2f), clothTone("a", 11f)))
    }

    /** A shelf as the PC measured it: plum, violet, sky, cobalt, two greys, and so on, never two alike side by side. */
    @Test
    fun aSeriesWithDarkCoversIsColourful() {
        val measured = listOf(322.5f to 1.78f, 282.5f to 1.38f, 247.5f to 2.28f, 252.5f to 11.6f, 267.5f to 0.03f, 207.5f to 0.2f, 272.5f to 9.5f, 17.5f to 0.76f, 47.5f to 1.71f, 22.5f to 10.2f, 132.5f to 0.57f)
        val light = listOf(0.54f, 0.23f, 0.32f, 0.45f, 0.71f, 0.76f, 0.55f, 0.55f, 0.51f, 0.36f, 0.19f)
        assertEquals(listOf(10, 9, 7, 8, 12, 13, 8, 12, 1, 0, 13), series(measured.mapIndexed { at, (hue, colour) -> cover(hue, colour, light[at]) }))
    }

    @Test
    fun aPictureIsMeasured() {
        // The left half blue, the right half black, with an orange square in it.
        val pixels = IntArray(MEASURED_WIDTH * MEASURED_HEIGHT) { at ->
            val x = at % MEASURED_WIDTH
            val y = at / MEASURED_WIDTH
            if (x < 48) 0xFF2050C0.toInt() else if (x in 56..80 && y in 60..90) 0xFFE08020.toInt() else 0xFF000000.toInt()
        }
        val seen = measureCover(pixels)
        assertTrue("$seen", seen.hue in 250f..280f && seen.colour > 20f && seen.light in 0.2f..0.35f)
        assertTrue("$seen", seen.left in 0.03f..0.6f && seen.top in 0.13f..0.77f && seen.size in 0.39f..0.53f)
        assertEquals(seen, CoverMeasure.read(seen.write()))
        assertNull(CoverMeasure.read("1 2 x"))
        assertNull(CoverMeasure.read(null))
        // Nothing but black has no hue, and nothing breaks.
        assertEquals(0f, measureCover(IntArray(MEASURED_WIDTH * MEASURED_HEIGHT) { 0xFF000000.toInt() }).colour, 0f)
    }

    @Test
    fun aLightCoverIsTurnedDown() {
        assertEquals(1f, cover(0f, 10f, 0.3f).veil(open = false), 0f)
        assertEquals(0.75f, cover(0f, 10f, 0.95f).veil(open = false), 0f)
        assertTrue(cover(0f, 80f, 0.5f).veil(open = true) < cover(0f, 80f, 0.5f).veil(open = false))
    }
}
