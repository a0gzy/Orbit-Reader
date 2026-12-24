package dev.orbit.reader.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateNotesTest {
    @Test
    fun readsNotesWithoutTheirMarks() {
        assertEquals("Что нового\n– Библиотека в новом виде\n– Файл orbit.apk", plainNotes("## Что нового\n- **Библиотека** в новом виде\n* Файл `orbit.apk`\n"))
        // A dash inside of a line is a dash, and a line of its own keeps its place.
        assertEquals("Позиция - общая\n\nСпасибо", plainNotes("Позиция - общая\n\n\n\nСпасибо"))
        assertEquals("", plainNotes("  \n "))
    }

    @Test
    fun longNotesEndWithAWholeWord() {
        val text = plainNotes("слово ".repeat(600))
        assertTrue(text.length <= 1501)
        assertTrue(text.endsWith("слово…"))
    }
}
