package dev.orbit.reader.reader

import org.junit.Assert.assertEquals
import org.junit.Test

class PageLinesTest {
    private fun plain(text: String) = text.replace('\u00A0', ' ').replace("*", "")

    @Test
    fun timeIsToldAsInTheMenu() {
        assertEquals(listOf("меньше минуты", "7 мин", "1 ч", "1 ч 51 мин", "12 ч 5 мин"), listOf(0, 7, 60, 111, 725).map { plain(leftOf(it)) })
    }

    @Test
    fun theFootIsToldShorterWhereThereIsNoRoom() {
        assertEquals(listOf("7 мин до конца главы, 21 из 32", "глава 7 мин, 21 из 32", "7 мин, 21 из 32", "21 из 32"), chapterTold(7, 21, 32).map(::plain))
        assertEquals(listOf("6 ч 29 мин до конца книги", "книга 6 ч 29 мин", ""), bookTold(389).map(::plain))
        assertEquals("6 ч 29 мин до конца книги, 22 из 32", plain(bookTold(389, 22, 32).first()))
    }

    /** Before the speed of reading is known there are only the pages, and nothing about the book. */
    @Test
    fun withoutASpeedOnlyThePagesAreTold() {
        assertEquals(setOf("21 из 32"), chapterTold(null, 21, 32).map(::plain).toSet())
        assertEquals(setOf(""), bookTold(null).toSet())
    }
}
