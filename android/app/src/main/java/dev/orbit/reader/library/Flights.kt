package dev.orbit.reader.library

import androidx.compose.animation.core.animate
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.look.turning
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * The great moment of the library: a book leaves the shelf, flies up and becomes the light; the one before it comes down and stands among
 * the others. Sky, title, ring and colours go over in the same movement, see [dev.orbit.reader.look.Look].
 */
@Stable
class Flights {
    /** The books that are in the air, the one that rises last: it is nearer. */
    var books by mutableStateOf<List<Flight>>(emptyList())
        private set

    /** How far they are, 0 to 1. Ask for it only while drawing. */
    var share by mutableFloatStateOf(1f)
        private set
    private var way: Job? = null

    /** A book in the air stands nowhere else meanwhile. */
    fun carries(id: String?): Boolean = id != null && books.any { it.book.id == id }

    /** Where a book is that flies now; `goal` tells where a flight ends at this moment. */
    fun where(id: String, goal: (Flight) -> Seat?): Seat? = books.firstOrNull { it.book.id == id }?.let { flight -> goal(flight)?.let { flight.at(share, it) } }

    /**
     * `came`: where the new book is seen now. `old`: the book that hangs in the sky, `sky` its seat, `home` its place on the shelf; null when
     * it has none there, then it only goes out. Everything is in the air as soon as this returns, so no frame shows a book twice or not at all.
     */
    fun go(scope: CoroutineScope, new: Book, came: Seat, old: Book?, sky: Seat, home: Seat?) {
        way?.cancel()
        // The new one keeps to the side it comes from, the old one goes down at the other.
        val side = if (home != null) (if (came.x < home.x) -1f else 1f) else if (came.x < sky.x) -1f else 1f
        val flying = listOfNotNull(old?.takeIf { home != null && it.id != new.id }?.let { Flight(it, rises = false, from = sky, side = -side) }, Flight(new, rises = true, from = came, side = side))
        share = 0f
        books = flying
        way = scope.launch {
            try {
                animate(0f, 1f, animationSpec = turning()) { value, _ -> share = value }
            } finally {
                // Others may be in the air already.
                if (books === flying) books = emptyList()
            }
        }
    }
}
