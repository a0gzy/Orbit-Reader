package dev.orbit.reader.library

import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.MapChapter
import kotlin.math.abs
import kotlin.math.hypot
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OrbitMathTest {
    private fun map(count: Int, at: Int = 0, within: Float = 0f, first: Int = 1, words: (Int) -> Int = { 1800 + it % 7 * 300 }) =
        BookMap((0 until count).map { MapChapter("Глава ${first + it}. Имя", words(it).toUInt(), 0u) }, at.toUInt(), within, 200)

    private fun path(count: Int, at: Int = 0, within: Float = 0f, percent: Float = 0.3f, way: Way = Way.Reading, first: Int = 1) = OrbitPath(map(count, at, within, first), percent, way)

    private val frames = listOf(
        frameOf(1280f, 752f, Edges(top = 24f)), frameOf(1100f, 720f, Edges(top = 28f, bottom = 20f)), frameOf(800f, 1232f, Edges(top = 24f, bottom = 16f)), frameOf(411f, 905f, Edges(top = 32f, bottom = 20f)),
        frameOf(390f, 844f, Edges(top = 28f, bottom = 20f)), frameOf(360f, 640f, Edges(top = 24f)), frameOf(905f, 411f, Edges(left = 32f, bottom = 16f)), frameOf(411f, 905f, Edges(top = 32f, bottom = 20f), 1.3f),
    )

    @Test
    fun manyChaptersGetFewTicks() {
        for (length in listOf(990f, 860f, 630f)) for (count in listOf(1, 8, 34, 97, 257, 1200, 9000)) {
            val step = tickSteps(count, length)[0]
            assertTrue("$count on $length: $step", length * step / count >= 11f || step >= 500)
        }
        assertArrayEquals(intArrayOf(1, 5, 10), tickSteps(34, 860f))
        assertArrayEquals(intArrayOf(5, 10, 50), tickSteps(257, 990f))
    }

    @Test
    fun chaptersKeepTheirNumbersFromVolumeToVolume() {
        val ticks = orbitTicks(path(257, first = 230), 990f)
        assertEquals(listOf(250, 300, 350, 400, 450), ticks.map { it.number }.filter { it > 0 })
        // The first one always has a long tick, one between two steps none at all.
        assertEquals(9f to 0f, ticks[0].length to ticks[1].length)
        assertEquals(257, ticks.size)
    }

    @Test
    fun aPrologueDoesNotCount() {
        val chapters = listOf("Пролог", "Глава 1. Начало", "Глава 2", "Глава 3. Конец")
        val path = OrbitPath(BookMap(chapters.map { MapChapter(it, 1000u, 0u) }, 0u, 0f, 200), 0f, Way.Unread)
        assertArrayEquals(intArrayOf(0, 1, 2, 3), path.numbers)
        assertEquals(listOf("Пролог", "Глава\u00A01. Начало", "Глава\u00A02", "Глава\u00A03. Конец"), chapters.indices.map(path::title))
        // Number and name are known apart, too.
        assertEquals(listOf("" to "Пролог", "1" to "Начало", "2" to "", "3" to "Конец"), chapters.indices.map { path.name(it) }.map { it.number to it.name })
        assertEquals("Глава\u00A03. Конец", path.title(99))
    }

    @Test
    fun theTopIsNoBorderForTheShortWay() {
        assertEquals(0.03f, apart(0.98f, 0.01f), 1e-5f)
        assertEquals(-0.03f, apart(0.01f, 0.98f), 1e-5f)
        assertEquals(0.25f, apart(0.25f, 0.5f), 1e-5f)
        assertEquals(listOf(0f, 0.25f, 0.5f, 0.75f), listOf(shareUnder(0f, -9f), shareUnder(9f, 0f), shareUnder(0f, 9f), shareUnder(-9f, 0f)).map { Math.round(it * 1000) / 1000f })
    }

    @Test
    fun nobodySlipsOverTheTopFromTheLastPageToTheFirst() {
        assertEquals(1f, ledTo(0.97f, 0.02f, 0f), 0f)
        assertEquals(0f, ledTo(0.02f, 0.97f, 0f), 0f)
        // Taken beside its middle the lamp stays as it was gripped.
        assertEquals(0.52f, ledTo(0.5f, 0.5f, 0.02f), 1e-6f)
        // The lamp of a finished book stands at the top, the finger may lie on either side of it.
        assertEquals(1f, ledTo(1f, 0.01f, apart(0.01f, 1f)), 1e-6f)
        assertEquals(0.98f, ledTo(1f, 0.99f, apart(1f - 0.99f + 0.98f, 0.98f + 0f)), 0.02f)
    }

    @Test
    fun theLampFallsIntoTheNotchOfAChapter() {
        val length = 860f
        val many = path(257, at = 60, within = 0.4f)
        // So many chapters leave no room between two notches: every place is the beginning of the nearest one.
        for (chapter in 0 until 257) {
            val share = many.start(chapter) + 0.6f / length
            if (abs(share - many.home) * length <= 8f) continue
            assertEquals(Spot(chapter), many.rest(share, length))
        }
        val few = path(8, at = 0)
        val free = few.rest(few.start(3) + 0.05f, length)!!
        assertTrue(free.chapter == 3 && free.within > 0.2f)
        assertEquals(few.start(3) + 0.05f, few.share(free), 1e-4f)
        assertEquals(Spot(3), few.rest(few.start(3) - 5f / length, length))
        assertEquals(Spot(3), few.rest(few.start(3) + 5f / length, length))
    }

    @Test
    fun broughtHomeItIsAsIfNobodyHadMovedTheLamp() {
        val path = path(34, at = 10, within = 0.5f)
        assertNull(path.rest(path.home, 860f))
        assertNull(path.rest(path.home + 7f / 860f, 860f))
        assertTrue(path.rest(path.home + 20f / 860f, 860f) != null)
    }

    @Test
    fun onPaperTheLampGoesFromChapterToChapter() {
        val path = path(8, at = 0)
        assertEquals(Spot(3), path.rest(path.start(3) + 0.05f, 860f, whole = true))
        assertEquals(Spot(4), path.rest(path.start(4) - 0.03f, 860f, whole = true))
    }

    @Test
    fun stepsLeadFromChapterToChapter() {
        val path = path(9, at = 3, within = 0.5f)
        // Back it goes to the beginning of the same chapter first.
        assertEquals(listOf(Spot(4), Spot(3)), listOf(path.step(null, 1), path.step(null, -1)))
        assertEquals(listOf(Spot(6), Spot(4), Spot(5)), listOf(path.step(Spot(5), 1), path.step(Spot(5), -1), path.step(Spot(5, 0.2f), -1)))
        assertEquals(Spot(0), path.step(Spot(0, 0.4f), -1))
        // Before the first and behind the last there is nothing; forward never leads back to the beginning of the last one.
        assertEquals(listOf(null, null, null), listOf(path.step(Spot(0), -1), path.step(Spot(8), 1), path.step(Spot(8, 0.5f), 1)))
        val one = path(1, at = 0, within = 0.3f)
        assertEquals(listOf(Spot(0), null), listOf(one.step(null, -1), one.step(null, 1)))
    }

    /** A finger cannot tell the two sides of the long tick at the top apart: laid down there it means the beginning. */
    @Test
    fun theTopIsTheBeginning() {
        for (frame in frames) {
            val length = 2 * Math.PI.toFloat() * frame.r
            fun at(dx: Float) = shareUnder(dx, -frame.r)
            assertEquals(listOf(false, true, true, false), listOf(-16f, -7f, -3f, 3f).map { atTheTop(at(it), length) })
        }
    }

    /** What a finger meets, on every screen. */
    @Test
    fun aFingerMeetsWhatItSees() {
        fun book(id: Int) = Book("b$id", "Книга", "", "", "", null, Way.Reading, 0.3f, 0, false, 10, null, null)
        val sky = Sky(book(1), null, book(0), book(2))
        for (frame in frames) {
            // A name of 90 dp in the middle of its room, or at its left edge.
            val name = frame.words.run { if (frame.centred) Box(this.x - 45f, top + 14f, this.x + 45f, top + 44f) else Box(left, top + 14f, left + 90f, top + 44f) }
            fun under(x: Float, y: Float) = frame.under(x, y, sky, ring = true, words = listOf(name))
            assertEquals(Under.Middle, under(frame.x, frame.y))
            for (share in 0 until 40) for (out in listOf(-14f, 0f, 14f)) frame.onOrbit(share / 40f, out).let { (x, y) ->
                // At the foot the ring of a wide screen comes near the ground.
                if (y < frame.horizon.y(x) - 21f) assertEquals("${frame.scene} $share $out", Under.Ring, under(x, y))
            }
            for (side in frame.planets.indices) frame.planetAt(side).let { (x, y) -> assertEquals(if (side == 0) Under.Before else Under.After, under(x.coerceIn(4f, frame.width - 4f), y)) }
            assertEquals(Under.Ground, under(frame.horizon.left + 40f, frame.horizon.low + 40f))
            assertEquals(listOf(Under.Words, Under.Words), listOf(under(name.x, name.y), under(name.left + 1f, name.bottom + 5f)))
            // The empty air beside a short name leads nowhere.
            assertEquals(Under.Air, under(name.right + 24f, name.bottom - 2f).let { if (it == Under.Ring) Under.Air else it })
            // The percent belongs to the book, too; whoever is nearer to the lamp wants the lamp.
            val (lampX, lampY) = frame.onOrbit(0.2f)
            val percent = Box(lampX + 20f, lampY - 10f, lampX + 60f, lampY + 10f)
            if (lampX + 40f < frame.width) assertEquals(listOf(Under.Words, Under.Ring), listOf(frame.under(lampX + 36f, lampY, sky, ring = true, percent = percent), under(lampX + 4f, lampY)))
            assertEquals(Under.Edge, frame.under(100f, frame.horizon.y(100f), sky, ring = true) { true })
            // At its ends the line lies lower than the box of the shelf begins: there a finger is the shelf's.
            assertEquals(Under.Ground, frame.under(frame.horizon.left + 2f, frame.horizon.top + 3f, sky, ring = true))
            assertEquals(Under.Air, frame.under(frame.horizon.left + 2f, frame.horizon.top - 3f, sky, ring = true))
            // The words about today stand close over the line: on it a piece is meant, over it the words.
            val today = Box(frame.x - 60f, frame.horizon.top - 40f, frame.x + 60f, frame.horizon.top + 8f)
            fun asked(y: Float, piece: Boolean) = frame.under(frame.x + 10f, y, null, ring = false, today = today) { piece }
            assertEquals(listOf(Under.Edge, Under.Today, Under.Today), listOf(asked(frame.horizon.top + 2f, true), asked(frame.horizon.top - 18f, true), asked(frame.horizon.top + 2f, false)))
        }
        // Along the ring it takes the lamp, across it wants the next book.
        assertTrue(along(0.25f, 1f, 9f, 0.5f) && !along(0.25f, 9f, 1f, 0.5f) && along(0f, -9f, 2f, 0.5f) && !along(0.5f, 1f, -9f, 0.5f))
    }

    @Test
    fun atTheEndOfTheBookThereIsStillSomethingToRead() {
        val path = path(8)
        assertTrue(path.rest(1f, 860f)!!.let { it.chapter == 7 && it.within < 0.98f })
        assertTrue(path.left(path.rest(1f, 860f)).second >= 0)
    }

    @Test
    fun percentAreThoseOfTheShelfAtThePlaceOfTheReader() {
        val path = path(34, at = 11, within = 0.2f, percent = 0.347f)
        assertEquals(34, path.percent(path.home))
        assertEquals(0 to 100, path.percent(0f) to path.percent(1f))
        val all = (0..100).map { path.percent(it / 100f) }
        assertEquals(all, all.sorted())
        assertEquals(100, path(9, percent = 1f, way = Way.Finished).let { it.percent(it.home) })
        assertEquals(0f to 1f, path(9, at = 4, way = Way.Unread).home to path(9, at = 4, way = Way.Finished).home)
    }

    @Test
    fun minutesAreCountedFromTheLamp() {
        val path = OrbitPath(map(4, at = 1, within = 0.5f, words = { 1000 }), 0.375f, Way.Reading)
        assertEquals(3 to 13, path.left(null))
        assertEquals(5 to 10, path.left(Spot(2)))
        assertEquals(20 to 5, path.minutes to path.minutes(0))
        // News may have made the book shorter.
        assertEquals(5, path.left(Spot(99)).second)
        assertTrue(path.share(Spot(99, 2f)) <= 1f)
    }

    /** All the way round, on every screen: the percent touches neither cover nor orbit nor neighbours, and there is a place for it nearly everywhere. */
    @Test
    fun thePercentHasItsPlace() {
        for (frame in frames) {
            val (w, h) = frame.percentSize * 0.86f to frame.percentSize * 0.4f
            val cover = frame.cover.let { Box(it.left - 6f, it.top - 4f, it.right + 6f, it.bottom + 4f) }
            val sides = frame.planets.indices.map { side -> frame.planetAt(side).let { (x, y) -> Box(x - frame.planet.first / 2, y - frame.planet.second / 2, x + frame.planet.first / 2, y + frame.planet.second / 2) } }
            val bounds = Box(frame.x - frame.width, frame.bar.bottom + 4f, frame.x + frame.width, frame.horizon.top)
            var none = 0
            for (step in 0..200) {
                val (x, y) = frame.onOrbit(step / 200f)
                val place = labelPlace(frame, listOf(cover) + sides, bounds, x, y, w, h, listOf(19f, 15f, 11f))
                if (place == null) { none++; continue }
                val (u, v) = place
                val label = Box(u - w, v - h, u + w, v + h)
                assertTrue("$step ${frame.scene}: over the search field", label.top >= frame.bar.bottom + 3.99f)
                assertTrue("$step ${frame.scene}: over a cover", (sides + cover).none(label::touches))
                val corners = listOf(label.left to label.top, label.right to label.top, label.left to label.bottom, label.right to label.bottom).map { (a, b) -> hypot(a - frame.x, b - frame.y) }
                assertTrue("$step ${frame.scene}: over the orbit", corners.all { it < frame.r - 5f } || corners.all { it > frame.r + 5f })
                assertTrue("$step ${frame.scene}: far away", hypot((abs(u - x) - w).coerceAtLeast(0f), (abs(v - y) - h).coerceAtLeast(0f)) < 40f)
            }
            assertTrue("${frame.scene}: $none without a place", none < 6)
        }
    }

    @Test
    fun withRoomOnBothSidesThePercentHangsBesideTheDisc() {
        for (frame in frames) for (share in listOf(0.2f, 0.25f, 0.3f, 0.7f, 0.75f, 0.8f)) {
            val (x, y) = frame.onOrbit(share)
            val anywhere = Box(-frame.width, 0f, frame.width * 2, frame.height)
            val (u, v) = labelPlace(frame, emptyList(), anywhere, x, y, 25f, 11f, listOf(19f))!!
            assertTrue("$share ${frame.scene}", hypot(u - frame.x, v - frame.y) > frame.r)
        }
    }
}
