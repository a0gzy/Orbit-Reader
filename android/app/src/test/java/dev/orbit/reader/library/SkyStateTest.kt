package dev.orbit.reader.library

import androidx.compose.runtime.BroadcastFrameClock
import androidx.compose.runtime.saveable.SaverScope
import androidx.compose.ui.graphics.Color
import dev.orbit.reader.look.Look
import dev.orbit.reader.look.Night
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The covers and the light in motion, frame by frame. */
class SkyStateTest {
    private val clock = BroadcastFrameClock()
    private val scope = CoroutineScope(Dispatchers.Unconfined + clock)
    private var time = 0L
    private fun frames(count: Int, each: () -> Unit = {}) = repeat(count) { time += 16_000_000; clock.sendFrame(time); each() }

    private fun book(id: Int) = Book("b$id", "Книга $id", "", "Серия", "$id", null, Way.Unread, 0f, 0, false, 10, null, null)
    private fun sky(at: Int, last: Int = 9) = Sky(book(at), null, if (at > 0) book(at - 1) else null, if (at < last) book(at + 1) else null)

    private inner class Stage(at: Int, still: Boolean = false) {
        val state = SkyState(dawned = true)
        val round = state.round
        val look = Look(Night.ofBook(at), still)
        init { show(at); frames(80) }
        fun show(at: Int) {
            if (round.accept(sky(at))) round.start(scope, look)
            // As OrbitTheme does it when another book is open.
            scope.launch { look.go(Night.ofBook(at)) }
        }
        /** Where every book is seen, by its place on the way. */
        fun places() = round.riders.filter { it.part == Part.Rides }.associate { it.book.id to it.seat - round.pull }
        fun seats() = round.riders.map { it.book.id.drop(1).toInt() to it.seat }.sortedBy { it.first }
        /** Runs so many frames; nothing may jump in any of them. */
        fun smooth(count: Int) {
            var places = places()
            var lamp = look.now.lamp
            var words = round.light
            frames(count) {
                places().let { new -> for ((id, place) in new) places[id]?.let { assertTrue("$id jumps from $it to $place", abs(it - place) < 0.12f) }; places = new }
                look.now.lamp.let { assertTrue("the light jumps from $lamp to $it", far(lamp, it) < 0.16f); lamp = it }
                round.light.let { assertTrue("the words jump from $words to $it", abs(words - it) < 0.35f); words = it }
            }
        }
    }

    private fun far(a: Color, b: Color) = maxOf(abs(a.red - b.red), abs(a.green - b.green), abs(a.blue - b.blue))

    @Test
    fun aTappedNeighbourComesToTheMiddle() {
        val stage = Stage(4)
        assertEquals("b5", stage.round.send(1, scope, stage.look)?.id)
        assertEquals("b5", stage.state.brings)
        // A second tap while it is on its way asks for nothing.
        assertNull(stage.round.send(1, scope, stage.look))
        stage.smooth(6)
        val before = stage.places()
        stage.show(5)
        assertEquals(before["b5"]!!, stage.places()["b5"]!!, 1e-5f)
        assertNull(stage.state.brings)
        stage.smooth(80)
        assertEquals(listOf(4 to -1, 5 to 0, 6 to 1) to 0f, stage.seats() to stage.round.pull)
        assertEquals(1f, stage.round.light, 1e-5f)
        assertEquals(1f, stage.round.besides, 1e-5f)
    }

    @Test
    fun aSkyThatComesLateFindsEverythingReady() {
        val stage = Stage(4)
        stage.round.send(-1, scope, stage.look)
        stage.smooth(45)
        // The cover waits in the middle for its sky.
        assertEquals(0f, stage.places()["b3"]!!, 1e-4f)
        stage.show(3)
        assertEquals(0f, stage.places()["b3"]!!, 1e-4f)
        stage.smooth(80)
        assertEquals(listOf(2 to -1, 3 to 0, 4 to 1) to 0f, stage.seats() to stage.round.pull)
    }

    /** The words of the last change may come to rest in the very frame in which the next tap sets off. */
    @Test
    fun aTapAtTheEndOfAChangeIsNotForgotten() {
        for (wait in 1..45) {
            val stage = Stage(4)
            stage.show(7)
            frames(wait)
            assertEquals("b8", stage.round.send(1, scope, stage.look)?.id)
            frames(12) { assertEquals("after $wait frames", "b8", stage.state.brings) }
            val before = stage.places()
            stage.show(8)
            for ((id, place) in stage.places()) before[id]?.let { assertEquals("after $wait frames $id", it, place, 1e-4f) }
            frames(90)
            assertEquals(listOf(7 to -1, 8 to 0, 9 to 1) to 0f, stage.seats() to stage.round.pull)
        }
    }

