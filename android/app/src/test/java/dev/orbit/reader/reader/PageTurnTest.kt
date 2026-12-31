package dev.orbit.reader.reader

import dev.orbit.reader.data.TurnStyle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PageTurnTest {
    @Test fun forwardAndBackwardTurnsRetraceEachOther() {
        for (extent in listOf(360f, 780f, 1200f)) {
            for (step in 1..99) {
                val forward = sheetOffset(-step * 4f, 400f, extent)
                val backward = sheetOffset((100 - step) * 4f, 400f, extent)
                assertEquals(forward, backward, 0.001f)
                assertTrue(forward in -extent..0f)
            }
            assertEquals(-extent, sheetOffset(-500f, 400f, extent), 0f)
            assertEquals(0f, sheetOffset(500f, 400f, extent), 0f)
        }
    }

    @Test fun motionCanBeDisabledAndSpeedAppliesToEveryEffect() {
        assertEquals(0, TurnStyle.None.millis(220, 0.4f))
        for (style in TurnStyle.entries - TurnStyle.None) {
            assertTrue(style.millis(220, 2.5f) in 1 until style.millis(220, 0.4f))
        }
    }
}
