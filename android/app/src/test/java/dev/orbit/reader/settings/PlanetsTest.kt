package dev.orbit.reader.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PlanetsTest {
    private val count = SettingsPart.entries.size

    @Test
    fun theBowIsFurthestRightInItsMiddle() {
        val bow = SideBow(100f, 700f, 40f, 24f)
        assertEquals(64f, bow.x(400f), 0.001f)
        assertEquals(40f, bow.x(100f), 0.01f)
        assertEquals(40f, bow.x(700f), 0.01f)
        assertTrue(bow.x(250f) in 40f..64f && bow.x(0f) < 40f)
        // Far beyond its ends it still is a number.
        assertTrue(!bow.x(-1e6f).isNaN() && !bow.x(1e6f).isNaN())
    }

    @Test
    fun theGroundIsHighestInTheMiddleAndLeavesRoomForItsWords() {
        for ((w, h) in listOf(1280f to 752f, 1100f to 720f, 800f to 1232f)) for (foot in listOf(0f, 24f, 48f)) {
            val land = landOf(w, h - foot, landHigh(Room.Wide, h))
            assertTrue(land.rise in 13f..36f && land.top > h * 0.75f)
            assertTrue(land.y(w / 2) < land.y(80f) && land.y(80f) < land.y(0f))
            // A line of words between its edge and what the system covers.
            assertTrue(h - foot - land.y(0f) >= 60f)
        }
    }

    @Test
    fun moreSettingsKeepTheirSpacingAndScrollClearOfTheGround() {
        for ((w, h) in listOf(1280f to 752f, 1280f to 800f, 1100f to 720f, 800f to 1232f)) for ((top, foot) in listOf(0f to 0f, 30f to 24f)) {
            val land = landOf(w, h - foot, landHigh(Room.Wide, h))
            val from = top + airOf(h - top - foot) + 78f
            val end = land.y(330f)
            fun menu(n: Int) = orbitOf(Room.Wide, n, 0f, 330f, from, land.y(80f) - 6f)
            val original = menu(8)
            for (n in listOf(count, count + 12)) {
                val orbit = menu(n)
                assertEquals(original.high, orbit.high, 0f)
                assertTrue(orbit.high >= 58f)
                val limit = (orbit.foot + 20f - end).coerceAtLeast(0f)
                val offset = orbit.reveal(n - 1, 0f, end - from, limit)
                assertTrue("$w x $h", orbit.middle(n - 1) + PLANET - offset <= end)
                if (orbit.foot > end) assertTrue(offset > 0f)
                assertEquals(0f, orbit.reveal(0, offset, end - from, limit), 0.01f)
            }
        }
    }

    @Test
    fun scrollingFollowsTheChosenRowOnlyNearTheEdges() {
        for (room in Room.entries) for (scale in listOf(1f, 1.3f)) {
            val list = orbitOf(room, 20, 0f, 740f, 60f, 340f, scale)
            assertEquals(orbitOf(room, 8, 0f, 740f, 60f, 340f, scale).high, list.high, 0f)
            val limit = list.foot + 20f - 340f
            var offset = 0f
            for (i in 0 until 20) {
                offset = list.reveal(i, offset, 280f, limit)
                assertTrue(list.middle(i) - offset in (60f + PLANET)..(340f - PLANET))
                assertEquals(offset, list.reveal(i, offset, 280f, limit), 0.01f)
            }
            assertEquals(40f, list.reveal(2, 40f, 280f, limit), 0.01f)
            assertEquals(0f, list.reveal(0, offset, 280f, limit), 0.01f)
        }
    }

    @Test
    fun theBookThatShinesIsAlwaysAmongThoseThatWait() {
        val all = (1..11).map { "b$it" }
        assertEquals(all.take(6), waiting(all, "b3", 6))
        assertEquals(all.take(5) + "b9", waiting(all, "b9", 6))
        assertEquals(all, waiting(all, "b9", 20))
        assertEquals(all.take(6), waiting(all, null, 6))
        // It keeps its place when another one is pressed.
        assertEquals(waiting(all, "b1", 6), waiting(all, "b4", 6))
    }

    @Test
    fun devicesHangRoundTheCloudAndThisOneIsTheFirst() {
        val ids = listOf("desktop-1" to false, "android-b" to false, "android-a" to true, "x4" to false)
        val devices = devicesOf(ids, tablet = true)
        assertEquals(listOf("этот планшет", "компьютер", "другой\u00A0Android", "другое\u00A0устройство"), devices.map { it.name.replace(' ', '\u00A0').replace("этот\u00A0", "этот ") })
        assertEquals(1, devices.count { it.own })
        assertEquals("этот телефон", devicesOf(emptyList(), tablet = false).single().name)
        for (n in 1..5) {
            val places = (0 until n).map { devicePlace(it, n) }
            assertTrue(places.all { it in 0f..1f } && places.distinct().size == n)
        }
    }

    @Test
    fun everyScreenIsComposedOnItsOwn() {
        assertEquals(Room.Wide, roomOf(1280f, 752f))
        assertEquals(Room.Wide, roomOf(1100f, 720f))
        assertEquals(Room.Wide, roomOf(800f, 1232f))
        assertEquals(Room.Phone, roomOf(411f, 905f))
        assertEquals(Room.Phone, roomOf(360f, 640f))
        assertEquals(Room.Low, roomOf(905f, 411f))
        assertEquals(Room.Low, roomOf(640f, 360f))
        // Two apps side by side leave a narrow window: a phone again.
        assertEquals(Room.Phone, roomOf(420f, 400f))
    }

    @Test
    fun allPlanetsStandInTheWindow() {
        for ((w, h) in listOf(1280f to 752f, 1100f to 720f, 800f to 1232f, 411f to 905f, 390f to 844f, 360f to 640f, 905f to 411f, 740f to 360f)) for (letters in listOf(1f, 1.3f)) {
            val room = roomOf(w, h)
            val list = if (room == Room.Wide) 340f else w
            val orbit = orbitOf(room, count, 0f, list, 84f, h - 20f, letters)
            assertEquals("$w x $h", if (room == Room.Low) 2 else 1, orbit.bows.size)
            assertTrue(orbit.top >= 84f)
            for (at in 0 until count) {
                assertTrue("$w x $h: $at", orbit.x(at) >= PLANET + 4f && orbit.x(at) < list - 160f)
                if (at % orbit.rows > 0) assertEquals(orbit.high, orbit.middle(at) - orbit.middle(at - 1), 0.01f)
            }
            if (h - 104f >= orbit.high * orbit.rows) assertTrue("$w x $h", orbit.foot <= h - 20f)
        }
    }

    @Test
    fun theLampStaysOnItsOrbit() {
        val orbit = orbitOf(Room.Wide, count, 0f, 340f, 80f, 740f)
        for (step in 0..(count - 1) * 10) {
            val (x, y) = orbit.spot(step / 10f)
            assertEquals(orbit.bows[0].x(y), x, 0.01f)
        }
        assertEquals(orbit.x(3) to orbit.middle(3), orbit.spot(3f))
        // On a phone that lies it goes from the foot of one column to the top of the other.
        val low = orbitOf(Room.Low, count, 0f, 905f, 50f, 400f)
        val (x, y) = low.spot(low.rows - 0.5f)
        assertTrue(x > low.x(0) && x < low.x(count - 1) && y < low.middle(low.rows - 1))
    }
}
