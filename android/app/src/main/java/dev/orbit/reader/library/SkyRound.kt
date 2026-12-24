package dev.orbit.reader.library

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import dev.orbit.reader.look.Both
import dev.orbit.reader.look.Look
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.TURN_MILLIS
import dev.orbit.reader.look.Tints
import dev.orbit.reader.look.between
import dev.orbit.reader.look.soft
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A neighbour that was tapped takes this time to the middle. */
private const val RIDE_MILLIS = 460

/** So long a book may take from [Hands.lift] to the new [Sky]; after that nobody believes in it any more and the covers go back. */
private const val PATIENCE = 1500L

/** What the last change of the sky was, as long as something of it is seen. */
private enum class Change {
    /** Nothing, or only what is known about the books that hang there. */
    None,
    /** Other neighbours of the same book. */
    Beside,
    /** Another book. */
    Book,
    /** The first book of all: the words of the empty sky go before it comes. */
    First,
    /** The last book has gone: only then the sky says that it is empty. */
    Gone,
    /** The app was started again, and now it knows what hangs there: the words come up, nothing else moves. */
    Back,
}

/** The covers in the sky, as one round that a finger or a tap moves on; and the change of everything that stands still meanwhile. */
@Stable
internal class SkyRound(private val state: SkyState) {
    /** The sky that is shown. While a finger holds the round it may be behind the one that was given. */
    var sky by mutableStateOf<Sky?>(null)
        private set
    /** The sky before it, as long as something of its words is seen, and how much of them was seen when they began to go. */
    var last by mutableStateOf<Sky?>(null)
        private set
    private var lastLight = 0f
    /** Where its lamp stood when it had been taken away: its words go as they were. */
    var lastSpot: Spot? = null
        private set
    var riders by mutableStateOf<List<Rider>>(emptyList())
        private set

    /** The covers stand on an endless row; `origin` is the seat of the open book, `at` the one in the middle of the sky just now. */
    private var at by mutableFloatStateOf(0f)
    private var origin by mutableIntStateOf(0)
    /** How far everything has moved on towards the next book, -1 to 1. Read while drawing. */
    val pull: Float get() = at - origin
    /** The side whose cover the finger itself has pulled. */
    var hand by mutableIntStateOf(0)
        private set

    private var change by mutableStateOf(Change.None)
    /** How far the change of the words has got and of all that comes or goes without travelling, 0 to 1. */
    var turn by mutableFloatStateOf(1f)
        private set
    /** The lamp catches: its light swells when a book has taken its place, 0 to 1 and back. */
    val flare: Float get() = if (change != Change.Book && change != Change.First || turn >= 1f || turn < 0.5f) 0f else sin(PI.toFloat() * (turn - 0.5f) * 2f)

    /** The sky really was seen empty and has said so: only then these words have to go before a book comes. */
    var bare = false
    /** The words of the empty sky still go. */
    val first: Boolean get() = change == Change.First
    /** The app has just been started again. */
    val back: Boolean get() = change == Change.Back
    private var bareLight = 1f

    /** This book was asked for and its sky has not come yet. */
    var brought by mutableStateOf<String?>(null)
        private set
    /** The new sky is there and its covers still ride to their seats. */
    private var arriving by mutableStateOf(false)
    /** A finger holds the round. */
    private var held = false
    /** The sky that was given last, and whether it waits until the covers are at home again. */
    private var given: Sky? = null
    private var waits = false
    /** What the finger has pulled; on screens without movement it is only counted. */
    private var counted = 0f
    private var base = 0f
    private var goal = 0f
    private var speed = 0f
    private var riding: Job? = null
    private var turning: Job? = null
    /** Another book came another way: a ride that is still on leads nowhere. */
    private var broken = false
    /** Knows the colours of books. */
    var tints: Tints? = null
    private var leaning: Triple<String, Night, Night>? = null
    /** The light leans because of this round; others may lean it too. */
    private var leans = false

