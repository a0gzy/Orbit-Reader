package dev.orbit.reader.library

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The shelf without a screen: without a scope everything goes at once to where it belongs, and the hand holds it wherever it wants. */
class ShelfStateTest {
    private val letters = SpineLetters(0.66f) { it.length * 0.4f }
    private val cuts = SpineFace.entries.associateWith { letters }
    private fun book(id: Int, way: Way = Way.Unread, percent: Float = 0f) = Book("b$id", "Книга $id", "Автор", "", "", null, way, percent, 0, false, 40, null, null)
    private val tablet = frameOf(1280f, 752f, Edges(top = 24f))
    private val phone = frameOf(411f, 905f, Edges(top = 32f, bottom = 20f))

    private fun scene(books: List<Book>, open: String? = "b0", frame: Frame = tablet) = Shelf(listOf(Group("Море", books)), Counts(books.size), known = true).let { shelf ->
        Scenery(frame, shelf, open, spinesOf(books.map { it.spineKey }, SpineForm(frame.tall), cuts), pullOf(frame, 1f), ShelfName("Все книги", all = true), { it.length * 7f }, { it.length * 6f })
    }
    private val six = (0..5).map { book(it) }
    private fun shelf(books: List<Book> = six, frame: Frame = tablet) = ShelfState().also { it.show(scene(books, frame = frame)) }
    private fun near(a: Seat, b: Seat, by: Float = 0.6f) = listOf(a.x - b.x, a.y - b.y, a.high - b.high, a.back - b.back, a.front - b.front, a.flap - b.flap).all { abs(it) <= by }

    @Test
    fun booksStandOnTheFloorWithTheirSpines() {
        val state = shelf()
        for (id in 1..5) {
            val seat = state.seat("b$id")!!
            assertEquals(tablet.floor, seat.y + seat.high / 2, 0.01f)
            assertEquals(0f, seat.front + seat.flap, 0f)
            assertTrue(seat.back >= SPINE_LEAST && seat.left > 0f && seat.left + seat.wide < tablet.width)
        }
        assertNull(state.seat("nobody"))
        // Only its spine is seen: there is no cover that could fly to the page.
        assertNull(state.cover("b2"))
        // The light falls into the place of the open book.
        assertEquals(state.seat("b0")!!.left + ROW_EMPTY / 2, state.beam!!, 0.6f)
        assertTrue(state.caught(state.beam!!) > 0.99f && state.caught(state.beam!! + 300f) == 0f)
    }

    @Test
    fun oneIsPulledOutAndPutBack() {
        val state = shelf()
        val home = state.seat("b3")!!
        state.pull(BookKey("b3"))
        val out = state.seat("b3")!!
        assertTrue(out.flap > 130f && out.y + out.high / 2 < tablet.floor - 10f)
        assertEquals(out.high / 1.5f, out.front, 0.1f)
        assertEquals(0f, out.dim, 0f)
        val cover = state.cover("b3")!!
        assertEquals(out.front, cover.width, 0.01f)
        assertTrue(state.seat("b4")!!.left > out.left + out.wide + out.flap)
        // Another one takes its place, and the open book cannot be pulled out at all.
        state.pull(BookKey("b4"))
        assertTrue(near(home.copy(x = state.seat("b3")!!.x), state.seat("b3")!!))
        state.pull(BookKey("b0"))
        assertEquals("b4", state.pulled?.book)
        state.pull(null)
        assertTrue(near(home, state.seat("b3")!!))
    }

    @Test
    fun aFingerPullsItAsFarAsItGoes() {
        val state = shelf()
        val key = BookKey("b2")
        val home = state.seat("b2")!!
        state.take(key, out = true)
        assertTrue(near(home, state.seat("b2")!!))
        state.hold(0.5f)
        val half = state.seat("b2")!!
        assertEquals(state.row.find(key)!!.spine.cover / 2, half.front, 1f)
        // Let go too early it goes back, later it comes by itself.
        state.hold(0.2f)
        state.release(key, out = true)
        assertNull(state.pulled)
        assertTrue(near(home, state.seat("b2")!!))
        state.take(key, out = true)
        state.hold(0.6f)
        state.release(key, out = true)
        assertEquals(key, state.pulled)
        val out = state.seat("b2")!!
        // Pushed down it goes back in the same way.
        state.take(key, out = false)
        assertTrue(near(out, state.seat("b2")!!))
        state.hold(0.1f)
        state.release(key, out = false)
        assertEquals(key, state.pulled)
        state.take(key, out = false)
        state.hold(0.9f)
        state.release(key, out = false)
        assertNull(state.pulled)
        assertTrue(near(home, state.seat("b2")!!))
    }

