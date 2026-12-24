package dev.orbit.reader.stats

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BlocksTest {
    @Test
    fun findsTheStarUnderAFinger() {
        // Names take 30 px on the left, an hour 10 px, a weekday 20 px.
        assertEquals(0, cellAt(30f, 0f, 30f, 10f, 20f))
        assertEquals(24 + 3, cellAt(65f, 25f, 30f, 10f, 20f))
        assertEquals(6 * 24 + 23, cellAt(269f, 139f, 30f, 10f, 20f))
        // Beside the map the nearest one is meant.
        assertEquals(0, cellAt(-5f, -5f, 30f, 10f, 20f))
        assertEquals(6 * 24 + 23, cellAt(900f, 900f, 30f, 10f, 20f))
    }

    @Test
    fun sizesStarsByTheirTime() {
        assertEquals(8f, starRadius(3600.0, 3600.0, 8f, 1f), 0.001f)
        // A quarter of the time is a quarter of the area.
        assertEquals(4f, starRadius(900.0, 3600.0, 8f, 1f), 0.001f)
        assertEquals(1f, starRadius(60.0, 36_000.0, 8f, 1f), 0.001f)
        assertEquals(0f, starRadius(30.0, 3600.0, 8f, 1f), 0f)
        assertEquals(0f, starRadius(0.0, 0.0, 8f, 1f), 0f)
        assertEquals(listOf(1, 2, 3, 4), listOf(0.1, 0.3, 0.5, 1.0).map { starLevel(it, 1.0) })
        assertTrue((1..99).all { starLevel(it / 100.0, 1.0) <= starLevel((it + 1) / 100.0, 1.0) })
    }
}
