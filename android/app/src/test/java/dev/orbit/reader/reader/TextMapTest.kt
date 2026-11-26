package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TextMapTest {
    private fun hyphenated(word: String): String {
        val breaks = russianBreaks(word).toSet()
        return buildString {
            word.forEachIndexed { index, char ->
                if (index in breaks) append('-')
                append(char)
            }
        }
    }

    @Test
    fun russianWordsBreakBetweenSyllables() {
        assertEquals("про-хо-ди-ли", hyphenated("проходили"))
        assertEquals("ма-лень-ко-го", hyphenated("маленького"))
        assertEquals("дей-стви-тель-но", hyphenated("действительно"))
        assertEquals("Сан-ни", hyphenated("Санни"))
        assertEquals("кас-са", hyphenated("касса"))
        // Short words and single letters at an edge stay whole.
        assertEquals("окно", hyphenated("окно"))
        assertEquals("идея", hyphenated("идея"))
        assertEquals("ар-мия", hyphenated("армия"))
        assertEquals("hello world", hyphenated("hello world"))
    }

    @Test
    fun positionsSurviveHyphensAndCharactersOutsideTheBasicPlane() {
        val original = "Он 😀 проходили мимо"
        val map = TextMap(original, hyphenate = true)
        assertEquals("Он 😀 про­хо­ди­ли мимо", map.display)
        // The emoji is one character for the core and two units for Android.
        assertEquals(original.codePointCount(0, original.length), map.chars)
        for (chars in 0..map.chars) {
            val shown = map.toDisplay(chars)
            assertEquals("offset $chars", chars, map.toChars(shown))
            val unit = original.offsetByCodePoints(0, chars)
            if (unit < original.length) {
                assertEquals(original[unit], map.display[shown])
            }
        }
        // "хо" continues a word after a soft hyphen; "мимо" starts one.
        assertTrue(map.insideWord(map.display.indexOf("хо")))
        assertFalse(map.insideWord(map.display.indexOf("мимо")))
        assertFalse(map.insideWord(0))
    }

    @Test
    fun textWithoutHyphenationIsUnchanged() {
        val map = TextMap("проходили мимо", hyphenate = false)
        assertEquals(map.original, map.display)
        assertEquals(9, map.toDisplay(9))
        assertEquals(9, map.toChars(9))
    }
}