    @Test
    fun newsInTheMiddleOfAPullDoNotLetItJump() {
        val state = shelf()
        val key = BookKey("b2")
        state.take(key, out = true)
        state.hold(0.4f)
        val before = state.seat("b2")!!
        state.show(scene(six.map { if (it.id == "b2") book(2, Way.Reading, 0.3f) else it }))
        assertTrue(near(before, state.seat("b2")!!))
        assertEquals(Way.Reading, state.row.find(key)!!.book.way)
        state.hold(0.42f)
        assertTrue(near(before, state.seat("b2")!!, 14f))
        state.hold(1f)
        assertTrue(state.seat("b2")!!.flap > 130f)
        state.release(key, out = true)
        assertEquals(key, state.pulled)
        // It is taken off the shelf while it is out.
        state.show(scene(six.filter { it.id != "b2" }))
        assertNull(state.pulled)
        assertNull(state.seat("b2"))
        // The hand does not know that yet.
        state.hold(0.5f)
        state.release(key, out = true)
        state.carry(key, 100f, 100f)
        assertNull(state.carried)
    }

    @Test
    fun itIsCarriedIntoTheSkyOrLetGoTooLow() {
        for (frame in listOf(tablet, phone)) {
            val state = shelf(frame = frame)
            val key = BookKey("b2")
            state.take(key, out = true)
            state.hold(1f)
            val held = state.seat("b2")!!
            val x = held.x
            val y = held.y
            state.carry(key, x, y)
            val one = state.carried!!
            assertTrue(near(held, state.seat("b2")!!, 1.5f))
            // The others have closed up behind it.
            assertTrue(state.seat("b3")!!.left - (state.seat("b1")!!.let { it.left + it.wide }) < 90f)
            state.carryTo(x, y - 30f)
            assertEquals(held.y - 30f, state.seat("b2")!!.y, 0.1f)
            assertFalse(state.drop())
            // On its way back it is still drawn, and then stands there again.
            assertTrue(one.returns)
            assertNull(state.carried)
            state.carry(key, x, y)
            state.carryTo(frame.x, frame.y)
            assertTrue(state.near(state.carried!!) > 0.99f)
            val high = state.seat("b2")!!
            assertEquals(0f, high.back, 0.01f)
            assertEquals(frame.cover.width, high.front, 1f)
            assertTrue(state.drop())
            state.handOver()
            assertNull(state.carried)
        }
    }

    /** Pulled out by a long way of the finger it hangs far below it at first; it comes up to it, and a finger in the sky is enough. */
    @Test
    fun aCarriedBookCatchesUpWithTheFinger() {
        for (frame in listOf(tablet, phone)) {
            val state = shelf(frame = frame)
            val key = BookKey("b2")
            state.take(key, out = true)
            state.hold(1f)
            val held = state.seat("b2")!!
            // The finger is ahead, and a little to the right of the middle.
            val x = held.x + 20f
            val y = held.y - PULL_OFF
            state.carry(key, x, y)
            assertTrue(near(held, state.seat("b2")!!, 1.5f))
            var before = held.y
            for (step in 1..11) {
                state.carryTo(x, y - step * 10f)
                val now = state.seat("b2")!!.y
                assertTrue("$step: $before, $now", now < before && before - now < 24f)
                before = now
            }
            val there = state.seat("b2")!!
            assertEquals(x, there.x, 0.1f)
            assertEquals(y - 110f, there.y, 0.1f)
            // Led down again it does not sink through the floor.
            state.carryTo(x, held.y + 60f)
            assertTrue(state.seat("b2")!!.let { it.y + it.high / 2 } < frame.floor + 1f)
            state.carryTo(x, y - 110f)
            assertTrue(state.drop())
        }
    }

    /** There the lamp hangs beside the shelf: a book that is let go where it came off flies, or over there; one that is led down again goes home. */
    @Test
    fun onAPhoneThatLiesACarriedBookCanBePutBack() {
        for ((width, height) in listOf(905f to 411f, 740f to 360f)) {
            val frame = frameOf(width, height)
            assertEquals(Scene.Low, frame.scene)
            val key = BookKey("b2")
            fun dropped(right: Float, up: Float): Boolean {
                val state = shelf(frame = frame)
                val home = state.seat("b2")!!
                state.take(key, out = true)
                state.hold(1f)
                state.carry(key, home.x, home.y - PULL_OFF)
                // Up first, as a finger does it, then to where it lets go.
                for (step in 1..12) state.carryTo(home.x, home.y - PULL_OFF - step * 8f)
                state.carryTo(home.x + right, home.y - up)
                return state.drop()
            }
            assertFalse(dropped(0f, 0f))
            assertFalse(dropped(60f, 80f))
            assertTrue(dropped(0f, PULL_OFF))
            assertTrue(dropped(60f, PULL_OFF + 20f))
            assertTrue(dropped(frame.shelf.left - 10f - shelf(frame = frame).seat("b2")!!.x, 20f))
        }
    }