    /** Whether something is on its way: a tap then means the round and not a book. */
    val moves: Boolean get() = pull != 0f || brought != null

    /** Another sky. Called while composing, but without being watched there, so that the very frame in which it was given shows it; [start] sets off what has to move. */
    fun accept(new: Sky?): Boolean {
        val old = sky
        val ours = new != null && new.book.id == brought
        fun busy() = new?.book?.id == old?.book?.id && turn < 1f && change > Change.Beside
        if (old != null && new != old && !ours && (held || waits && new == given || busy())) {
            // What a finger holds stays under it, and one change is brought to its end before the next begins. News of the same books are told at once; other
            // books, and another order of them, have to wait.
            given = new
            waits = true
            if (new?.book?.id == old.book.id) renew(Sky(new.book, new.map, freshest(old.before, new.before), freshest(old.after, new.after)))
            return false
        }
        given = new
        waits = false
        if (new == old) return false
        val other = new?.book?.id != old?.book?.id
        val beside = new?.before?.id != old?.before?.id || new?.after?.id != old?.after?.id
        if (!other && !beside && new != null) {
            renew(new)
            return false
        }
        if (other) {
            val seen = light
            val fading = lightOfLast
            bareLight = lightOfEmpty
            if (seen >= fading) {
                last = old
                lastLight = seen
                lastSpot = state.spot
            } else lastLight = fading
            if (state.spotOf != new?.book?.id) state.spot = null
            state.spotOf = new?.book?.id
        }
        change = when {
            !other -> Change.Beside
            new == null -> Change.Gone
            old != null -> Change.Book
            bare -> Change.First
            // What was there from the first moment on does not come; it comes up with the light.
            state.dawn < 1f -> Change.None
            else -> Change.Back
        }
        turn = when (change) { Change.None -> 1f; Change.Back -> COMES; else -> 0f }
        sky = new
        if (new == null) riders = riders.filter { it.part != Part.Leaves }.map { it.copy(part = Part.Leaves) }
        else if (old == null) riders = ridersOf(new).map { if (first) it.copy(part = Part.Comes) else it }
        else {
            val seating = reseated(riders, new, ours)
            riders = seating.riders
            origin += seating.moved
            if (seating.moved != 0) arriving = true
        }
        if (other) {
            if (!ours) {
                at = origin.toFloat()
                goal = at
                hand = 0
                broken = true
            }
            brought = null
        }
        return true
    }

    private fun freshest(old: Book?, new: Book?): Book? = if (new?.id == old?.id) new else old

    /** The same books in the same places; only something about them has changed. */
    private fun renew(new: Sky) {
        if (new == sky) return
        // An older version had read the book, and now its chapters are other ones: the lamp was taken to a place that nobody knows any more.
        if (sky?.map?.let { old -> new.map?.let { it.chapters.size != old.chapters.size } } == true) state.spot = null
        sky = new
        val seats = ridersOf(new)
        riders = riders.map { rider -> seats.firstOrNull { it.book.id == rider.book.id && it.seat == rider.seat }?.copy(part = rider.part) ?: rider }
    }

    /** What [accept] has prepared begins to move. */
    fun start(scope: CoroutineScope, look: Look) {
        turning?.cancel()
        if (broken || look.still) riding?.cancel()
        broken = false
        if (look.still) {
            turn = 1f
            at = origin.toFloat()
            rest(look)
            return
        }
        if (turn < 1f) turning = scope.launch {
            animate(turn, 1f, animationSpec = tween(if (arriving) RIDE_MILLIS else TURN_MILLIS, easing = LinearEasing)) { value, _ -> turn = value }
            restIfDone(look)
            if (!held && riding?.isActive != true) catchUp(scope, look)
        }
        // The ride goes on by itself when it leads to where the open book is now.
        if (!held && (goal != origin.toFloat() || at != goal && riding?.isActive != true)) ride(origin.toFloat(), scope, look)
    }

