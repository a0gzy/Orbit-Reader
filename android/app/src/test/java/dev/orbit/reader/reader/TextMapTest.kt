package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TextMapTest {
    @Test
    fun onlyBlankRowsBecomeParagraphSpacing() {
        val source = "First\nsecond\n\n\nThird\n \t\nFourth"
        val map = TextMap(source, hyphenate = false)
        assertEquals("First\nsecond\nThird\nFourth", map.display)
        val third = map.display.indexOf("Third")
        val fourth = map.display.indexOf("Fourth")
        assertEquals(listOf(third, fourth), (0..map.display.length).filter(map::paragraphEndsAt))
        assertEquals(source.indexOf("Third"), map.toChars(third))
        assertEquals(third, map.toDisplay(source.indexOf("Third") - 1))
        assertEquals(source.indexOf("Fourth"), map.toChars(fourth))
        assertEquals(map.display, map.selectedText(map.display.length, 0))
    }

    @Test
    fun picturesAndWordsKeepTheirBookOffsetsAcrossParagraphs() {
        val word = "\u043F\u0440\u043E\u0445\u043E\u0434\u0438\u043B\u0438"
        val source = "\uD83C\uDF19 Ada $word\n\n\uFFFC\n\nAda"
        val map = TextMap(source, hyphenate = true, rules = listOf("Ada" to "Adriana"))
        val picture = map.display.indexOf('\uFFFC')
        val name = map.display.lastIndexOf("Adriana")
        assertTrue(map.display.contains('\u00AD'))
        assertTrue(map.paragraphEndsAt(picture))
        assertTrue(map.paragraphEndsAt(name))
        for (index in listOf(picture, name, map.display.length)) {
            assertEquals(index, map.toDisplay(map.toChars(index)))
        }
        assertEquals(source.codePointCount(0, source.indexOf('\uFFFC')), map.toChars(picture))
        assertEquals("\uD83C\uDF19 Ada $word\nAda", map.selectedText(0, map.display.length))
        assertEquals("Ada", map.selectedText(name, map.display.length))
    }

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

    /** Long texts with many italics ask for hundreds of places: each is counted from the one before it, whichever way that lies. */
    @Test
    fun placesAreTheSameInWhateverOrderTheyAreAskedFor() {
        val text = "Пишу \uD83D\uDE00 тебе \uD83D\uDE00\uD83D\uDE00 издалека. ".repeat(20)
        val map = TextMap(text, hyphenate = true)
        val chars = text.codePointCount(0, text.length)
        assertEquals(chars, map.chars)
        fun told(at: Int) = TextMap(text, hyphenate = true).toDisplay(at)
        for (at in listOf(0, 7, 6, chars, 3, chars - 1, chars + 5, 0, -4, 40, 41, 39)) assertEquals("$at", told(at), map.toDisplay(at))
    }

    @Test
    fun textWithoutHyphenationIsUnchanged() {
        val map = TextMap("проходили мимо", hyphenate = false)
        assertEquals(map.original, map.display)
        assertEquals(9, map.toDisplay(9))
        assertEquals(9, map.toChars(9))
    }

    @Test
    fun replacedNamesKeepPositionsOfTheCore() {
        val original = "Санни и Кэсси. Санниват не трогаем, Санни!"
        val map = TextMap(original, hyphenate = false, rules = listOf("Санни" to "Sunny", "Кэсси" to "Cassie"))
        assertEquals("Sunny и Cassie. Санниват не трогаем, Sunny!", map.display)
        // Outside the names positions move by the difference in length.
        val i = original.indexOf("и Кэсси")
        assertEquals(map.display.indexOf("и Cassie"), map.toDisplay(i))
        assertEquals(i, map.toChars(map.toDisplay(i)))
        // Inside a replaced name everything maps to its start.
        val cassie = original.indexOf("Кэсси")
        assertEquals(cassie, map.toChars(map.display.indexOf("Cassie") + 3))
        assertEquals(map.display.indexOf("Cassie"), map.toDisplay(cassie + 2))
        val tail = original.lastIndexOf("Санни")
        assertEquals(tail, map.toChars(map.toDisplay(tail)))
        assertEquals(original.length, map.toChars(map.display.length))
        // With hyphens as well.
        val both = TextMap("Санни проходили мимо", hyphenate = true, rules = listOf("Санни" to "Sunny"))
        assertEquals(6, both.toChars(both.toDisplay(6)))
        assertTrue(both.display.startsWith("Sunny про"))
    }
}
