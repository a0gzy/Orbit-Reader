package dev.orbit.reader.look

import androidx.compose.ui.graphics.Color
import dev.orbit.reader.data.ThemeMode
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NightTest {
    private fun packed(c: Color): Int = listOf(c.red, c.green, c.blue).fold(255) { all, part -> (all shl 8) or (part * 255).roundToInt() }
    private fun contrast(a: Color, b: Color): Float = contrast(packed(a), packed(b))

    /** Every theme with the light of every book. */
    private val all: List<Pair<String, Night>> = PALETTES.indices.flatMap { at ->
        listOf("night $at" to Night.dark(at, false), "black $at" to Night.dark(at, true), "day $at" to Night.light(at))
    } + listOf(LightChoice.Moon, LightChoice.Pearl).flatMap { light ->
        val at = requireNotNull(light.palette)
        listOf("night $light" to Night.dark(at, false, light), "black $light" to Night.dark(at, true, light), "day $light" to Night.light(at, light))
    } + listOf("e-ink" to Night.ink(false), "e-ink at night" to Night.ink(true))

    @Test
    fun wordsCanBeReadOnEveryGround() {
        for ((name, c) in all) {
            fun check(what: String, words: Color, ground: Color, least: Float) = contrast(words, ground).let { assertTrue("$name: $what has only $it", it >= least) }
            for ((ground, colour) in listOf("room" to c.room, "floor" to c.floor, "shelf" to c.shelf, "well" to c.well, "sky" to c.skyTop, "low sky" to c.skyLow, "land" to c.landTop, "low land" to c.landLow)) {
                check("text on $ground", c.text, colour, 4.5f)
                check("quiet on $ground", c.quiet, colour, 4.5f)
                check("title on $ground", c.title, colour, 4.5f)
                check("lamp on $ground", c.lamp, colour, 3f)
                check("soft on $ground", c.soft, colour, 4.5f)
            }
            check("words on the lamp", c.ink, c.lamp, 4.5f)
            check("the page", c.print, c.page, 7f)
            check("a warning", c.wrong, c.shelf, 4.5f)
            check("numbers on read chapters", c.onRead, c.readLast, 3f)
            check("numbers on others", c.onRest, c.rest(0), 4f)
            check("numbers on others", c.onRest, c.rest(1), 4f)
        }
    }

    @Test
    fun aBookKeepsItsColoursInEveryTheme() {
        for (at in PALETTES.indices) {
            val own = Night.ofBook(at)
            assertTrue(own === Night.ofBook(at))
            assertEquals(Night.dark(at, false).clothTop(0), own.clothTop(0))
            // The name on the cloth: large letters.
            for (tone in 0..1) assertTrue("$at $tone", contrast(own.name, own.clothTop(tone)) >= 3f && contrast(own.text, own.clothLit(tone)) >= 4.5f)
        }
    }

    @Test
    fun aBlackGroundIsBlackAndTheLightStays() {
        for (at in PALETTES.indices) {
            val black = Night.dark(at, true)
            assertEquals(listOf(Color.Black, Color.Black, Color.Black), listOf(black.room, black.floor, black.landLow))
            assertEquals(listOf(Night.dark(at, false).lamp, Night.dark(at, false).text), listOf(black.lamp, black.text))
            // A sheet still lies above the ground.
            assertTrue(black.shelf != Color.Black)
        }
    }

    @Test
    fun oneLightGoesOverIntoAnother() {
        val (from, to) = Night.dark(0, false) to Night.dark(6, false)
        assertTrue(from.mix(to, 0f) === from && from.mix(to, 1f) === to)
        val half = from.mix(to, 0.5f)
        assertTrue(half.lamp != from.lamp && half.lamp != to.lamp && half.dark)
        // Between the channels: a red on its way to a green does not pass yellow.
        assertEquals(0xFF808000.toInt(), mixed(0xFFFF0000.toInt(), 0xFF00FF00.toInt(), 0.5f))
    }

    @Test
    fun aThemeTakesTheLightOfTheBookOrItsOwn() {
        fun night(light: LightChoice, book: Int) = nightOf(Theme(ThemeMode.Dark, light, black = false, eink = false), dark = true, book = book)
        assertEquals(Night.ofBook(3).lamp, night(LightChoice.Book, 3).lamp)
        assertEquals(night(LightChoice.Sea, 3).lamp, night(LightChoice.Sea, 9).lamp)
        assertEquals(listOf(null, 6, 5, 8, 10, 2, 7, 9), LightChoice.entries.map { it.palette })
        assertEquals(listOf("book", "sea", "forest", "dusk", "lilac", "ember", "moon", "pearl"), LightChoice.entries.map { it.key })
        for (light in listOf(LightChoice.Moon, LightChoice.Pearl)) {
            val chosen = night(light, 1)
            assertEquals(1f, chosen.lunar)
            assertEquals(0f, nightOf(Theme(ThemeMode.System, light, false, false), false, 0).lunar)
            assertEquals(0.5f, chosen.mix(night(LightChoice.Book, 7), 0.5f).lunar)
            assertEquals(0f, nightOf(Theme(ThemeMode.Dark, light, false, true), true, 0).lunar)
        }
        assertTrue(nightOf(Theme(ThemeMode.Dark, LightChoice.Sea, black = true, eink = true), dark = false, book = 0).eink)
    }
}