    @Test
    fun nothingStaysInTheAirWhenTheShelfGoesAwayUnderAFinger() {
        val state = shelf()
        val key = BookKey("b2")
        val home = state.seat("b2")!!
        // In the middle of a pull: too little for coming out by itself.
        state.take(key, out = true)
        state.hold(0.2f)
        state.letGo(key)
        assertNull(state.pulled)
        assertTrue(near(home, state.seat("b2")!!))
        // Further out it stays out.
        state.take(key, out = true)
        state.hold(0.7f)
        state.letGo(key)
        assertEquals(key, state.pulled)
        // In the hand, high over the shelf.
        val out = state.seat("b2")!!
        state.carry(key, out.x, out.y)
        state.carryTo(out.x + 40f, out.y - 200f)
        state.letGo(key)
        assertNull(state.carried)
        assertTrue(near(home, state.seat("b2")!!))
        // And once more, when nothing is held any more, it does nothing.
        state.letGo(key)
        assertTrue(near(home, state.seat("b2")!!))
    }

    @Test
    fun anotherBookBecomesTheLight() {
        val state = shelf()
        state.pull(BookKey("b4"))
        val before = state.beam!!
        state.show(scene(six, open = "b4"))
        assertNull(state.pulled)
        assertTrue(state.beam!! > before + 100f)
        // The one before it stands there again as a spine.
        val home = state.seat("b0")!!
        assertEquals(tablet.floor, home.y + home.high / 2, 0.01f)
        // Without a place on the shelf there is no beam.
        state.show(scene(six.drop(1), open = "b0"))
        assertNull(state.beam)
    }

    @Test
    fun aLongShelfShowsTheOpenBookAndStaysWhereItWasLeft() {
        val many = (0..79).map { book(it) }
        val state = ShelfState().also { it.show(scene(many, open = "b30")) }
        assertTrue(state.roll.at in 500f..state.roll.most - 500f)
        assertTrue(state.beam!! in 300f..980f)
        // What is pulled out is wholly in sight.
        state.pull(BookKey("b44"))
        state.seat("b44")!!.let { assertTrue("$it", it.left > 30f && it.left + it.wide + it.flap < tablet.width - 30f) }
        val at = state.roll.at
        @Suppress("UNCHECKED_CAST")
        val kept = with(ShelfState.Saver) { object : androidx.compose.runtime.saveable.SaverScope { override fun canBeSaved(value: Any) = true }.save(state) }!!
        val again = ShelfState.Saver.restore(kept)!!
        // The app has started again; until the core has answered nothing is known, and nothing is forgotten.
        again.show(Scenery(tablet, Shelf(), null, emptyMap(), pullOf(tablet, 1f), ShelfName("Все книги", all = true), { 0f }, { 0f }))
        again.show(scene(many, open = "b30"))
        assertEquals(at, again.roll.at, 0.01f)
        assertEquals("b44", again.pulled?.book)
        // A search leaves two: they stand in the middle, and the place in the shelf is forgotten.
        again.show(scene(many.take(2), open = "b30"))
        assertEquals(0f, again.roll.at, 0f)
        assertNotNull(again.seat("b1"))
    }

    @Test
    fun theGroundRisesOverAKeyboard() {
        assertEquals(0f, raisedBy(phone, 0f), 0f)
        val up = raisedBy(phone, 300f)
        // The names of the groups lie right over the keyboard.
        assertEquals(phone.height - 300f, phone.floor + SIGNS + NAMES + 2f - up, 0.5f)
        for (frame in listOf(phone, tablet)) assertTrue(frame.floor - frame.tall - raisedBy(frame, 700f) >= frame.bar.bottom)
    }

    @Test
    fun aBookThatIsOutFitsOnEveryScreen() {
        val frames = listOf(
            tablet, phone, frameOf(1100f, 720f, Edges(top = 28f, bottom = 20f)), frameOf(800f, 1232f, Edges(top = 24f)), frameOf(390f, 844f, Edges(top = 28f)),
            frameOf(360f, 740f, Edges(top = 28f, bottom = 20f)), frameOf(360f, 640f, Edges(top = 24f)), frameOf(905f, 411f, Edges(left = 32f)),
        )
        for (frame in frames) for (scale in listOf(1f, 1.3f)) {
            val pull = pullOf(frame, scale)
            val spine = spinesOf(listOf(book(1).spineKey), SpineForm(frame.tall), cuts).values.single()
            // On a phone that lies it may use the margins, too.
            val room = if (frame.scene == Scene.Low) frame.shelf.width - frame.edges.right - 8f else frame.shelf.width - marginOf(frame, true) - marginOf(frame, false) + 16f
            assertTrue("${frame.scene} ${frame.width} $scale: ${pull.wide(spine)} in $room", pull.wide(spine) <= room)
            assertTrue(pull.flap >= 132f && spine.high * pull.grown(spine) <= frame.floor - frame.bar.bottom)
            // On a large screen it keeps below the hours of the day, as the others do.
            if (frame.scene == Scene.Wide || frame.scene == Scene.Tall) assertTrue(pull.lift + spine.high * pull.grown(spine) <= frame.tall + 0.1f)
            // The words about today stand right above the horizon.
            if (frame.scene != Scene.Low) assertTrue(frame.floor - pull.lift - spine.high * pull.grown(spine) >= frame.horizon.top - 4.5f)
        }
    }
}
