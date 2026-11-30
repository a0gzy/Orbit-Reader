package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Test

class WordsTest {
    @Test
    fun countsLikeTheCore() {
        assertEquals(0, countWords(""))
        // A dash between spaces is a word for the core too (split_whitespace).
        assertEquals(4, countWords("  Раз, два —\nтри "))
        assertEquals(2, countWords("до \uFFFC после"))
        assertEquals(1, countWords("слово\uFFFC"))
        assertEquals(2, countWords("abc def ghi", 2, 7))
    }
}
