package dev.orbit.reader.reader

import dev.orbit.reader.data.localDay
import dev.orbit.reader.data.localHour
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.LocalDateTime

class AutoReadingTest {
    private fun secondsForScreen(words: Int, average: Float, speed: Int): Float =
        1000f / ScrollPace.velocity(ScrollPace.counted(words, average), 1000f, speed)

    @Test
    fun scrollingPassesTheWordsOfAScreenAtTheChosenSpeed() {
        // 200 words on a screen at 240 words a minute: 50 seconds.
        assertEquals(50f, secondsForScreen(200, 200f, 240), 0.01f)
        // Twice the speed, half the time.
        assertEquals(25f, secondsForScreen(200, 200f, 480), 0.01f)
    }

    @Test
    fun screensOfPicturesDoNotRushPast() {
        val usual = secondsForScreen(200, 200f, 240)
        val picture = secondsForScreen(0, 200f, 240)
        assertTrue("$picture of $usual", picture > usual * 0.3f && picture < usual)
        // A chapter without a single word still moves at a sane speed.
        assertEquals(5f, secondsForScreen(0, 0f, 240), 0.01f)
    }

    @Test
    fun theWaitAtTheEndOfAChapterIsTheTimeToReadTheRest() {
        assertEquals(25f, ScrollPace.waitFor(100, 240), 0.01f)
        assertEquals(2f, ScrollPace.waitFor(0, 240), 0.01f)
        assertEquals(400f, ScrollPace.waitFor(400, 60), 0.01f)
        assertEquals("12 с", countdown(12))
        assertEquals("1 мин 45 с", countdown(105))
    }

    @Test
    fun aPauseDoesNotStartTheWaitAtTheEndAgain() {
        val chapter = Any()
        val end = ChapterEnd()
        var asked = 0
        fun wait(whole: Float, speed: Int = 200, at: Any = chapter) = end.wait(at, speed, 10f) { asked++; whole }
        assertEquals(30f, wait(40f), 0.01f)
        // The menu was opened and closed meanwhile.
        assertEquals(20f, wait(40f), 0.01f)
        assertEquals(1, asked)
        assertEquals(0.5f, end.passed, 0.01f)
        // Twice the speed: half of the wait is still over, and the rest is shorter.
        assertEquals(0f, wait(20f, speed = 400), 0.01f)
        // Scrolled back and down again, or another chapter: from the beginning.
        end.leave()
        assertEquals(30f, wait(40f), 0.01f)
        assertEquals(5f, wait(15f, at = Any()), 0.01f)
    }

    @Test
    fun theEyesDriftToTheMiddleOfTheScreenAndNeverLeaveIt() {
        val chapter = Any()
        val line = ReadingLine()
        // A chapter a little longer than the screen: at its end the eyes are still near the top.
        line.follow(chapter, 0f, 1000f, 0f)
        line.follow(chapter, 100f, 1000f, 100f)
        assertEquals(110f, line.y, 0.01f)
        // A long one: by its end they have come to the middle, and stay there.
        var top = 100f
        repeat(60) { top += 100f; line.follow(chapter, top, 1000f, 100f) }
        assertEquals(top + 500f, line.y, 1f)
        // A finger that throws the text on takes the eyes with it, back as well as forward.
        line.follow(chapter, top + 3000f, 1000f, 0f)
        assertEquals(top + 3000f, line.y, 0.01f)
        line.follow(chapter, 0f, 1000f, 0f)
        assertEquals(500f, line.y, 0.01f)
        // The next chapter is read from its first line, also when it is pulled down a little.
        line.follow(Any(), -40f, 1000f, 0f)
        assertEquals(0f, line.y, 0.01f)
    }

    @Test
    fun buttonsStepToRoundSpeeds() {
        assertEquals(240, stepped(231, +1))
        assertEquals(230, stepped(231, -1))
        assertEquals(250, stepped(240, +1))
        assertEquals(230, stepped(240, -1))
    }

    @Test
    fun hoursAndDaysAreThoseOfTheCalendar() {
        assertEquals(2026122220u, localHour(LocalDateTime.of(2026, 12, 22, 20, 59)))
        assertEquals(2027010100u, localHour(LocalDateTime.of(2027, 1, 1, 0, 0)))
        assertEquals(20260205u, localDay(LocalDate.of(2026, 2, 5)))
    }
}
