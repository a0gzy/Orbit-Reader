package dev.orbit.reader.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BookRowTest {
    private fun book(id: Int, way: Way = Way.Unread) = Book("b$id", "Книга $id", "", "", "", null, way, 0f, 0, false, 40, null, null)
    private fun spine(high: Float = 200f) = Spine(SpineFace.Narrow, 60f, high, 70f, 16f, false, 170f, 20f, emptyList(), "", 0f, 190f)
    private val pull = PullOut(150f, 180f, 16f)
    private fun of(groups: List<Group>, open: String? = "b0", pulled: BookKey? = null, room: Float = 900f) =
        RowOf(groups, { spine() }, open, pulled, pull, room, "Все книги", { it.length * 8f }, { it.length * 6f })
    private val two = listOf(Group("Море", listOf(book(0), book(1), book(2))), Group("Без серии", listOf(book(3), book(4))))
    private fun BookRow.goal(id: Int) = find("b$id")!!.to

    @Test
    fun booksStandSideBySideInTheMiddle() {
        val row = rowOf(of(two))
        assertFalse(row.scrolls)
        // The open book leaves a gap in its group.
        assertEquals(1f, row.goal(0).gap, 0f)
        assertEquals(row.goal(0).x + ROW_EMPTY + ROW_GAP, row.goal(1).x, 0.01f)
        assertEquals(row.goal(1).x + 60f + ROW_GAP, row.goal(2).x, 0.01f)
        val left = row.goal(0).x
        val right = row.goal(4).x + 60f
        assertTrue("$left $right", left > 0f && kotlin.math.abs(left + right - 900f) < 24f)
        // Books that belong to no series are called as on the PC.
        assertEquals(listOf("Море", "Вне серий"), row.labels.map { it.name })
        // At first everything comes from nothing, where it belongs.
        assertTrue(row.slots.all { it.from.here == 0f && it.from.x == it.to.x })
    }

    @Test
    fun oneThatIsPulledOutHasRoomAndTheOthersGoThereInOneMovement() {
        val before = rowOf(of(two))
        val after = rowOf(of(two, pulled = BookKey("b1")), before)
        val one = after.find("b1")!!
        assertEquals(0f, one.now(0f).out, 0f)
        assertEquals(1f, one.to.out, 0f)
        assertEquals(before.goal(2).x, after.find("b2")!!.now(0f).x, 0f)
        assertTrue(after.goal(2).x >= after.goal(1).x + pull.wide(spine()))
        // Half-way everybody is half-way, and nobody runs into the other.
        for (share in listOf(0f, 0.2f, 0.5f, 0.8f, 1f)) {
            val now = after.slots.map { it.now(share) to it.now(share).wide(it.spine, pull) }
            for ((a, b) in now.zipWithNext()) assertTrue("$share: $a $b", b.first.x >= a.first.x + a.second - 0.5f)
        }
        // The same again changes nothing.
        assertTrue(rowOf(of(two, pulled = BookKey("b1")), after).standsAs(after))
        assertFalse(rowOf(of(two), after).standsAs(after))
    }

    @Test
    fun newsInTheMiddleOfAMovementGoOnFromThere() {
        val before = rowOf(of(two))
        val moving = rowOf(of(two, pulled = BookKey("b1")), before)
        val news = rowOf(of(listOf(Group("Море", listOf(book(0), book(1, Way.Reading), book(2))), two[1]), pulled = BookKey("b1")), moving, share = 0.4f)
        assertEquals(moving.find("b1")!!.now(0.4f), news.find("b1")!!.now(0f))
        assertEquals(moving.find("b3")!!.now(0.4f), news.find("b3")!!.now(0f))
        assertEquals(Way.Reading, news.find("b1")!!.book.way)
        // The shelf was pushed meanwhile: what is on its way does not jump with it.
        val shifted = rowOf(of(two), moving, share = 0.4f, shift = -50f)
        assertEquals(moving.find("b3")!!.now(0.4f).x - 50f, shifted.find("b3")!!.now(0f).x, 0.01f)
    }

    @Test
    fun aFingerLeadsTheRowFromWhereverItIs() {
        val before = rowOf(of(two))
        // One book is still on its way out when a finger takes another one.
        val moving = rowOf(of(two, pulled = BookKey("b1")), before)
        val goal = rowOf(of(two, pulled = BookKey("b3")))
        val led = moving.ledTo(goal)
        for (slot in moving.slots) for (share in listOf(0.2f, 0.6f, 1f)) assertEquals("${slot.key}", slot.now(share), led.find(slot.key)!!.now(share, 0f))
        for ((a, b) in moving.labels.zip(led.labels)) assertEquals(a.now(0.4f), b.now(0.4f, 0f))
        // The row goes on by itself while the finger rests, and in the end everything stands where the finger wants it.
        assertEquals(moving.goal(4).x, led.find("b4")!!.now(1f, 0f).x, 0f)
        for (slot in goal.slots) assertEquals(slot.to, led.find(slot.key)!!.now(1f, 1f))
        // Let go in the middle: from there it goes on without a jump.
        val on = rowOf(of(two, pulled = BookKey("b3")), led, share = 0.5f, hand = 0.4f)
        for (slot in led.slots) assertEquals(slot.now(0.5f, 0.4f), on.find(slot.key)!!.now(0f))
        // News under the finger: what it has done of its way stays done.
        val anew = rowOf(of(two, pulled = BookKey("b1")), led, share = 1f, hand = 0.4f).ledTo(goal, gone = 0.4f)
        for (slot in led.slots) {
            assertEquals(slot.now(1f, 0.4f).x, anew.find(slot.key)!!.now(0f, 0f).x, 0.01f)
            assertEquals(slot.now(1f, 0.4f).x, anew.find(slot.key)!!.now(1f, 0f).x, 0.01f)
        }
        // Books that are led into sight are there in time.
        assertTrue(led.seen(goal.goal(3).x, goal.goal(3).x + 200f, 1f).any { it.key.book == "b3" })
    }

    @Test
    fun whereThereIsNoLineForNamesTheyStandBeforeTheirBooks() {
        val room = RowOf(two, { spine() }, "b0", null, pull, 300f, "Все книги", { it.length * 8f }, { it.length * 6f }, { if (it == "Все книги") 0f else 20f })
        val row = rowOf(room)
        assertEquals(20f, row.goal(0).x, 0f)
        assertEquals(row.labels[1].to.x + 20f, row.goal(3).x, 0.01f)
        assertTrue(row.labels.all { it.note.isEmpty() && !it.line })
        // The whole shelf needs no name there.
        val all = rowOf(RowOf(listOf(Group("", listOf(book(1), book(2)))), { spine() }, null, null, pull, 60f, "Все книги", { it.length * 8f }, { it.length * 6f }, { if (it == "Все книги") 0f else 20f }))
        assertEquals(0f, all.goal(1).x, 0f)
    }

    @Test
    fun booksThatAreNotShownAnyMoreGoAwayWhereTheyStand() {
        val before = rowOf(of(two))
        val less = rowOf(of(two.take(1)), before)
        val gone = less.slots.filter { it.at < 0 }
        assertEquals(listOf("b3", "b4"), gone.map { it.key.book })
        assertTrue(gone.all { it.to.here == 0f && it.to.x == it.from.x && it.from.here == 1f })
        assertEquals(1, less.labels.count { it.to.here > 0f })
        // The next time they are not there at all.
        assertEquals(3, rowOf(of(two.take(1)), less).slots.size)
        // And come back by themselves.
        assertEquals(0f, rowOf(of(two), rowOf(of(two.take(1)), less)).find("b3")!!.from.here, 0f)
    }

    @Test
    fun aLongShelfScrollsAndABookWithSeveralTagsStandsInSeveralGroups() {
        val many = (0 until 30).map(::book)
        val row = rowOf(of(listOf(Group("Проза", many), Group("Снова", listOf(many[3], many[4])))))
        assertTrue(row.scrolls && row.wide > 1800f)
        assertEquals(0f, row.goal(0).x, 0f)
        val again = row.find(BookKey("b3", 1))
        assertNotNull(again)
        assertTrue(again!!.to.x > row.goal(3).x)
        assertEquals("30 книг", row.labels[0].note.replace('\u00A0', ' '))
        assertEquals("", row.labels[1].note)
        // Only what a finger can see is there.
        val seen = row.seen(600f, 1000f, 1f)
        assertTrue(seen.size in 6..9 && seen.all { it.to.x < 1000f && it.to.x + 60f > 600f })
        // While all of them change places those are there that are seen before or after it.
        val turned = rowOf(of(listOf(Group("Проза", many.reversed()))), row)
        val both = turned.seen(0f, 400f, 0.5f).map { it.key.book }
        assertTrue("$both", "b1" in both && "b29" in both && both.size < 16)
    }

    @Test
    fun aShortGroupMakesRoomForItsName() {
        val names = listOf(Group("Лев Островский", listOf(book(1))), Group("Марта Линд", listOf(book(2))))
        val row = rowOf(of(names, room = 100f))
        assertTrue(row.goal(2).x >= row.goal(1).x + 14 * 8f)
        // One name that would never end does not push the others out of sight.
        val endless = rowOf(of(listOf(Group("О".repeat(80), listOf(book(1))), names[1]), room = 100f))
        assertTrue(endless.goal(2).x < 260f)
    }

    @Test
    fun theOnlyGroupThatBelongsToNoneHasTheNameOfTheWholeShelf() {
        assertEquals("Все книги", rowOf(of(listOf(Group("Без серии", listOf(book(1)))))).labels.single().name)
        assertEquals("Все книги", rowOf(of(listOf(Group("", listOf(book(1)))))).labels.single().name)
        assertEquals("Море", rowOf(of(listOf(Group("Море", listOf(book(1)))))).labels.single().name)
        assertTrue(rowOf(of(emptyList())).slots.isEmpty())
        // Among others a group without a name holds books whose author nobody knows.
        assertEquals(listOf("Без автора", "Море"), rowOf(of(listOf(Group("", listOf(book(1))), Group("Море", listOf(book(2)))))).labels.map { it.name })
        assertEquals(5, starsIn("★★★★★"))
        assertEquals(0, starsIn("Без оценки"))
    }

    @Test
    fun aBookThatIsSmallGrowsWhenItComesOut() {
        val small = spine(high = 120f)
        assertEquals(1.25f, pull.grown(small), 0.001f)
        assertEquals(1f, pull.grown(spine(high = 200f)), 0f)
        assertEquals((60f + 80f) * 1.25f + SPINE_HINGE + 180f, pull.wide(small), 0.01f)
        // A tall one keeps below the hours of the day, and beside a flap that needs its room it is a little smaller.
        assertEquals(0.9f, PullOut(150f, 180f, 14f, most = 180f).grown(spine(high = 200f)), 0.001f)
        assertEquals(170f, PullOut(150f, 150f, 14f, both = 170f).let { (60f + 200f / 1.5f) * it.grown(spine(high = 200f)) }, 0.1f)
    }

    @Test
    fun theNoteOfAGroupCountsItsBooksInWords() {
        assertEquals("", groupNote((1..4).map(::book)))
        assertEquals("5 книг, прочитано 2", groupNote(listOf(book(1, Way.Finished), book(2, Way.Finished), book(3), book(4), book(5, Way.Cloud))).replace('\u00A0', ' '))
        assertEquals("22 книги", groupNote((1..22).map(::book)).replace('\u00A0', ' '))
        // Under "Прочитанные" the second number would say the same again.
        assertEquals("6 книг", groupNote((1..6).map { book(it, Way.Finished) }).replace('\u00A0', ' '))
    }

    @Test
    fun overItsEndARowGivesLessAndLess() {
        assertEquals(40f, stretched(30f, 10f, 100f), 0f)
        val once = stretched(100f, 20f, 100f)
        assertEquals(110f, once, 0.01f)
        val twice = stretched(once, 20f, 100f)
        assertTrue(twice > once && twice - once < 10f)
        // Back it goes with the finger.
        assertEquals(once - 5f, stretched(once, -5f, 100f), 0.01f)
        assertEquals(90f, stretched(once, -20f, 100f), 0.01f)
        var at = 0f
        repeat(100) { at = stretched(at, -50f, 100f) }
        assertTrue("$at", at >= -90f && at < -60f)
        // A row that fits gives a little, too.
        assertEquals(5f, stretched(0f, 10f, 0f), 0.01f)
    }
}
