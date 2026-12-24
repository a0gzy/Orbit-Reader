package dev.orbit.reader.library

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PassageTest {
    private val shelf = Rect(100f, 80f, 260f, 320f)
    private val page = coverOnPage(Size(1200f, 800f), two = true)

    private fun same(a: Rect, b: Rect) = listOf(a.left - b.left, a.top - b.top, a.right - b.right, a.bottom - b.bottom).all { abs(it) < 0.01f }

    @Test
    fun theCoverGoesFromTheShelfToThePageAndBack() {
        assertTrue(same(leafAt(shelf, page, 0f, true).place, shelf) && leafAt(shelf, page, 0f, true).open == 0f)
        assertTrue(same(leafAt(shelf, page, 1f, true).place, page) && leafAt(shelf, page, 1f, true).open == 1f)
        assertTrue(same(leafAt(shelf, page, 0f, false).place, page) && leafAt(shelf, page, 0f, false).open == 1f)
        assertTrue(same(leafAt(shelf, page, 1f, false).place, shelf) && leafAt(shelf, page, 1f, false).open == 0f)
    }

    @Test
    fun itIsNearBeforeItOpensAndClosedBeforeItLeaves() {
        for (step in 0..100) {
            val t = step / 100f
            val going = leafAt(shelf, page, t, true)
            if (going.open > 0.4f) assertTrue("$t", same(going.place, page))
            val back = leafAt(shelf, page, t, false)
            if (abs(back.place.left - page.left) > 40f) assertTrue("$t: ${back.open}", back.open < 0.25f)
        }
    }

    @Test
    fun itOpensInTheFoldOfASpreadOrOverTheOnlyPage() {
        assertEquals(600f, page.left, 0.01f)
        assertTrue(page.right <= 1200f && page.top >= 0f && page.bottom <= 800f)
        val phone = coverOnPage(Size(411f, 905f), two = false)
        assertEquals(411f - phone.right, phone.left, 0.01f)
        assertTrue(phone.width > 350f && phone.height < 905f)
        assertEquals(1.5f, phone.height / phone.width, 0.001f)
    }
}
