package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.look.between
import dev.orbit.reader.look.soft
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.sign

// The ways of the covers through the sky. There is only one way, and a place on it is a number: 0 is the middle, -1 and 1 the seats of the
// neighbours before and after the open book, -2 and 2 lie out of sight. When another book comes to the middle all covers move on by
// one, so nothing has to be reckoned anew when the hand turns back, lets go or takes the next one in full flight. No Android here.

/** A cover in the sky: its middle in dp of the window, how near it is (1 the open book, 0 a neighbour), and how much is seen of it. */
@Immutable
internal data class Aloft(val x: Float, val y: Float, val near: Float, val light: Float)

/** The angles under which covers leave the middle or come to it on a wide screen: two that change places go around each other. */
private const val OVER = 20f
private const val UNDER = 172f

/** Out of sight on a wide screen: above the window, and behind the edge of the ground. */
private const val ABOVE = 24f
private const val BELOW = 156f

/** How much of the size in the middle a cover has at this distance: on the way it is small, so two of them pass each other. */
internal fun grown(far: Float): Float = (1f - far).coerceIn(0f, 1f).pow(1.6f)

/** The cover at a place of the way. `hand`: the side, -1 or 1, whose cover a finger pulls: that one comes straight to the middle. */
internal fun Frame.aloft(place: Float, hand: Int = 0): Aloft {
    val far = abs(place)
    val before = place < 0f
    val seat = if (planets.isEmpty()) (if (before) 270f else 90f) else planets[if (before) 0 else 1]
    if (far <= 1f) {
        val leaves = if (scene != Scene.Wide || hand == (if (before) -1 else 1)) seat else if (before) OVER else UNDER
        val (x, y) = around(between(leaves, seat, far), outer * far)
        // Where there is no room for neighbours a cover fades on its way.
        return Aloft(x, y, grown(far), if (planets.isEmpty()) soft(1f - far, 0.15f, 0.75f) else 1f)
    }
    val gone = (far - 1f).coerceAtMost(1f)
    if (scene == Scene.Wide) {
        val (x, y) = around(between(seat, if (before) ABOVE else BELOW, gone), outer)
        // The edge of the ground hides what goes down.
        return Aloft(x, y, 0f, if (before) (1f - gone * 1.6f).coerceAtLeast(0f) else 1f)
    }
    val (x, y) = around(seat, outer * (1f + gone * 0.5f))
    return Aloft(x, y, 0f, if (planets.isEmpty()) 0f else (1f - gone * 1.4f).coerceAtLeast(0f))
}

/** Width and height of a cover on its way. */
internal fun Frame.sizeOf(near: Float): Pair<Float, Float> = between(planet.first, cover.width, near) to between(planet.second, cover.height, near)

/** How far a finger that took a neighbour by its cover has pulled it towards the middle, 0 to 1. */
internal fun Frame.pulledIn(side: Int, dx: Float, dy: Float): Float {
    val (x, y) = around(planets[if (side < 0) 0 else 1], 1f)
    return -(dx * (x - this.x) + dy * (y - this.y)) / outer
}

/**
 * How far a swipe turns the sky, forward positive: on a phone the covers go sideways with the finger, on a wide screen the orbit of the
 * neighbours turns like a wheel, upwards or to the left for the next one.
 */
internal fun Frame.swiped(dx: Float, dy: Float, upright: Boolean): Float = if (upright) -dy / (outer * 0.6f) else -dx / if (scene == Scene.Wide) outer * 0.6f else outer

/** How a cover takes part in a change of the sky. */
internal enum class Part {
    /** It travels with all others. */
    Rides,
    /** It is not a neighbour any more and goes where it stands. */
    Leaves,
    /** It is one from now on and comes there. */
    Comes,
}

/** A book in the sky, and its seat when nothing moves. */
@Immutable
internal data class Rider(val book: Book, val seat: Int, val part: Part = Part.Rides)

/** The seats of a sky. */
internal fun ridersOf(sky: Sky): List<Rider> = listOfNotNull(sky.before?.let { Rider(it, -1) }, Rider(sky.book, 0), sky.after?.let { Rider(it, 1) })

/** Who sits where after a change, and by how many seats everything has moved on. */
@Immutable
internal class Seating(val riders: List<Rider>, val moved: Int)

/**
 * The riders of a new sky. When the sky itself brought its book to the middle (`brought`) all covers ride on; otherwise it came another way,
 * and those that do not stay where they are leave or come at their seats.
 */
internal fun reseated(now: List<Rider>, sky: Sky, brought: Boolean): Seating {
    val seats = ridersOf(sky)
    val moved = if (!brought) 0 else now.firstOrNull { it.part != Part.Leaves && it.book.id == sky.book.id }?.seat ?: 0
    val riding = now.filter { it.part != Part.Leaves }.map { Rider(it.book, it.seat - moved, it.part) }
    val out = ArrayList<Rider>()
    for (rider in riding) {
        val wanted = seats.firstOrNull { it.book.id == rider.book.id }
        when {
            wanted != null && wanted.seat == rider.seat -> out += Rider(wanted.book, rider.seat, rider.part)
            // On its way out of sight; two seats further on it is there, wherever a hand holds the round.
            abs(rider.seat) == 2 -> out += Rider(rider.book, rider.seat)
            abs(rider.seat) > 2 -> {}
            else -> out += Rider(rider.book, rider.seat, Part.Leaves)
        }
    }
    for (wanted in seats) if (out.none { it.book.id == wanted.book.id && it.seat == wanted.seat && it.part != Part.Leaves }) {
        // Moving on, the next one comes along the way by itself: its seat was out of sight before.
        val rides = moved != 0 && wanted.seat == moved.sign
        out += Rider(wanted.book, wanted.seat, if (rides) Part.Rides else Part.Comes)
    }
    return Seating(out.distinctBy { it.book.id to it.part }, moved)
}

/** When everything rests again only those are there that belong there. */
internal fun settled(riders: List<Rider>): List<Rider> =
    riders.filter { it.part != Part.Leaves && abs(it.seat) <= 1 }.map { if (it.part == Part.Rides) it else Rider(it.book, it.seat) }

/** So much of the way decides for the other book, and so fast a flick (ways a second). */
private const val ENOUGH = 0.3f
private const val FLICK = 1.1f

/**
 * Where a hand that lets go sends the sky: -1 or 1 for a neighbour, 0 back. `by` is what this hand has pulled. `arriving`: the covers still ride
 * to their seats from the last time; whoever throws them on then wants the next one, wherever they are.
 */
internal fun sentTo(pull: Float, by: Float, speed: Float, before: Boolean, after: Boolean, arriving: Boolean = false): Int {
    val fast = abs(speed) > FLICK
    val side = when {
        fast && speed * by > 0f && (arriving || speed * pull >= 0f) -> speed.sign.toInt()
        // Thrown back it goes back.
        fast -> 0
        abs(pull) > ENOUGH && !(arriving && pull * by <= 0f) -> pull.sign.toInt()
        else -> 0
    }
    return if (side < 0 && !before || side > 0 && !after) 0 else side
}

/** A pull with no neighbour at its end: a little way with a growing resistance, so that the hand feels that there is nobody. */
internal fun held(pull: Float, before: Boolean, after: Boolean): Float {
    val free = if (pull < 0f) before else after
    return if (free) pull.coerceIn(-1f, 1f) else pull.sign * 0.16f * (1f - 1f / (1f + abs(pull) * 3f))
}
