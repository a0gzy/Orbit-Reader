package dev.orbit.reader.stats

import java.util.Random
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DayShapesTest {
    private val near = 0.01f

    @Test
    fun dialHasMidnightAtTheTop() {
        assertEquals(0f, dialAngle(0f), near)
        assertEquals(90f, dialAngle(6f), near)
        assertEquals(337.5f, dialAngle(22.5f), near)
        assertEquals(0f, dialTime(0f, -10f), near)
        assertEquals(6f, dialTime(10f, 0f), near)
        assertEquals(12f, dialTime(0f, 10f), near)
        assertEquals(18f, dialTime(-10f, 0f), near)
        assertEquals(21f, dialTime(-10f, -10f), near)
        // Just before midnight it is still the last hour, never a 25th.
        assertEquals(23, dialTime(-0.001f, -10f).toInt())
        for (hour in 0 until HOURS) {
            val turn = Math.toRadians(dialAngle(hour + 0.5f).toDouble())
            assertEquals(hour, dialTime(Math.sin(turn).toFloat(), -Math.cos(turn).toFloat()).toInt())
        }
    }

    @Test
    fun handTakesTheShorterWay() {
        assertEquals(20f, shorterWay(22f, 20f), near)
        assertEquals(25f, shorterWay(23f, 1f), near)
        assertEquals(-1f, shorterWay(1f, 23f), near)
        // After several turns past midnight it still goes to the nearest one.
        assertEquals(48.5f, shorterWay(47f, 0.5f), near)
        assertEquals(24f, shorterWay(22.6f, 24f), near)
        assertEquals(7f, shorterWay(7f, 7f), near)
    }

    @Test
    fun itIsDarkAtNightAndLightAtNoon() {
        for (night in listOf(0f, 3f, 5.5f, 21f, 23.9f)) assertEquals(0f, daylight(night), near)
        assertEquals(1f, daylight(13f), near)
        assertTrue(daylight(8f) in 0.1f..0.9f)
        // Nothing jumps: neither at sunrise nor at midnight.
        for (step in 0 until 240) {
            assertTrue(abs(daylight(step / 10f) - daylight((step + 1) / 10f % 24f)) < 0.1f)
            assertTrue(abs(twilight(step / 10f) - twilight((step + 1) / 10f % 24f)) < 0.1f)
        }
        assertEquals(1f, twilight(7f), near)
        assertEquals(1f, twilight(19.5f), near)
        assertEquals(0f, twilight(0f), near)
        assertEquals(0f, twilight(13f), near)
    }

    @Test
    fun gapsStayEquallyWide() {
        for (radius in listOf(80f, 110f, 145f)) {
            val half = radius * Math.sin(Math.toRadians(edgeTurn(3f, radius).toDouble()))
            assertEquals(1.5, half, 0.001)
        }
        assertEquals(90f, edgeTurn(3f, 1f), near)
    }

    @Test
    fun fingerTurnsTheDialOrScrollsThePage() {
        // Sideways, wherever it starts.
        assertTrue(turnsDial(0f, 100f, 20f, 3f))
        assertTrue(turnsDial(100f, 0f, -20f, 5f))
        // Straight up and down belongs to the page, also on the sides, where the ring runs that way.
        assertFalse(turnsDial(100f, 0f, 0f, -20f))
        assertFalse(turnsDial(-100f, 0f, 2f, -20f))
        assertFalse(turnsDial(0f, 100f, 3f, 20f))
        // Along the ring in the evening quarter: up and to the right from nine o'clock at night.
        assertTrue(turnsDial(-70f, -70f, 12f, -16f))
        // The same movement across the ring is a scroll.
        assertFalse(turnsDial(70f, -70f, 12f, -16f))
        assertFalse(turnsDial(0f, 0f, 0f, 0f))
    }

    private fun hours(vararg reads: Triple<Int, Int, Double>, books: Int = 3): List<List<Double>> =
        List(HOURS) { hour -> List(books) { book -> reads.filter { it.first == hour && it.second == book }.sumOf { it.third } } }

    private fun words(seconds: List<List<Double>>) = seconds.map { hour -> hour.map { (it * 4).toLong() } }

    @Test
    fun hoursInARowAreOneSitting() {
        val day = hours(Triple(8, 0, 240.0), Triple(20, 0, 1200.0), Triple(21, 0, 3000.0), Triple(21, 1, 300.0), Triple(23, 0, 600.0))
        val all = sittings(day, words(day))
        assertEquals(
            listOf(Sitting(0, 8, 9, 240.0, 960), Sitting(0, 20, 22, 4200.0, 16_800), Sitting(1, 21, 22, 300.0, 1200), Sitting(0, 23, 24, 600.0, 2400)), all
        )
        // Together they are the whole day.
        assertEquals(day.sumOf { it.sum() }, all.sumOf { it.seconds }, 0.001)
    }

    @Test
    fun aGlanceIntoABookIsNoSittingUnlessItWasAll() {
        val glance = hours(Triple(9, 1, 20.0), Triple(10, 0, 600.0))
        assertEquals(listOf(0), sittings(glance, words(glance)).map { it.book })
        val only = hours(Triple(9, 1, 20.0))
        assertEquals(listOf(1), sittings(only, words(only)).map { it.book })
        assertEquals(emptyList<Sitting>(), sittings(hours(), words(hours())))
        assertEquals(emptyList<Sitting>(), sittings(emptyList(), emptyList()))
    }

    @Test
    fun namesPartsOfTheDay() {
        assertEquals(listOf("ночью", "ночью", "утром", "утром", "днём", "днём", "вечером", "вечером"), listOf(0, 4, 5, 11, 12, 16, 17, 23).map(::partOfDay))
        // From four in the afternoon until ten: that was an evening.
        assertEquals("вечером", Sitting(0, 16, 22, 1.0, 1).partOfDay())
        assertEquals("утром", Sitting(0, 8, 9, 1.0, 1).partOfDay())
    }

    /** Days of a month by book; `on` lists for every book the days with reading. */
    private fun month(vararg on: List<Int>): List<List<Double>> = List(30) { day -> on.map { if (day in it) 1800.0 else 0.0 } }

    @Test
    fun booksInTurnShareALane() {
        val all = stretches(month((0..9).toList(), (9..20).toList(), (5..12).toList()))
        assertEquals(listOf(0, 2, 1), all.map { it.book })
        // The second book begins on the day the first ended and goes on in its lane; the third overlaps.
        assertEquals(listOf(0, 1, 0), all.map { it.lane })
    }

    @Test
    fun noTwoStretchesLieOnEachOther() {
        val random = Random(4)
        repeat(50) {
            val all = stretches(month(*Array(6) { (0 until 30).filter { random.nextInt(4) == 0 } }))
            for (a in all) for (b in all) if (a !== b && a.lane == b.lane) {
                assertTrue(a.to <= b.from || b.to <= a.from)
                // Only one edge can be shared, or a book of one day would have no place.
                if (a.to == b.from) assertTrue(a.from < a.to || b.from < b.to)
            }
            assertTrue(all.all { stretch -> stretch.days.first() == stretch.from && stretch.days.last() == stretch.to })
        }
    }

    @Test
    fun aLongPauseEndsAStretch() {
        assertEquals(listOf(0..3, 15..16), stretches(month(listOf(0, 1, 3, 15, 16))).map { it.from..it.to })
        assertEquals(listOf(0..9), stretches(month(listOf(0, 2, 9))).map { it.from..it.to })
        assertEquals(emptyList<Stretch>(), stretches(month()))
    }

    @Test
    fun slotsFillTheWidth() {
        val week = Slots(7, 0, 350f, 0f)
        assertEquals(50f, week.width, near)
        assertEquals(listOf(0, 0, 1, 6, 6), listOf(-20f, 24f, 51f, 349f, 900f).map(week::at))
        // December 2026 begins on a Tuesday: four Mondays, four gaps.
        val month = Slots(31, 1, 358f, 5f)
        assertEquals((358f - 4 * 5f) / 31, month.width, near)
        assertEquals(358f, month.right(30), near)
        assertEquals(month.right(5) + 5f, month.left(6), near)
        assertEquals(month.right(6), month.left(7), near)
        for (day in 0 until 31) assertEquals(day, month.at(month.center(day)))
    }

    @Test
    fun columnsKeepTheirMeasure() {
        // Four minutes do not fill the chart, with a goal and without one.
        assertEquals(4500.0, columnsTop(240.0, 3600.0, 1800.0), 0.0)
        assertEquals(1800.0, columnsTop(240.0, 0.0, 1800.0), 0.0)
        assertEquals(9000.0, columnsTop(9000.0, 3600.0, 1800.0), 0.0)
    }

    @Test
    fun wordsOfTheGoalFindAPlace() {
        val week = listOf(90f, 10f, 0f, 70f, 20f, 0f, 0f)
        assertEquals(5, quietDays(week, 30f, 2))
        assertEquals(4, quietDays(week, 30f, 3))
        assertNull(quietDays(week, 30f, 4))
        assertNull(quietDays(List(7) { 50f }, 30f, 1))
        assertNull(quietDays(week, 30f, 8))
    }

    @Test
    fun booksMakeAColumn() {
        val plain = stacked(listOf(6.0, 3.0, 1.0), 100f, 4f)
        assertEquals(listOf(0, 1, 2), plain.map { it.book })
        for ((layer, high) in plain zip listOf(60f, 30f, 10f)) assertEquals(high, layer.high, near)
        // The lit book lies at the foot, however little it is.
        assertEquals(listOf(2, 0, 1), stacked(listOf(6.0, 3.0, 1.0), 100f, 4f, first = 2).map { it.book })
        assertEquals(listOf(2, 0, 1), stacked(listOf(600.0, 300.0, 1.0), 100f, 4f, first = 2).map { it.book })
        // Stripes lie on top together, and when they are only a stripe, they are left out.
        assertEquals(listOf(0, -1), stacked(listOf(90.0, 2.0, 2.0, 2.0), 100f, 4f).map { it.book })
        assertEquals(listOf(Layer(0, 100f)), stacked(listOf(99.0, 1.0), 100f, 4f))
        assertEquals(listOf(-1), stacked(listOf(0.0, 0.0), 100f, 4f).map { it.book })
        // However it is divided, the column stays as high as it is.
        for (first in -1..3) assertEquals(50f, stacked(listOf(5.0, 0.1, 0.0, 2.0), 50f, 3f, first).map { it.high }.sum(), near)
    }

    @Test
    fun noEdgeRunsThroughANumber() {
        // On its own column, which is lower or much higher than the pale one behind it.
        assertEquals(103f, clearOf(103f, 14f, 3f, listOf(100f, 60f)), near)
        assertEquals(103f, clearOf(103f, 14f, 3f, listOf(100f, 160f)), near)
        // The pale one ends just where the number would stand.
        assertEquals(113f, clearOf(103f, 14f, 3f, listOf(100f, 110f)), near)
        // A lit piece with a thin one and then the pale edge above it.
        assertEquals(122f, clearOf(103f, 14f, 3f, listOf(119f, 108f)), near)
    }
}
