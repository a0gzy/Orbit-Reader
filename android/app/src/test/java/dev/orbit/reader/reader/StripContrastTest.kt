package dev.orbit.reader.reader

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.mix
import org.junit.Assert.assertTrue
import org.junit.Test

/** Everything on the strip can be read in the light of every book: small words need 4.5, large figures and signs 3. */
class StripContrastTest {
    private class Pair(val what: String, val words: Color, val ground: Color, val least: Float)

    private fun pairs(c: Night): List<Pair> = buildList {
        for ((name, land) in listOf("upper ground" to c.landTop, "lower ground" to c.landLow)) {
            add(Pair("minutes on the $name", c.title, land, 4.5f))
            add(Pair("words under them on the $name", c.quiet, land, 4.5f))
            add(Pair("percent on the $name", c.lamp, land, 3f))
        }
        // They are small words, too.
        add(Pair("round numbers", if (c.dark) mix(c.landTop, c.quiet, 0.9f) else c.quiet, c.landTop, 4.5f))
        add(Pair("small words in the bar", c.hush, c.shelf, 4.5f))
        add(Pair("words in the bar", c.text, c.shelf, 4.5f))
        add(Pair("signs in the bar", c.soft, c.shelf, 3f))
        add(Pair("the name in the upper line", c.title, c.skyTop, 4.5f))
        add(Pair("the chapter in the upper line", c.quiet, c.skyTop, 4.5f))
        add(Pair("the plate", c.quiet, c.shelf, 4.5f))
        add(Pair("the number on the plate", mix(c.soft, c.lamp, 0.45f), c.shelf, 3f))
        add(Pair("a number on what is read", c.onRead, c.readLast, 3f))
        add(Pair("a number on what is left", c.onRead, c.left, 3f))
        add(Pair("a read number under the finger", c.onUnder, c.underRead, 3f))
        add(Pair("a number under the finger", c.onRest, c.underRest, 3f))
        for (tone in 0..1) add(Pair("a number on tone $tone", c.onRest, c.rest(tone), 3.5f))
        add(Pair("a sign on the lamp", c.ink, c.lamp, 3f))
        add(Pair("flags in the sky", c.quiet, c.skyLow, 3f))
    }

    @Test
    fun everythingCanBeReadInEveryLight() {
        val bad = ArrayList<String>()
        for (palette in 0..13) for ((name, night) in listOf("night" to Night.dark(palette, false), "black" to Night.dark(palette, true), "day" to Night.light(palette))) {
            for (pair in pairs(night)) {
                val found = contrast(pair.words.toArgb(), pair.ground.toArgb())
                if (found < pair.least) bad += "$name $palette, ${pair.what}: %.2f instead of ${pair.least}".format(found)
            }
        }
        assertTrue(bad.joinToString("\n"), bad.isEmpty())
    }

    @Test
    fun onEInkEverythingIsBlackOnWhite() {
        for (dark in listOf(false, true)) for (pair in pairs(Night.ink(dark))) {
            // Nothing is mixed there, and the number at the lamp is written in two halves, white on black and black on white.
            if (pair.what == "round numbers" || pair.what == "a number on what is left") continue
            assertTrue(pair.what, contrast(pair.words.toArgb(), pair.ground.toArgb()) > 20f)
        }
    }
}
