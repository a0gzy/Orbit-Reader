package dev.orbit.reader.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RenewalTest {
    @Test
    fun aBookThatEndsTheAppIsLeftAlone() {
        var kept: String? = null
        // The app begins with it three times and never comes to an end.
        repeat(3) {
            val tries = Tries("0.7.0", kept)
            assertTrue(tries.may("a") && tries.may("b"))
            kept = tries.begins("a")
        }
        val tries = Tries("0.7.0", kept)
        assertFalse(tries.may("a"))
        assertTrue(tries.may("b"))
        // The next version may be able to do it.
        assertTrue(Tries("0.7.1", kept).may("a"))
    }

    @Test
    fun whatIsDoneNeedsNoLine() {
        val tries = Tries("0.7.0", null)
        assertEquals("0.7.0;a=1", tries.begins("a"))
        assertEquals("0.7.0;a=1;b=1", tries.begins("b"))
        assertEquals("0.7.0;b=1", tries.done("a"))
        // The disk was full, or the system has closed the app: another time it may do.
        assertEquals("0.7.0;b=2", Tries("0.7.0", "0.7.0;b=1").begins("b"))
        assertFalse(Tries("0.7.0", "0.7.0;b=3").may("b"))
    }

    @Test
    fun aDamagedLineIsNoTrouble() {
        for (kept in listOf("", ";", "0.7.0", "0.7.0;", "0.7.0;a", "0.7.0;=;b=x=1")) assertTrue(kept, Tries("0.7.0", kept).may("a"))
        assertFalse(Tries("0.7.0", "0.7.0;a=x").may("a"))
    }
}