    @Test
    fun aFingerThrowsOneBookAfterTheOther() {
        val stage = Stage(2)
        for (next in 3..6) {
            stage.round.take(0)
            for (step in 1..5) {
                stage.round.drag(step * 0.09f, stage.look)
                frames(1)
            }
            assertEquals("b$next", stage.round.letGo(2.5f, scope, stage.look)?.id)
            frames(2)
            val before = stage.places()
            stage.show(next)
            for ((id, place) in stage.places()) before[id]?.let { assertEquals(it, place, 1e-4f) }
            // The next finger comes before the covers rest.
            frames(4)
        }
        stage.smooth(90)
        assertEquals(listOf(5 to -1, 6 to 0, 7 to 1) to 0f, stage.seats() to stage.round.pull)
    }

    @Test
    fun letGoTooEarlyEverythingGoesBack() {
        val stage = Stage(4)
        stage.round.take(1)
        stage.round.drag(0.24f, stage.look)
        frames(1)
        assertTrue(far(stage.look.now.lamp, Night.ofBook(4).lamp) > 0f || stage.look.now.room != Night.ofBook(4).room)
        assertNull(stage.round.letGo(0f, scope, stage.look))
        stage.smooth(80)
        assertEquals(0f to Night.ofBook(4).room, stage.round.pull to stage.look.now.room)
    }

    @Test
    fun aBrokenGestureLiftsNothing() {
        val stage = Stage(4)
        stage.round.take(0)
        stage.round.drag(0.7f, stage.look)
        assertNull(stage.round.letGo(0f, scope, stage.look, broken = true))
        stage.smooth(80)
        assertEquals(0f, stage.round.pull, 0f)
    }

    @Test
    fun aClosedAppRemembersTheLamp() {
        val state = SkyState(dawned = true)
        state.round.accept(sky(4))
        state.spot = Spot(20, 0.3f)
        val saved = with(SkyState.Keeper) { SaverScope { true }.save(state) }!!
        // What a Bundle takes.
        assertTrue((saved as java.io.Serializable) != null && saved.all { it is java.io.Serializable })
        val back = SkyState.Keeper.restore(saved)!!
        assertEquals(1f, back.dawn, 0f)
        back.round.accept(sky(4))
        assertEquals(Spot(20, 0.3f), back.spot)
        // Of another book it means nothing.
        val other = SkyState.Keeper.restore(saved)!!
        other.round.accept(sky(5))
        assertNull(other.spot)
        assertEquals(0f, SkyState.Keeper.restore(with(SkyState.Keeper) { SaverScope { true }.save(SkyState()) }!!)!!.dawn, 0f)
    }

    /** Whoever began to read from the place of the lamp and comes back after the system has closed the app must not be led to the old place. */
    @Test
    fun aPlaceThatWasReadFromIsNotKept() {
        val state = SkyState(dawned = true)
        state.round.accept(sky(4))
        state.spot = Spot(20, 0.3f)
        state.went = true
        val back = SkyState.Keeper.restore(with(SkyState.Keeper) { SaverScope { true }.save(state) }!!)!!
        back.round.accept(sky(4))
        assertNull(back.spot)
        assertEquals(1f, back.dawn, 0f)
    }

    private fun Stage.news(sky: Sky?) { if (round.accept(sky)) round.start(scope, look) }

    /** News from the exchange in the middle of a gesture: what is said of the books changes at once, the covers stay under the finger. */
    @Test
    fun newsUnderTheFinger() {
        val stage = Stage(4)
        stage.state.find = { id -> book(id.drop(1).toInt()) }
        stage.round.take(0)
        stage.round.drag(0.3f, stage.look)
        val fresh = sky(4).copy(book = Book("b4", "Другое имя", "", "Серия", "4", null, Way.Reading, 0.5f, 0, false, 10, null, null), after = book(7))
        stage.news(fresh)
        assertEquals("Другое имя", stage.round.riders.first { it.seat == 0 }.book.name)
        assertEquals(listOf(3 to -1, 4 to 0, 5 to 1) to 0.3f, stage.seats() to stage.round.pull)
        stage.round.drag(0.5f, stage.look)
        frames(1)
        // The book in the hand is the one that is meant, wherever it stands on the shelf by now.
        assertEquals("b5", stage.round.letGo(0f, scope, stage.look)?.id)
        stage.smooth(4)
        stage.news(Sky(book(5), null, book(0), book(1)))
        stage.smooth(80)
        assertEquals(listOf(0 to -1, 1 to 1, 5 to 0) to 0f, stage.seats() to stage.round.pull)
    }