    /** What waited for the finger, for the covers to be at home again or for the last change to end is shown now. */
    private fun catchUp(scope: CoroutineScope, look: Look) {
        if (!waits) return
        waits = false
        if (accept(given)) start(scope, look)
    }

    /** First the old goes and then the new comes, or two things would be read at once. */
    private val goes: Float get() = (1f - turn / GOES).coerceAtLeast(0f)
    private val comes: Float get() = Out.transform(((turn - COMES) / (1f - COMES)).coerceIn(0f, 1f))

    /** How much is seen of the words about the open book, and of those about the one before it. */
    val light: Float get() = minOf(if (change == Change.None || change == Change.Beside) 1f else comes, if (arriving) 1f else (1f - abs(pull) * 1.6f).coerceAtLeast(0f))
    val lightOfLast: Float get() = if (last == null) 0f else lastLight * goes
    /** The same for the words beside the neighbours: they come when the covers have arrived. */
    val besides: Float get() = minOf(((turn - 0.6f) / 0.4f).coerceIn(0f, 1f), if (arriving) 1f else (1f - abs(pull) * 2.5f).coerceAtLeast(0f))
    val besidesOfLast: Float get() = if (last == null) 0f else lastLight * (1f - turn * 4f).coerceAtLeast(0f)
    /** And of what an empty sky says. */
    val lightOfEmpty: Float get() = when (change) { Change.First -> bareLight * goes; Change.Gone -> comes; else -> 1f }
    /** The buttons are the same for every sky and only change their words. Nothing was there only when the app has just been started again. */
    val lightOfButtons: Float get() = if (change == Change.Back) comes else 1f

    /** What two skies have in common goes over from one to the other: 0 to 1 for something that is there or is not. */
    fun blend(of: (Sky?) -> Float): Float = if (last == null && !first) of(sky) else between(of(last), of(sky), soft(turn, 0.1f, 0.7f))

    /** The riders from the lowest to the highest: who leaves is under all others, the open book over its neighbours, and what a finger pulls over everything. */
    fun ordered(): List<Rider> = riders.sortedBy { if (it.part == Part.Leaves) 0 else if (it.seat == 0) 2 else if (it.seat == hand) 3 else 1 }

    /** A finger takes hold of the round, `side` when it took a neighbour by its cover. In full flight it is caught where it is. */
    fun take(side: Int) {
        riding?.cancel()
        held = true
        if (pull == 0f) hand = side
        base = at
        speed = 0f
        counted = 0f
    }

    /** The finger has gone so far since then, in ways from one seat to the next. */
    fun drag(by: Float, look: Look) {
        counted = by
        if (!look.still) {
            at = origin + held(base + by - origin, sky?.before != null, sky?.after != null)
            lean(look)
        }
    }

    /**
     * The finger lets go with this speed, in ways a second. Gives the book that has to be lifted now. `broken`: the finger was not lifted, something
     * else took it away; then everything goes back.
     */
    fun letGo(speed: Float, scope: CoroutineScope, look: Look, broken: Boolean = false): Book? {
        held = false
        val sky = sky ?: return null
        val to = if (broken) 0 else sentTo(if (look.still) counted else pull, counted, speed, sky.before != null, sky.after != null, arriving)
        // The book that was in the hand is the one that is meant, whatever stands at its place on the shelf by now; and one that has gone meanwhile nobody can lift.
        val book = (if (to < 0) sky.before else if (to > 0) sky.after else null)?.takeIf { !waits || isThere(it.id) }
        this.speed = speed
        if (look.still) {
            if (book == null) catchUp(scope, look) else wait(scope, look)
        } else ride((origin + if (book == null) 0 else to).toFloat(), scope, look)
        // Asked for once already it is on its way.
        if (book == null || book.id == brought) return null
        brought = book.id
        // Another device has opened the same one: its sky is there already.
        if (waits && given?.book?.id == book.id) {
            catchUp(scope, look)
            return null
        }
        return book
    }

