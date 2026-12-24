package dev.orbit.reader.library

import kotlin.math.abs
import kotlin.math.hypot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FrameTest {
    private val bars = Edges(top = 28f, bottom = 20f)
    private val screens = listOf(
        1280f to 752f, 1100f to 720f, 1366f to 1024f, 960f to 600f, 800f to 1232f, 720f to 1100f, 411f to 905f, 390f to 844f, 360f to 780f, 360f to 640f, 320f to 568f, 905f to 411f, 780f to 360f, 640f to 360f,
    )

    private fun every(check: (String, Frame) -> Unit) {
        for ((w, h) in screens) for (letters in listOf(1f, 1.3f, 2f)) for (edges in listOf(Edges(), bars, Edges(left = 32f, bottom = 16f))) {
            val frame = frameOf(w, h, edges, letters)
            check("$w x $h, letters $letters, $edges: ${frame.scene}", frame)
        }
    }

    @Test
    fun nothingStandsOnAnotherThing() = every { name, f ->
        val orbit = Box(f.x - f.r, f.y - f.r, f.x + f.r, f.y + f.r)
        assertTrue("$name: words and orbit", !f.words.touches(orbit))
        assertTrue("$name: words and shelf", f.words.bottom <= f.shelf.top + 0.5f || f.words.right <= f.shelf.left)
        assertTrue("$name: orbit and bar", orbit.top >= f.bar.bottom - 6f || f.scene == Scene.Wide)
        assertTrue("$name: shelf and tools", f.floor + SIGNS <= f.tools.top + 1f)
        assertTrue("$name: books and horizon", f.floor - f.tall >= (if (f.scene == Scene.Low) f.bar.bottom else f.horizon.top) - 1f)
        assertTrue("$name: the orbit hangs over the ground", f.y + f.r < f.horizon.top + 1f)
    }

    /** Hours stand under the horizon at a quarter, a half and three quarters of its width. On the smallest screens books may cover them. */
    @Test
    fun noBookCoversTheHours() = every { name, f ->
        if (f.scene != Scene.Low && f.tall > 56.5f) for (at in listOf(0.25f, 0.5f, 0.75f)) assertTrue("$name: $at", f.floor - f.tall >= f.horizon.y(f.width * at) + 24f)
    }

    /** A neighbour in the sky does not run into the bar above it, nor into the ground. */
    @Test
    fun neighboursHaveTheirOwnPlace() = every { name, f ->
        if (f.scene == Scene.Wide) for (at in 0..1) f.planetAt(at).let { (x, y) ->
            assertTrue("$name: bar", y - f.planet.second / 2 >= f.bar.bottom - 1f)
            assertTrue("$name: ground", y + f.planet.second / 2 <= f.horizon.y(x) + 1f)
        }
    }

    @Test
    fun everythingIsOnTheScreen() = every { name, f ->
        for (box in listOf(f.bar, f.words, f.tools, f.cover)) assertTrue("$name: $box", box.left >= f.edges.left - 1f && box.right <= f.width - f.edges.right + 1f && box.top >= 0f && box.bottom <= f.height + 0.5f)
        assertTrue("$name: r ${f.r}", f.r >= 48f && f.tall >= 56f)
        assertTrue("$name: words ${f.words}", f.words.width >= 130f && f.words.height >= 100f)
    }

    @Test
    fun theCoverStaysInsideOfItsOrbit() = every { name, f ->
        assertTrue(name, hypot(f.cover.width / 2, f.cover.height / 2) < f.r * 0.84f)
        assertEquals(name, 1.5f, f.cover.height / f.cover.width, 0.01f)
    }

    @Test
    fun everyKindOfScreenHasItsOwnScene() {
        assertEquals(listOf(Scene.Wide, Scene.Wide, Scene.Tall, Scene.Phone, Scene.Phone, Scene.Low), listOf(1280f to 752f, 1100f to 720f, 800f to 1232f, 411f to 905f, 360f to 640f, 905f to 411f).map { (w, h) -> frameOf(w, h).scene })
    }

    @Test
    fun theHorizonIsHighestInTheMiddle() {
        val bow = Bow(0f, 1000f, 500f, 40f)
        assertEquals(460f, bow.y(500f), 0.01f)
        assertEquals(500f, bow.y(0f), 0.05f)
        assertEquals(500f, bow.y(1000f), 0.05f)
        assertTrue(bow.y(250f) in 468f..472f)
    }

    @Test
    fun aFlightBeginsAndEndsInItsSeats() {
        val frame = frameOf(1280f, 752f)
        val book = bookOf(dev.orbit.reader.core.RemoteBook("a.epub", 1uL, "", null, "", null), null)
        val spine = Seat(300f, 560f, 200f, 60f, 0f, dim = 1f)
        for ((rises, from, to) in listOf(Triple(true, spine, frame.inTheSky()), Triple(false, frame.inTheSky(), spine))) {
            val flight = Flight(book, rises, from, 1f)
            fun near(a: Seat, b: Seat) = listOf(a.x - b.x, a.y - b.y, a.high - b.high, a.back - b.back, a.front - b.front).all { abs(it) < 0.05f }
            assertTrue(near(flight.at(0f, to), from) && near(flight.at(1f, to), to))
            // On its way it is never thinner than its spine.
            assertTrue((0..20).all { flight.at(it / 20f, to).wide >= 59.9f })
        }
    }

    /** Neighbours on the shelf change places with the book in the sky: one passes beside the other. */
    @Test
    fun twoBooksGoAroundEachOther() {
        val book = bookOf(dev.orbit.reader.core.RemoteBook("a.epub", 1uL, "", null, "", null), null)
        for ((w, h) in listOf(1280f to 752f, 411f to 905f)) {
            val frame = frameOf(w, h)
            val home = Seat(w * 0.4f, frame.floor - 70f, 140f, 50f, 0f, dim = 1f)
            val beside = home.copy(x = home.x + 54f)
            val up = Flight(book, true, beside, 1f)
            val down = Flight(book, false, frame.inTheSky(), -1f)
            val least = (0..20).minOf { step -> (step / 20f).let { t -> up.at(t, frame.inTheSky()) to down.at(t, home) }.let { (a, b) -> hypot(a.x - b.x, a.y - b.y) } }
            assertTrue("$w: $least", least > 50f)
        }
    }
}