    /** The one in the hand has been taken off the shelf: nobody gets another one instead, everything goes home, and only then the new neighbours come. */
    @Test
    fun aBookThatHasGoneCannotBeLifted() {
        for (still in listOf(false, true)) {
            val stage = Stage(4, still)
            stage.state.find = { id -> if (id == "b5") null else book(id.drop(1).toInt()) }
            stage.round.take(1)
            stage.round.drag(0.7f, stage.look)
            stage.news(sky(4).copy(after = book(7)))
            assertNull(stage.round.letGo(2f, scope, stage.look))
            assertNull(stage.state.brings)
            if (!still) {
                stage.smooth(8)
                assertEquals(listOf(3 to -1, 4 to 0, 5 to 1), stage.seats())
            }
            frames(120)
            assertEquals(listOf(3 to -1, 4 to 0, 7 to 1) to 0f, stage.seats() to stage.round.pull)
        }
    }

    /** Let go too early the covers go home, and what came meanwhile is seen after that. */
    @Test
    fun newsWaitUntilTheCoversAreAtHome() {
        val stage = Stage(4)
        stage.round.take(0)
        stage.round.drag(0.24f, stage.look)
        stage.news(sky(4).copy(before = book(8), after = book(9)))
        assertNull(stage.round.letGo(0f, scope, stage.look))
        // The page is composed anew for any reason: the news still wait.
        frames(3)
        stage.news(sky(4).copy(before = book(8), after = book(9)))
        assertEquals(listOf(3 to -1, 4 to 0, 5 to 1), stage.seats())
        stage.smooth(150)
        assertEquals(listOf(4 to 0, 8 to -1, 9 to 1) to 0f, stage.seats() to stage.round.pull)
    }

    /** Another device has opened the very book that is in the hand: then it only has to arrive. */
    @Test
    fun theBookInTheHandHangsThereAlready() {
        val stage = Stage(4)
        stage.round.take(0)
        stage.round.drag(0.5f, stage.look)
        stage.news(sky(5))
        assertEquals("b4", stage.round.sky?.book?.id)
        assertNull(stage.round.letGo(0f, scope, stage.look))
        assertEquals("b5", stage.round.sky?.book?.id)
        frames(90)
        assertEquals(listOf(4 to -1, 5 to 0, 6 to 1) to 0f, stage.seats() to stage.round.pull)
    }

    /** The last book is taken off the shelf while a finger pulls it. */
    @Test
    fun theLastBookGoesUnderTheFinger() {
        val stage = Stage(0)
        stage.round.take(0)
        stage.round.drag(0.4f, stage.look)
        stage.news(null)
        assertEquals("b0", stage.round.sky?.book?.id)
        assertNull(stage.round.letGo(0f, scope, stage.look))
        frames(150)
        assertNull(stage.round.sky)
        assertEquals(emptyList<Rider>(), stage.round.riders)
    }

    /** Neighbours that change while one book gives way to another wait until that is over. */
    @Test
    fun oneChangeAfterTheOther() {
        val stage = Stage(4)
        stage.news(sky(7))
        frames(12)
        stage.news(sky(7).copy(after = book(2)))
        assertEquals(listOf(6 to -1, 7 to 0, 8 to 1), stage.seats().filter { it.first in 6..8 })
        var light = stage.round.light
        frames(120) { stage.round.light.let { assertTrue(it >= light - 1e-4f); light = it } }
        assertEquals(listOf(2 to 1, 6 to -1, 7 to 0), stage.seats())
    }

    /** The first book of all and the last one that goes: never are two things written at the same place. */
    @Test
    fun oldWordsGoBeforeNewOnesCome() {
        val state = SkyState(dawned = true)
        val look = Look(Night.ofBook(4), false)
        fun show(sky: Sky?) { if (state.round.accept(sky)) state.round.start(scope, look) }
        show(null)
        // The page has said that there is no book.
        state.round.bare = true
        show(sky(4))
        assertTrue(state.round.first && state.round.lightOfEmpty == 1f && state.round.light == 0f)
        frames(60) { state.round.run { assertTrue("$lightOfEmpty and $light", minOf(lightOfEmpty, light) < 0.13f || !first) }; assertEquals(1f, state.round.lightOfButtons, 0f) }
        assertTrue(state.round.light == 1f && !state.round.first)
        state.round.bare = false
        show(null)
        assertEquals(0f to 1f, state.round.lightOfEmpty to state.round.lightOfLast)
        frames(60) { state.round.run { assertTrue("$lightOfEmpty and $lightOfLast", minOf(lightOfEmpty, lightOfLast) < 0.13f) } }
        assertEquals(1f, state.round.lightOfEmpty, 0f)
    }

