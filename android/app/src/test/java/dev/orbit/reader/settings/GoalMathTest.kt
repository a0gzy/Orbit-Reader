package dev.orbit.reader.settings

import androidx.compose.ui.geometry.Offset
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class GoalMathTest {
    private fun plain(text: String) = text.replace('\u00A0', ' ')

    @Test
    fun theDialGoesWithTheClockFromTheTop() {
        assertEquals(0f, dialTurn(0f, -1f), 0.0001f)
        assertEquals(0.25f, dialTurn(1f, 0f), 0.0001f)
        assertEquals(0.5f, dialTurn(0f, 1f), 0.0001f)
        assertEquals(0.75f, dialTurn(-1f, 0f), 0.0001f)
    }

    @Test
    fun whatHangsOnACircleHangsWhereTheFingerPointed() {
        val middle = Offset(100f, 60f)
        for (step in 0 until 24) {
            val at = onCircle(middle, 40f, step / 24f)
            assertEquals(40f, (at - middle).getDistance(), 0.001f)
            assertEquals(step / 24f, dialTurn(at.x - middle.x, at.y - middle.y) % 1f, 0.0001f)
        }
        assertEquals(20f, onCircle(middle, 40f, 0f).y, 0.001f)
    }

    @Test
    fun aFingerNeverSlipsOverTheTop() {
        assertEquals(1f, dialFollow(0.97f, 0.02f), 0f)
        assertEquals(0f, dialFollow(0.03f, 0.98f), 0f)
        assertEquals(0.4f, dialFollow(0.3f, 0.4f), 0f)
        // Round and round it goes: at the end it stays until the finger comes back.
        var at = 0.9f
        for (next in listOf(0.95f, 0.99f, 0.01f, 0.05f, 0.2f)) at = dialFollow(at, next)
        assertEquals(1f, at, 0f)
        assertEquals(0.8f, dialFollow(at, 0.8f), 0f)
    }

    @Test
    fun aFingerTakesTheGoalWhereItIs() {
        // Half an hour is set, the finger comes down at the upper left, more than half a turn away: the lamp comes to it and does not slip to nothing.
        val far = DialHand(dialShare(30), 125f / 180f, byLamp = false)
        assertEquals(125, dialMinutes(far.at))
        assertEquals(120, dialMinutes(far.follow(120f / 180f)))
        assertEquals(150, dialMinutes(far.follow(150f / 180f)))
        // From two and a half hours to the half hour on the other side.
        assertEquals(30, dialMinutes(DialHand(dialShare(150), 30f / 180f, byLamp = false).follow(30f / 180f)))
    }

    @Test
    fun theLampKeepsItsDistanceToTheFinger() {
        val start = dialShare(30)
        // Taken a little beside its middle it does not move by the touch alone.
        val hand = DialHand(start, start + 0.02f, byLamp = true)
        assertEquals(start, hand.at, 0f)
        assertEquals(start, hand.follow(start + 0.02f), 0.0001f)
        assertEquals(60, dialMinutes(hand.follow(dialShare(60) + 0.02f)))
        // At the very top the finger may lie at the left of a lamp that stands at nothing: to the right it goes up, to the left it stays.
        val none = DialHand(0f, 0.99f, byLamp = true)
        assertEquals(0f, none.follow(0.97f), 0f)
        assertEquals(0.03f, none.follow(0.02f), 0.0001f)
        val all = DialHand(1f, 0.01f, byLamp = true)
        assertEquals(1f, all.follow(0.03f), 0f)
        assertEquals(0.94f, all.follow(0.95f), 0.0001f)
    }

    @Test
    fun fourteenDaysStandSideBySide() {
        for (room in listOf(320f, 371f, 438f, 730f, 868f)) {
            val place = columnsOf(20f, room, 14)
            assertEquals(20f, place.left(0), 0f)
            assertTrue("$room", place.end <= 20f + room + 0.01f && place.wide > place.step * 0.7f)
            for (day in 0 until 14) assertEquals(day, place.at(place.left(day) + place.wide / 2))
            assertEquals(-1, place.at(10f))
            assertEquals(-1, place.at(20f + room + 40f))
        }
        // A day of five hours does not press the others flat, and a high goal stays under the edge.
        assertEquals(150f, mostOf(listOf(10f, 300f), 30f), 0f)
        assertEquals(60f, mostOf(listOf(10f, 12f), 30f), 0f)
        assertTrue(mostOf(listOf(10f), 240f) > 240f)
        assertEquals(60f, mostOf(emptyList(), 0f), 0f)
    }

    @Test
    fun minutesStandOnStepsOfFive() {
        for (minutes in 0..DIAL_MINUTES step DIAL_STEP) assertEquals(minutes, dialMinutes(dialShare(minutes)))
        for (at in 0..100) assertEquals(0, dialMinutes(at / 100f) % DIAL_STEP)
        assertEquals(1f, dialShare(600), 0f)
    }

    @Test
    fun theLastDaysTellWhetherAGoalFits() {
        val days = listOf(0f, 12f, 31f, 45f, 0f, 60f, 61f)
        fun told(goal: Int) = daysTold(days, goal).let { (large, about) -> plain("$large $about") }
        assertEquals("4 раза вы выполнили бы её за две недели", told(30))
        assertEquals("1 раз вы выполнили бы её за две недели", told(61))
        assertEquals("Ни разу вы не выполнили бы её за две недели", told(90))
        assertEquals("5 дней вы читали за две недели", told(0))
        assertEquals("Сегодня ещё не читали", plain(todayTold(0.4f)))
        assertEquals("Сегодня 1 ч 2 мин", plain(todayTold(62f)))
        assertEquals("Ни разу", plain(daysTold(emptyList(), 30).first))
        // The day under a finger is told in the same form.
        val monday = LocalDate.of(2026, 12, 21)
        assertEquals("2 ч 5 мин" to "понедельник, 21 декабря", dayTold(monday, 125f).let { plain(it.first) to plain(it.second) })
        assertEquals("Не читали" to "воскресенье, 1 марта", dayTold(LocalDate.of(2026, 3, 1), 0.5f).let { plain(it.first) to plain(it.second) })
    }

    @Test
    fun theLampReadsAsFastAsTheReader() {
        assertEquals(3000, lineMillis(10, 200))
        assertEquals(6000, lineMillis(10, 100))
        assertEquals(250, lineMillis(0, 600))
        assertTrue(lineMillis(1, 0) > 0)
    }
}
