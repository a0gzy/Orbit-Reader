package dev.orbit.reader.library

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.toArgb
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PALETTES
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.mix
import org.junit.Assert.assertTrue
import org.junit.Test

/** Every book in every light: what is written on the shelf can be read. */
class ShelfColoursTest {
    private val worst = java.util.TreeMap<String, Float>()
    private fun words(what: String, ink: Color, ground: Color, least: Float = 4.5f) {
        val now = contrast(ink.toArgb(), ground.toArgb())
        worst[what] = minOf(worst[what] ?: 99f, now / least)
    }
    private fun told() = assertTrue(worst.filterValues { it < 1f }.entries.joinToString { "${it.key} %.2f".format(it.value) }, worst.values.all { it >= 1f })

    @Test
    fun titlesOnTheCloth() {
        for (palette in PALETTES.indices) for (tone in 0..1) {
            val own = Night.ofBook(palette)
            for (step in 0..4) {
                val glow = step / 4f
                val ink = mix(own.name, own.text, glow)
                words("name on top at $glow", ink, mix(own.clothTop(tone), own.clothLit(tone), glow))
                words("name on foot at $glow", ink, mix(own.clothFoot(tone), own.clothLit(tone), glow))
            }
            words("name by day", own.text, mix(own.clothLit(tone), own.clothTop(tone), 0.8f))
            words("name by day at the top", own.text, own.clothLit(tone))
        }
        told()
    }

    @Test
    fun wordsOnTheFlap() {
        for (palette in PALETTES.indices) {
            val own = Night.ofBook(palette)
            for (ground in listOf(own.tag, mix(own.tag, own.act, FLAP_LIGHT))) {
                words("title of a flap", own.title, ground)
                words("state on a flap", own.text, ground)
                words("lesser words on a flap", own.quiet, ground)
                words("stars on a flap", own.soft, ground)
                words("button on a flap", own.lamp, ground, 3f)
            }
            words("words on its button", own.ink, own.lamp)
        }
        told()
    }

    @Test
    fun whatStandsOnTheGround() {
        fun lights(palette: Int) = listOf(Night.dark(palette, black = false), Night.dark(palette, black = true), Night.light(palette), Night.ink(false), Night.ink(true))
        for (palette in PALETTES.indices) for (c in lights(palette)) {
            for (ground in listOf(c.landTop, c.landLow)) {
                words("name of a group", if (c.dark && !c.eink) c.name else c.text, ground)
                words("note of a group", c.quiet, ground)
                words("percent", c.text, ground)
                words("stars", c.soft, ground)
            }
            // The place of the open book, where its words stand.
            for (share in listOf(0.45f, 0.85f)) {
                val ground = if (c.eink) c.text else if (c.dark) mix(c.glow.copy(alpha = 0.08f), mix(c.glow, c.lamp, 0.14f).copy(alpha = 0.78f), share).compositeOver(c.landTop)
                else mix(c.lamp.copy(alpha = 0.05f), c.lamp.copy(alpha = 0.24f), share).compositeOver(c.landTop)
                words("opened", if (c.eink) c.room else if (c.dark) c.soft else c.title, ground)
                words("number of the opened", if (c.eink) c.room else c.title, ground)
            }
            // A book in Dropbox lets the ground through.
            if (!c.eink) for (book in PALETTES.indices) Night.ofBook(book).let { own ->
                for (glow in listOf(0f, 0.5f, 1f)) {
                    val ground = if (c.dark) mix(c.landTop, own.tag, 0.14f + 0.6f * glow) else mix(c.landTop, own.name, 0.18f)
                    words("name of a ghost at $glow", if (c.dark) mix(own.quiet, own.text, glow) else c.quiet, ground)
                }
            }
        }
        told()
    }
}
