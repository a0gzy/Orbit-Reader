package dev.orbit.reader.library

import kotlin.math.abs
import kotlin.math.hypot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SkyWaysTest {
    private val tablet = frameOf(1280f, 752f, Edges(top = 24f))
    private val phone = frameOf(411f, 905f, Edges(top = 32f, bottom = 20f))
    private val frames = listOf(tablet, frameOf(1100f, 720f, Edges(top = 28f, bottom = 20f)), frameOf(800f, 1232f), phone, frameOf(360f, 640f), frameOf(905f, 411f))

    private fun book(id: Int) = Book("b$id", "Книга $id", "", "Серия", "$id", null, Way.Unread, 0f, 0, false, 10, null, null)
    private fun sky(at: Int, last: Int = 9) = Sky(book(at), null, if (at > 0) book(at - 1) else null, if (at < last) book(at + 1) else null)
    private fun seats(riders: List<Rider>) = riders.map { it.book.id.drop(1).toInt() to it.seat }.sortedBy { it.first }

    @Test
    fun theOpenBookIsInTheMiddleAndItsNeighboursAtTheirSeats() {
        for (frame in frames) {
            val middle = frame.aloft(0f)
            assertEquals(frame.x to frame.y, middle.x to middle.y)
            assertEquals(1f to 1f, middle.near to middle.light)
            for (side in frame.planets.indices) {
                val seat = frame.aloft(if (side == 0) -1f else 1f)
                val (x, y) = frame.planetAt(side)
                assertTrue(hypot(seat.x - x, seat.y - y) < 0.01f && seat.near == 0f && seat.light == 1f)
            }
            // Out of sight nothing is seen.
            for (place in listOf(-2f, 2f)) frame.aloft(place).let { assertTrue("${frame.scene} $place $it", it.light == 0f || it.y - frame.planet.second / 2 > frame.horizon.y(it.x)) }
        }
    }

    @Test
    fun noCoverJumpsOnItsWay() {
        for (frame in frames) for (hand in -1..1) {
            var last = frame.aloft(-2f, hand)
            for (step in -199..200) {
                val now = frame.aloft(step / 100f, hand)
                assertTrue("${frame.scene} at $step: $last $now", hypot(now.x - last.x, now.y - last.y) < frame.outer * 0.04f)
                last = now
            }
        }
    }

    /** Two covers that change places go around each other, whichever way they go. */
    @Test
    fun coversNeverLieOnEachOther() {
        for (frame in frames) if (frame.planets.isNotEmpty()) for (step in 0..100) {
            val (a, b) = frame.aloft(-step / 100f) to frame.aloft(1f - step / 100f)
            val (aw, ah) = frame.sizeOf(a.near)
            val (bw, bh) = frame.sizeOf(b.near)
            val gap = maxOf(abs(a.x - b.x) - (aw + bw) / 2, abs(a.y - b.y) - (ah + bh) / 2)
            assertTrue("${frame.scene} at $step: $gap", gap > -6f)
        }
    }

    @Test
    fun aPulledCoverStaysUnderTheHand() {
        for (frame in frames.filter { it.planets.isNotEmpty() }) for (side in listOf(-1, 1)) {
            val (x, y) = frame.planetAt(if (side < 0) 0 else 1)
            for (step in 0..20) {
                val (dx, dy) = (frame.x - x) * step / 20 to (frame.y - y) * step / 20
                val pull = frame.pulledIn(side, dx, dy)
                assertEquals(step / 20f, pull, 0.001f)
                val cover = frame.aloft(side - side * pull, side)
                assertTrue(hypot(cover.x - x - dx, cover.y - y - dy) < 0.5f)
            }
        }
    }

    @Test
    fun onAPhoneTheCoversGoWithTheFinger() {
        assertEquals(1f, phone.swiped(-phone.outer, 0f, false), 1e-5f)
        assertEquals(-0.5f, phone.swiped(phone.outer / 2, 3f, false), 1e-5f)
        assertTrue(tablet.swiped(0f, -60f, true) > 0f && tablet.swiped(60f, 0f, false) < 0f)
    }

    @Test
    fun everythingMovesOnByOneSeat() {
        val now = ridersOf(sky(4))
        val on = reseated(now, sky(5), brought = true)
        assertEquals(1, on.moved)
        assertEquals(listOf(3 to -2, 4 to -1, 5 to 0, 6 to 1), seats(on.riders))
        // The last ones are on their way out of sight, the next one comes along the same way.
        assertTrue(on.riders.all { it.part == Part.Rides })
        assertEquals(listOf(4 to -1, 5 to 0, 6 to 1), seats(settled(on.riders)))
        val back = reseated(on.riders, sky(4), brought = true)
        assertEquals(-1 to listOf(3 to -1, 4 to 0, 5 to 1, 6 to 2), back.moved to seats(back.riders))
    }

    @Test
    fun aBookFromTheShelfDoesNotTravelHere() {
        val other = reseated(ridersOf(sky(4)), sky(8), brought = false)
        assertEquals(0, other.moved)
        assertEquals(setOf(3, 4, 5), other.riders.filter { it.part == Part.Leaves }.map { it.book.id.drop(1).toInt() }.toSet())
        assertEquals(listOf(7 to -1, 8 to 0, 9 to 1), seats(other.riders.filter { it.part == Part.Comes }))
        assertEquals(listOf(7 to -1, 8 to 0, 9 to 1), seats(settled(other.riders)))
        // Who stays at its seat keeps it.
        val near = reseated(ridersOf(sky(4)), Sky(book(4), null, book(3), book(7)), brought = false)
        assertEquals(listOf(3 to Part.Rides, 4 to Part.Rides), near.riders.filter { it.part == Part.Rides }.map { it.book.id.drop(1).toInt() to it.part }.sortedBy { it.first })
    }

    @Test
    fun atTheEndsOfTheShelfNobodyIsMissed() {
        assertEquals(listOf(8 to -1, 9 to 0), seats(settled(reseated(ridersOf(sky(8)), sky(9), brought = true).riders)))
        assertEquals(listOf(0 to 0), seats(ridersOf(Sky(book(0), null, null, null))))
    }

    @Test
    fun aFlickOrEnoughOfTheWayDecides() {
        fun sent(pull: Float, speed: Float, by: Float = pull, before: Boolean = true, after: Boolean = true, arriving: Boolean = false) = sentTo(pull, by, speed, before, after, arriving)
        assertEquals(1, sent(0.35f, 0f))
        assertEquals(0, sent(0.2f, 0f))
        assertEquals(1, sent(0.1f, 2f))
        assertEquals(-1, sent(-0.1f, -2f))
        // Thrown back it goes back, and to nobody it does not go at all.
        assertEquals(0, sent(0.6f, -2f))
        assertEquals(0, sent(0.5f, 3f, after = false))
        // The covers of the last throw are still on their way when the next one comes.
        assertEquals(1, sent(-0.35f, 2.5f, by = 0.45f, arriving = true))
        // Only caught and let go they arrive where they were going.
        assertEquals(0, sent(-0.6f, 0f, by = 0f, arriving = true))
        assertEquals(-1, sent(-0.7f, 0f, by = -0.2f, arriving = true))
    }

    @Test
    fun whereNobodyIsAPullEndsSoon() {
        assertEquals(0.7f, held(0.7f, before = false, after = true), 0f)
        assertTrue(held(-1f, before = false, after = true) in -0.16f..-0.05f)
        assertEquals(1f, held(1.4f, before = true, after = true), 0f)
        assertTrue(abs(held(-0.01f, false, true)) < 0.01f)
    }
}
