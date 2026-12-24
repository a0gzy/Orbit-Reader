package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

class StripFrameTest {
    @Test
    fun theWayBackNeverLiesOnThePercentOfTheLamp() {
        // As wide as they are measured: "Вернуться на 33 %" and "33 %", with letters of 100 and of 130 percent.
        for ((window, letters, whole) in listOf(Triple(411f, 1f, true), Triple(360f, 1f, false), Triple(360f, 1.3f, false), Triple(1280f, 1.3f, true))) {
            val frame = stripFrame(window, 800f, Covered(), StripWants(700f, 340f, 130f, letters))
            val width = frame.line.width
            val long = 62f * letters + 25f
            val short = 15f * letters + 25f
            for (lamp in 0..20) for (ring in 0..20) {
                assertTrue(wayBackFits(width * ring / 20, width * lamp / 20, width, short, frame))
                if (whole) assertTrue("$window: the lamp at $lamp, the ring at $ring", wayBackFits(width * ring / 20, width * lamp / 20, width, long, frame))
            }
            // On the smallest phone there is no room for the sentence beside a lamp in the middle.
            if (!whole) assertFalse(wayBackFits(width * 0.35f, width * 0.5f, width, long, frame))
        }
    }

    /** His seven buttons, and all fifteen of them. */
    private val usual = StripWants(wide = 720f, narrow = 372f, corner = 150f)
    private val all = StripWants(wide = 1640f, narrow = 800f, corner = 150f)
    private fun large(wants: StripWants) = StripWants(wants.wide * 1.2f, wants.narrow * 1.16f, wants.corner * 1.25f, 1.3f)

    private val screens = listOf(
        1280f to 752f, 1100f to 720f, 800f to 1232f, 411f to 905f, 390f to 844f, 360f to 640f, 905f to 411f, 740f to 360f, 1920f to 1080f,
    )

    @Test
    fun theWayBackStandsBetweenTheLineAndTheBar() {
        var seen = 0
        for ((width, height) in screens) for (wants in listOf(usual, large(usual))) {
            val f = stripFrame(width, height, Covered(top = 24f), wants)
            if (!f.roomy) continue
            val half = 62f * wants.letters + 25f
            val round = BACK_HIGH / 2
            for (ring in 0..40) for (lamp in listOf(0f, 0.5f, 1f)) {
                val s = wayBackAt(f.line.width * ring / 40, f.line.width * lamp, f.line.width, half, f.beside(half), f.backOver)
                val top = f.backTop(s, half)
                val name = "$width x $height ${wants.letters}: the ring at $ring of 40, the lamp at $lamp"
                assertTrue(name, top + BACK_HIGH <= f.barTop - 1.9f)
                // Its ends are round: every point of them stays under the line.
                for (step in 0..18) {
                    val turn = PI / 2 * step / 18
                    val x = half - round + round * sin(turn).toFloat()
                    val y = top + round - round * cos(turn).toFloat()
                    assertTrue(name, y > f.line.y(s - x) + 0.5f && y > f.line.y(s + x) + 0.5f)
                }
                seen++
            }
        }
        assertTrue(seen > 0)
    }

    @Test
    fun everythingStandsOverEachOtherInsideOfTheWindow() {
        for ((width, height) in screens) for (wants in listOf(usual, all, large(usual), large(all))) for (covered in listOf(Covered(), Covered(32f, 28f, 0f, 24f), Covered(bottom = 48f))) {
            val f = stripFrame(width, height, covered, wants)
            val name = "$width x $height ${wants.letters}"
            val foot = height - covered.bottom
            assertTrue(name, f.barTop + f.barHigh <= foot - 5.9f)
            assertTrue(name, f.barLeft >= covered.left && f.barRight <= width - covered.right && f.barRight - f.barLeft > 150f)
            assertTrue(name, f.line.left >= covered.left + 17f && f.line.left + f.line.width <= width - covered.right - 17f)
            // Percent and minutes stand under each other, whatever the size of the letters.
            val below = if (f.beside) f.barTop else f.wordsTop
            assertTrue("$name: ${below - f.line.low}", below - f.line.low >= f.percent * 1.08f + 5f)
            if (!f.beside) assertTrue(name, f.wordsTop + f.wordsHigh <= f.barTop)
            assertTrue(name, f.wordsTop + f.wordsHigh <= foot)
            // Beside the book the line lies lower: the minutes stand under it there too.
            assertTrue(name, f.line.y(covered.left - f.line.left) < f.wordsTop + 6f)
            assertTrue(name, f.mist >= covered.top && f.mist < f.crest - 40f)
            // The page ends over the lamp and the flags, and on e-ink at a line a little higher.
            assertTrue(name, f.ends < f.crest - f.measures.stands - f.measures.lamp && f.ends < f.crest - f.measures.rises && f.rule < f.ends && f.rule > f.mist)
            // Under the horizon the way back has room for a finger only where nothing stands close below it.
            assertEquals(name, f.beside && height - covered.top - covered.bottom >= 520f, f.roomy)
            // Most of the page stays in sight.
            assertTrue("$name: ${(height - f.crest) / height}", (height - f.crest) / height < if (height < 520f) 0.45f else if (height < 700f) 0.4f else 0.35f)
        }
    }

    @Test
    fun onATabletTheMinutesStandBesideTheBar() {
        val lying = stripFrame(1280f, 752f, Covered(), usual)
        assertTrue(lying.beside && lying.form == BarForm.Wide)
        assertTrue(lying.barRight - lying.barLeft >= usual.wide)
        // As on the PC: a sixth of the window.
        assertEquals(0.17f, (752f - lying.crest) / 752f, 0.02f)
        // All buttons at once stand closer together, their words become small.
        assertTrue(stripFrame(1280f, 752f, Covered(), all).let { it.beside && it.form == BarForm.Narrow })
        // Held upright it has the width for the words, but not for the minutes as well.
        assertTrue(stripFrame(800f, 1232f, Covered(), usual).let { !it.beside && it.form == BarForm.Wide })
    }

    @Test
    fun onAPhoneTheyStandAboveIt() {
        val phone = stripFrame(411f, 905f, Covered(), usual)
        assertFalse(phone.beside)
        assertEquals(BarForm.Narrow, phone.form)
        assertEquals(391f, phone.barRight - phone.barLeft, 0.1f)
        // Lying, it has no height for them.
        val lying = stripFrame(905f, 411f, Covered(), usual)
        assertTrue(lying.beside && lying.form == BarForm.Narrow)
        assertTrue(411f - lying.crest < 110f)
    }

    @Test
    fun allOfItSinksOutOfTheWindow() {
        for ((width, height) in screens) {
            val f = stripFrame(width, height, Covered(bottom = 24f), usual)
            assertTrue(f.crest - f.measures.stands - f.measures.lamp * 2 + f.sinks > height)
            assertTrue(f.barTop + f.barSinks > height && f.wordsTop + f.barSinks > height)
        }
    }
}