    private fun isThere(id: String): Boolean = given?.run { book.id == id || before?.id == id || after?.id == id } == true || state.find(id) != null

    /** A tap on a neighbour. Gives the book that has to be lifted now. */
    fun send(side: Int, scope: CoroutineScope, look: Look): Book? {
        val book = (if (side < 0) sky?.before else sky?.after)?.takeIf { it.id != brought } ?: return null
        brought = book.id
        speed = 0f
        if (look.still) wait(scope, look) else ride((origin + side).toFloat(), scope, look, tween(RIDE_MILLIS, easing = Both))
        return book
    }

    /** Where nothing rides a book that does not come is forgotten, too. */
    private fun wait(scope: CoroutineScope, look: Look) {
        riding?.cancel()
        riding = scope.launch {
            delay(PATIENCE)
            brought = null
            catchUp(scope, look)
        }
    }

    private fun ride(to: Float, scope: CoroutineScope, look: Look, spec: AnimationSpec<Float> = spring(Spring.DampingRatioNoBouncy, 260f, 0.0005f)) {
        riding?.cancel()
        goal = to
        riding = scope.launch {
            val from = at
            // On an endless row a sky that comes meanwhile changes only who sits where: the ride goes on.
            animate(from, to, speed, spec) { value, now ->
                at = if (from < to) value.coerceAtMost(to) else value.coerceAtLeast(to)
                speed = now
                lean(look)
            }
            at = to
            restIfDone(look)
            if (to == origin.toFloat()) {
                catchUp(scope, look)
                return@launch
            }
            delay(PATIENCE)
            if (goal != origin.toFloat()) {
                brought = null
                ride(origin.toFloat(), scope, look)
            }
        }
    }

    /** The ride and the change of the words end one after the other; also a book that waited in the middle for its sky has arrived now. */
    private fun restIfDone(look: Look) {
        // A ride that has only just set off still stands at its beginning: then nothing rests.
        if (!held && turn >= 1f && at == origin.toFloat() && goal == at) rest(look)
    }

    /** Everything is in its place. */
    private fun rest(look: Look) {
        settled()
        lean(look)
    }

    /** What was on its way when the page went away is there when it comes back. */
    fun settle() {
        settled()
        waits = false
    }

    private fun settled() {
        at = origin.toFloat()
        goal = at
        turn = 1f
        change = Change.None
        riders = settled(riders)
        last = null
        brought = null
        arriving = false
        held = false
        hand = 0
        speed = 0f
    }

    /** The light of the neighbour that comes nearer. */
    private fun lean(look: Look) {
        // The new sky is there: the light stays as it is until it goes over to the new one by itself.
        if (arriving && leans && leaning?.second === look.goal) return
        val pull = pull
        val to = if (arriving || !state.follows || look.goal.eink) null else if (pull < 0f) sky?.before else if (pull > 0f) sky?.after else null
        if (to == null) {
            if (leans) look.lean(null)
            leans = false
            return
        }
        leans = true
        val goal = look.goal
        val kept = leaning?.takeIf { it.first == to.id && it.second === goal } ?: Triple(to.id, goal, leaned(goal, tints?.of(to.id)?.palette ?: 0)).also { leaning = it }
        look.lean(kept.third, abs(pull))
    }

    private companion object {
        /** By this part of a change the old words have gone, and from this part on the new ones come. */
        const val GOES = 0.33f
        const val COMES = 0.3f
    }
}

/** The colours the program would have with another book open: at night or by day as now, on a black ground if there is one now. */
internal fun leaned(now: Night, palette: Int): Night = when {
    now.eink -> now
    now.dark -> if (now.room == Color.Black) Night.dark(palette, black = true) else Night.ofBook(palette)
    else -> Night.light(palette)
}