    /** Started again the app does not know at first what hangs in the sky. It has not said that there is nothing, so there is nothing to take back. */
    @Test
    fun aStartIsNotAnEmptyShelf() {
        val state = SkyState(dawned = true)
        val look = Look(Night.ofBook(4), false)
        assertFalse(state.round.accept(null))
        if (state.round.accept(sky(4))) state.round.start(scope, look)
        assertTrue(!state.round.first && state.round.back)
        assertEquals(listOf(1f, 1f, 1f), state.round.riders.map { state.where(it, frameOf(411f, 905f)).light })
        assertEquals(1f, state.round.blend { if (it == null) 0f else 1f }, 0f)
        var light = 0f
        frames(60) { state.round.light.let { assertTrue(it >= light); light = it } }
        assertEquals(1f, light, 0f)
    }

    @Test
    fun aBookFromTheShelfBreaksARide() {
        val stage = Stage(4)
        stage.round.send(1, scope, stage.look)
        frames(5)
        stage.show(8)
        assertEquals(0f, stage.round.pull, 0f)
        frames(80)
        assertEquals(listOf(7 to -1, 8 to 0, 9 to 1) to 0f, stage.seats() to stage.round.pull)
        assertNull(stage.state.brings)
    }

    /** The colours of the program may come a little later than the sky: they must not fall back meanwhile. */
    @Test
    fun theLightWaitsForItsBook() {
        val stage = Stage(4)
        stage.round.take(0)
        stage.round.drag(0.6f, stage.look)
        stage.round.letGo(0f, scope, stage.look)
        frames(2)
        val lamp = stage.look.now.lamp
        if (stage.round.accept(sky(5))) stage.round.start(scope, stage.look)
        frames(4) { assertTrue(far(stage.look.now.lamp, lamp) < 0.02f) }
        scope.launch { stage.look.go(Night.ofBook(5)) }
        stage.smooth(80)
        assertEquals(Night.ofBook(5).lamp, stage.look.now.lamp)
    }

    @Test
    fun aPageThatComesBackFindsEverythingInItsPlace() {
        val stage = Stage(4)
        stage.round.take(0)
        stage.round.drag(0.5f, stage.look)
        // The page went away with the finger on it.
        stage.state.settle()
        assertEquals(listOf(3 to -1, 4 to 0, 5 to 1) to 0f, stage.seats() to stage.round.pull)
        assertEquals(1f, stage.round.light, 0f)
        assertTrue(!stage.round.moves)
    }

    @Test
    fun onPaperNothingMovesButEverythingWorks() {
        val stage = Stage(4, still = true)
        stage.round.take(0)
        stage.round.drag(0.6f, stage.look)
        assertEquals(0f, stage.round.pull, 0f)
        assertEquals("b5", stage.round.letGo(0f, scope, stage.look)?.id)
        stage.show(5)
        // Without a single frame.
        assertEquals(listOf(4 to -1, 5 to 0, 6 to 1) to 0f, stage.seats() to stage.round.pull)
        assertEquals(1f, stage.round.light, 0f)
    }

    @Test
    fun theLampOfAnotherBookIsNotTakenAlong() {
        val stage = Stage(4)
        stage.state.spot = Spot(3)
        stage.show(4)
        assertEquals(Spot(3), stage.state.spot)
        stage.show(5)
        assertNull(stage.state.spot)
        assertEquals(Spot(3), stage.round.lastSpot)
    }

    @Test
    fun theLampRunsAndFollows() {
        val lamp = OrbitLamp()
        lamp.go(0.4f, 0.4f, scope, still = false)
        assertEquals(0f, lamp.at, 0f)
        var last = 0f
        frames(60) { assertTrue(lamp.at >= last); assertEquals(lamp.home, lamp.at, 1e-6f); last = lamp.at }
        assertEquals(0.4f, lamp.at, 1e-6f)
        // Under a finger it is never far, and it does not jump.
        for (step in 1..20) {
            lamp.follow(0.4f + step * 0.01f, scope, still = false)
            frames(1)
            assertTrue(abs(lamp.at - lamp.target) < 0.03f)
        }
        frames(40)
        assertEquals(0.6f to 0.4f, lamp.at to lamp.home)
        // The reader gets on elsewhere meanwhile: his mark goes there, the lamp stays with the finger.
        lamp.homeGoes(0.5f, scope, still = false)
        frames(1)
        assertTrue(lamp.home > 0.4f && lamp.home < 0.5f && lamp.at == 0.6f)
        frames(40)
        assertEquals(0.6f to 0.5f, lamp.at to lamp.home)
        lamp.go(0.4f, 0.4f, scope, still = true)
        assertEquals(0.4f, lamp.at, 0f)
    }
}
