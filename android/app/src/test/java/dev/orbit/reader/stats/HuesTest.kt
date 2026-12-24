package dev.orbit.reader.stats

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PALETTES
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HuesTest {
    /** Contrast of two packed colours as the guidelines for readable text count it, 1 to 21. */
    private fun contrast(a: Int, b: Int): Float {
        fun linear(channel: Int): Double = (channel / 255.0).let { if (it <= 0.04045) it / 12.92 else Math.pow((it + 0.055) / 1.055, 2.4) }
        fun light(c: Int) = 0.2126 * linear(c shr 16 and 255) + 0.7152 * linear(c shr 8 and 255) + 0.0722 * linear(c and 255) + 0.05
        return (maxOf(light(a), light(b)) / minOf(light(a), light(b))).toFloat()
    }

    private fun contrast(a: Color, b: Color) = contrast(a.toArgb(), b.toArgb())

    /** A chart lies on the night of whatever book is open: on the upper and the lower sky of all of them. */
    private fun grounds(dark: Boolean): List<Int> = PALETTES.indices.flatMap { palette ->
        (if (dark) Night.dark(palette, black = false) else Night.light(palette)).let { listOf(it.room, it.skyTop, it.skyLow) }
    }.map { it.toArgb() }

    private fun nameOf(palette: Int) = CHART_HUES[palette].name

    @Test
    fun convertsColours() {
        assertEquals(0xFFFFFFFF.toInt(), rgb(Tone(1f, 0f, 0f)))
        assertEquals(0xFF000000.toInt(), rgb(Tone(0f, 0f, 0f)))
        val lab = FloatArray(3)
        oklab(0xFFCB5A5C.toInt(), lab)
        assertEquals(0.61f, lab[0], 0.005f)
        // What the screen cannot show keeps its lightness.
        oklab(rgb(Tone(0.7f, 0.4f, 205f)), lab)
        assertEquals(0.7f, lab[0], 0.01f)
        assertEquals(21f, contrast(0xFF000000.toInt(), 0xFFFFFFFF.toInt()), 0.01f)
    }

    /** One row for every palette, in the same order, or a book would change its colour between the shelf and its charts. */
    @Test
    fun knowsEveryPalette() {
        assertEquals(PALETTES.size, CHART_HUES.size)
        for ((palette, hue) in CHART_HUES.withIndex()) {
            val own = PALETTES[palette].hue ?: continue
            val far = Math.abs(hue.bar(true, 0).hue - own) % 360
            assertTrue("${hue.name}: $own", minOf(far, 360 - far) <= 14f)
        }
    }

    @Test
    fun everyColourCanBeSeenAndRead() {
        for (dark in listOf(true, false)) for (shade in 0 until SHADES) for (palette in CHART_HUES.indices) {
            val hue = CHART_HUES[palette]
            val name = "${hue.name} dark=$dark shade=$shade"
            for (ground in grounds(dark)) {
                assertTrue("bar $name", contrast(rgb(hue.bar(dark, shade)), ground) >= if (shade > 0) 2.4f else 2.7f)
                // In the dark figures and small letters are written in it.
                assertTrue("glow $name", contrast(rgb(hue.glow(dark, shade)), ground) >= if (dark) 4.5f else 3f)
            }
            for (cloth in 0..1) {
                val ink = inkOf(HueChoice(palette, shade, cloth), dark)
                assertTrue("text $name", contrast(ink.on, ink.deep) >= 4.5f && contrast(ink.on, ink.foot) >= 4.5f)
                // Figures are written in it on the cloth, and the small words that lead to the page of the book.
                assertTrue("shine $name", contrast(ink.shine, ink.deep) >= 4.5f && contrast(ink.shine, ink.foot) >= 4.5f)
                assertTrue("stroke $name", contrast(ink.stroke, ink.deep) >= 3f)
            }
        }
    }

    @Test
    fun everyTwoBarsDiffer() {
        for (dark in listOf(true, false)) for (a in CHART_HUES.indices) for (b in 0 until a) {
            val far = apart(rgb(CHART_HUES[a].bar(dark, 0)), rgb(CHART_HUES[b].bar(dark, 0)))
            assertTrue("${nameOf(a)} and ${nameOf(b)}, dark=$dark: $far", far >= APART)
        }
        // The three shades of one palette have to be told apart as well.
        for (dark in listOf(true, false)) for (hue in CHART_HUES) for (a in 0 until SHADES) for (b in 0 until a) {
            val far = apart(rgb(hue.bar(dark, a)), rgb(hue.bar(dark, b)))
            assertTrue("${hue.name} $a and $b, dark=$dark: $far", far >= 0.08f)
        }
    }

    /** The longest days of two books lie side by side in the ring of the year. */
    @Test
    fun theLightOfABookKeepsItsHue() {
        for (a in CHART_HUES.indices) for (b in 0 until a) {
            val far = apart(rgb(CHART_HUES[a].glow(true, 0)), rgb(CHART_HUES[b].glow(true, 0)))
            assertTrue("${nameOf(a)} and ${nameOf(b)}: $far", far >= APART)
        }
        for (shade in 0 until SHADES) for (hue in CHART_HUES) {
            val far = apart(rgb(hue.bar(true, shade)), rgb(hue.glow(true, shade)))
            assertTrue("${hue.name} $shade: $far", far >= 0.075f)
        }
    }

    // ---- Who takes which shade.

    /** How far the nearest two of these books are from each other, when `within` books count as neighbours, in the light where they are nearer. */
    private fun nearest(palettes: List<Int>, within: Int = 7): Float {
        val shades = chooseShades(palettes)
        return listOf(true, false).minOf { dark ->
            val colours = palettes.indices.map { rgb(CHART_HUES[palettes[it]].bar(dark, shades[it])) }
            colours.indices.flatMap { at -> (maxOf(0, at - within) until at).map { apart(colours[it], colours[at]) } }.minOrNull() ?: 1f
        }
    }

    @Test
    fun aBookAloneHasTheColourOfItsPalette() {
        for (palette in CHART_HUES.indices) assertEquals(listOf(0), chooseShades(listOf(palette)))
        assertEquals(List(CHART_HUES.size) { 0 }, chooseShades(CHART_HUES.indices.toList()))
        assertTrue(chooseShades(emptyList()).isEmpty())
    }

    @Test
    fun neighboursDiffer() {
        // A series of eleven volumes, mostly in black covers, as the shelf gives out its palettes: two of them twice.
        assertTrue("${nearest(listOf(10, 9, 7, 8, 12, 13, 8, 0, 1, 11, 13))}", nearest(listOf(10, 9, 7, 8, 12, 13, 8, 0, 1, 11, 13)) >= APART)
        // All covers grey or black: there are four steps of grey, so every four books differ, and after them it begins anew.
        assertTrue("${nearest(List(20) { 12 + it % 2 }, within = 3)}", nearest(List(20) { 12 + it % 2 }, within = 3) >= APART)
        for (grey in 12..13) assertTrue(nearest(List(20) { grey }, within = 2) >= APART)
        // One palette for a whole series: its three tones take turns.
        for (palette in CHART_HUES.indices) assertTrue(nameOf(palette), nearest(List(12) { palette }, within = 2) >= 0.08f)
        // Every pair of palettes, one of them twice, and by turns.
        for (a in CHART_HUES.indices) for (b in CHART_HUES.indices) if (a != b) {
            assertTrue("${nameOf(a)}, ${nameOf(b)}: ${nearest(listOf(a, b, a))}", nearest(listOf(a, b, a)) >= APART)
            // Four in a row of two hues that are neighbours themselves: side by side they keep apart, and the others nearly.
            assertTrue("${nameOf(a)}, ${nameOf(b)}: ${nearest(listOf(a, b, a, b), within = 2)}", nearest(listOf(a, b, a, b), within = 2) >= 0.07f)
            assertTrue("${nameOf(a)}, ${nameOf(b)}: ${nearest(listOf(a, b, a, b))}", nearest(listOf(a, b, a, b)) >= 0.055f)
        }
        // Many books share the palettes: the same tone comes again only after some others, and seldom within eight.
        val r = java.util.Random(5)
        val many = List(400) { r.nextInt(CHART_HUES.size) }
        val shades = chooseShades(many)
        fun again(back: Int) = (back until many.size).filter { many[it - back] == many[it] && shades[it - back] == shades[it] }
        for (back in 1..3) assertTrue("$back back: ${again(back)}", again(back).isEmpty())
        assertTrue("${(1..7).sumOf { again(it).size }}", (1..7).sumOf { again(it).size } <= 400 * 3 / 100)
        // Side by side no two of them could be taken for each other.
        assertTrue("${nearest(many, within = 1)}", nearest(many, within = 1) >= 0.07f)
        assertTrue("${nearest(many, within = 2)}", nearest(many, within = 2) >= 0.055f)
    }

    @Test
    fun aColourStaysWhateverComesLater() {
        val r = java.util.Random(11)
        val books = List(60) { r.nextInt(CHART_HUES.size) }
        val all = chooseShades(books)
        for (count in books.indices) assertEquals(all.take(count), chooseShades(books.take(count)))
    }

    /** The spine in the pile is the one on the shelf: the same cloth and the same letters, whatever light is on. */
    @Test
    fun theClothIsThatOfTheShelf() {
        for (palette in CHART_HUES.indices) for (cloth in 0..1) for (dark in listOf(true, false)) {
            val ink = inkOf(HueChoice(palette, 1, cloth), dark)
            val own = Night.ofBook(palette)
            assertEquals(own.clothTop(cloth), ink.deep)
            assertEquals(own.clothFoot(cloth), ink.foot)
            assertEquals(own.name, ink.on)
        }
    }
}
