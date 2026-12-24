package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.look.between
import dev.orbit.reader.look.soft
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

// Books on their way. The one that is opened leaves the shelf, rises and turns its cover to the front; the one before it comes down and
// stands among the others with its spine. They bow to different sides, and the one that rises passes before the other.

/** A book wherever it is: on the shelf, in a hand, in the air or in the sky. In dp of the window. */
@Immutable
data class Seat(
    /** Its middle. */
    val x: Float, val y: Float, val high: Float,
    /** How wide its spine and its cover are seen: a box that turns shows both. */
    val back: Float, val front: Float,
    /** The flap of its jacket beside the cover; it folds away as soon as the book leaves the shelf. */
    val flap: Float = 0f,
    /** 1 in the half-dark of the shelf, 0 in full light. */
    val dim: Float = 0f,
) {
    val wide: Float get() = back + front
    val left: Float get() = x - wide / 2
    val top: Float get() = y - high / 2
}

/** The seat of the open book. */
fun Frame.inTheSky(): Seat = Seat(cover.x, cover.y, cover.height, 0f, cover.width)

/** How much is seen of a side that was `a` wide and will be `b`, while the box turns. A side that stays only grows. */
private fun side(a: Float, b: Float, turned: Float): Float {
    val angle = turned * PI.toFloat() / 2
    return if (a > 0f && b > 0f) between(a, b, turned) else a * cos(angle) + b * sin(angle)
}

/** Straight from one seat to another, turning on the way: how a hand brings a book to the lamp, and how all of them go into the grid. */
fun turned(from: Seat, to: Seat, share: Float): Seat {
    val turn = soft(share, 0.1f, 0.9f)
    return Seat(
        between(from.x, to.x, share), between(from.y, to.y, share), between(from.high, to.high, share), side(from.back, to.back, turn), side(from.front, to.front, turn),
        between(from.flap, to.flap, turn), between(from.dim, to.dim, turn),
    )
}

/** One book in the air. `rises`: it goes up and becomes the light, otherwise it goes home. `side`: to which side its way bows, -1 or 1. */
@Immutable
class Flight(val book: Book, val rises: Boolean, val from: Seat, private val side: Float) {
    /** Where it is after this part of its way, 0 to 1. The goal may move itself: the shelf makes room meanwhile. */
    fun at(share: Float, goal: Seat): Seat {
        // Who rises leaves the shelf upwards; who sinks comes into its place from above.
        val (below, above) = if (rises) from to goal else goal to from
        val way = hypot(below.x - above.x, below.y - above.y)
        // From near by it goes nearly straight.
        val bow = side * way * 0.42f * ((below.y - above.y) / (way + 1f)).coerceIn(0f, 1f)
        val bendX = between(below.x, above.x, 0.12f) + bow
        val bendY = between(above.y, below.y, 0.2f)
        val rest = 1f - share
        fun along(a: Float, b: Float, c: Float) = rest * rest * a + 2 * share * rest * b + share * share * c
        // The cover comes to the front soon after the start, and goes away shortly before the end.
        val turn = if (rises) soft(share, 0f, 0.7f) else soft(share, 0.3f, 1f)
        return Seat(
            along(from.x, bendX, goal.x), along(from.y, bendY, goal.y), between(from.high, goal.high, share), side(from.back, goal.back, turn), side(from.front, goal.front, turn),
            if (rises) from.flap * (1f - share * 2.5f).coerceAtLeast(0f) else goal.flap * ((share - 0.4f) / 0.6f).coerceAtLeast(0f),
            between(from.dim, goal.dim, if (rises) (share * 3f).coerceAtMost(1f) else soft(share, 0.5f, 1f)),
        )
    }

    /** How deep the shadow under it is: only in the air. */
    fun shadow(share: Float): Float = (5f * share * (1f - share)).coerceAtMost(1f)
}
