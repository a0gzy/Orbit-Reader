package dev.orbit.reader.reader

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.mix
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The light of the menu on pages with colours of their own. */
class StripPaperTest {
    private val papers = ReaderTheme.entries.filter { it != ReaderTheme.App && it != ReaderTheme.Custom }
    private fun on(palette: Int, theme: ReaderTheme, program: Night = Night.dark(palette, false)) = lightOn(program, Color(theme.paper), Color(theme.ink), theme.dark, false)

    @Test
    fun theColoursOfALightCanBeReadAndMadeAgain() {
        for (palette in 0..13) for (light in listOf(Night.dark(palette, false), Night.dark(palette, true), Night.light(palette))) {
            assertEquals(palette, paletteOf(light))
            // In the right order: every role has the same colour again.
            assertArrayEquals(tonesOf(light), tonesOf(Night(tonesOf(light), light.dark)))
        }
    }

    @Test
    fun onItsOwnPaperTheDayIsTheDayOfTheProgram() {
        for (palette in 0..13) {
            val day = Night.light(palette)
            val made = tonesOf(lightOn(Night.dark(palette, false), day.page, day.print, dark = false, black = false))
            // Only the upper edge of the sky is the page itself here, and nobody asks for the air by day.
            val known = tonesOf(day)
            for (role in known.indices) if (role !in 33..37) assertTrue("palette $palette, colour $role", near(known[role], made[role]))
        }
    }

    private fun near(a: Int, b: Int) = listOf(16, 8, 0).all { kotlin.math.abs((a shr it and 255) - (b shr it and 255)) <= 1 }

    @Test
    fun aLightPageHasADayAndADarkOneANight() {
        for (theme in papers) for (palette in 0..13) for (program in listOf(Night.dark(palette, false), Night.light(palette))) {
            val light = on(palette, theme, program)
            assertEquals(theme.dark, light.dark)
            assertEquals(Color(theme.paper), light.page)
            assertEquals(Color(theme.paper), light.skyTop)
            assertEquals(palette, paletteOf(light))
        }
    }

    /** Small words need 4.5, large figures and signs 3; chapters have to be seen on the page they lie on. */
    @Test
    fun everythingCanBeReadOnEveryPageInEveryLight() {
        val bad = ArrayList<String>()
        for (theme in papers) for (palette in 0..13) {
            val c = on(palette, theme)
            fun check(what: String, words: Color, ground: Color, least: Float) {
                val found = contrast(words.toArgb(), ground.toArgb())
                if (found < least) bad += "$theme $palette, $what: %.2f instead of $least".format(found)
            }
            check("the name on the page", c.title, c.page, 4.5f)
            check("the chapter on the page", c.quiet, c.page, 4.5f)
            check("the way out", c.text, c.page, 4.5f)
            check("a lamp on the page", c.lamp, c.page, 2.9f)
            for (land in listOf(c.landTop, c.landLow)) {
                check("minutes", c.title, land, 4.5f)
                check("words under them", c.quiet, land, 4.5f)
                check("percent", c.lamp, land, 3f)
            }
            check("words in the bar", c.text, c.shelf, 4.5f)
            check("small words in the bar", c.hush, c.shelf, 4.5f)
            check("signs in the bar", c.soft, c.shelf, 3f)
            check("the plate", c.quiet, c.shelf, 4.5f)
            check("the number on the plate", mix(c.soft, c.lamp, 0.45f), c.shelf, 3f)
            check("a sign on the lamp", c.ink, c.lamp, 3f)
            check("a number on what is read", c.onRead, c.readLast, 3f)
            check("a number under the finger", c.onRest, c.underRest, 3f)
            for (tone in 0..1) check("a number on tone $tone", c.onRest, c.rest(tone), 3.5f)
            check("chapters on the page", c.rest(0), c.page, 1.25f)
            check("the other chapters on the page", c.rest(1), c.page, 1.12f)
            check("read chapters on the page", c.readLast, c.page, 1.6f)
        }
        assertTrue(bad.size.toString() + "\n" + bad.take(60).joinToString("\n"), bad.isEmpty())
    }
}
