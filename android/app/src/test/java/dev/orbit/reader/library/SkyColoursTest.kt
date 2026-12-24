package dev.orbit.reader.library

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.toArgb
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PALETTES
import dev.orbit.reader.look.contrast
import org.junit.Assert.assertEquals
import org.junit.Test

class SkyColoursTest {
    private val nights: Map<String, Night> = PALETTES.indices.flatMap {
        listOf("night $it" to Night.dark(it, black = false), "black $it" to Night.dark(it, black = true), "day $it" to Night.light(it))
    }.toMap() + mapOf("paper" to Night.ink(false), "dark paper" to Night.ink(true))

    private fun reads(letters: Color, ground: Color): Boolean = contrast(letters.compositeOver(ground).toArgb(), ground.toArgb()) >= 4.5f

    /** Every word of the sky on everything it may stand on, the light of the lamp included, in the light of every book. */
    @Test
    fun everyWordOfTheSkyIsReadable() {
        val bad = ArrayList<String>()
        for ((name, c) in nights) {
            fun check(what: String, ground: Color, letters: List<Color>) = letters.forEach { if (!reads(it, ground)) bad += "$what, $name" }
            // Where words begin less than a third of the halo is left.
            fun lit(ground: Color) = if (c.eink) ground else c.glow.copy(alpha = if (c.dark) 0.15f else 0.05f).compositeOver(ground)
            for (ground in listOf(c.skyTop, c.skyLow, lit(c.skyTop), lit(c.skyLow))) {
                check("words", ground, listOf(c.title, c.text, c.quiet, c.soft))
                check("percent beside the disc", ground, listOf(if (c.dark) c.lamp else c.title))
            }
            for (ground in listOf(c.moonTop, c.moonLow)) check("percent and numbers on the disc", ground, listOf(c.title))
            check("the lamp button", c.lamp, listOf(c.ink))
            check("hours", c.landTop, listOf(c.quiet.copy(alpha = if (c.dark && !c.eink) 0.85f else 1f)))
            check("today on the ground", c.landLow, listOf(c.title, c.quiet))
            check("plates", c.shelf, listOf(c.title, c.text, c.quiet))
        }
        assertEquals(emptyList<String>(), bad)
    }
}
