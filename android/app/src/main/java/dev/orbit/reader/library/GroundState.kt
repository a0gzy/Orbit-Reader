package dev.orbit.reader.library

import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Rect
import dev.orbit.reader.look.Both
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.PULL_MILLIS
import dev.orbit.reader.look.TURN_MILLIS
import dev.orbit.reader.look.Tint
import dev.orbit.reader.look.Weighty
import dev.orbit.reader.look.between
import kotlin.math.abs
import kotlin.math.hypot
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** So far a finger goes to pull a book out completely; after this part of it the book comes by itself. Still higher it leaves the shelf and goes along. */
internal const val PULL_REACH = 84f
private const val COMES = 0.33f
internal const val PULL_OFF = 122f

/** When a book leaves the shelf the finger is that much ahead of it. On the next piece of the way it catches up, and then hangs under the finger. */
private const val CATCH_UP = 110f

/** Led down so far from where it came off, a book is back on the shelf. */
private const val PUT_BACK = 24f

/** How far a book rises under a finger. */
private const val TOUCHED = 7f

/** So far to both sides of its middle the light that falls to the place of the open book reaches the others. */
private const val REACHES = 190f

/** What the shelf is laid out from, as the screen says it. */
internal class Scenery(
    val frame: Frame, val shelf: Shelf, val open: String?, val spines: Map<SpineKey, Spine>, val pull: PullOut, val whole: String,
    val nameWidth: (String) -> Float, val noteWidth: (String) -> Float, val aside: (String) -> Float = { 0f },
)

/** What a finger wants that holds a book: this one out of the shelf, or none. `reached`: how far it went, `from`: where its way goes on after news. */
private class Lead(val out: BookKey?) {
    var reached = 0f
    var from = 0f
}

/** How far a book has risen under a finger. */
@Stable
internal class RowTouch {
    var at by mutableFloatStateOf(0f)
    var job: Job? = null

    /** Down at once. The drawing of the book holds on to this one: it must not be thrown away while it is raised, or the book would stay lit. */
    fun rest() {
        job?.cancel()
        job = null
        at = 0f
    }
}

/** A book that a finger carries over the shelf, or that goes back from there. In dp of the window. */
@Stable
class Carried internal constructor(
    val key: BookKey, val book: Book, x: Float, y: Float, internal val gripX: Float, internal val gripY: Float, internal val from: Float,
    /** How far over the floor it stood. */
    private val lift: Float,
) {
    /** The finger. */
    internal var x by mutableFloatStateOf(x)
    internal var y by mutableFloatStateOf(y)
    /** It was let go too low and goes back: how much of that way is done. */
    internal var back by mutableFloatStateOf(0f)
    internal var returns by mutableStateOf(false)
    /** The middle of the book. Led down again it stops at the floor, wherever the finger goes. */
    internal val hangsX: Float get() = x + gripX * ahead
    internal val hangsY: Float get() = minOf(y, from + lift) + gripY * ahead
    private val ahead: Float get() = 1f - ((from - y) / CATCH_UP).coerceIn(0f, 1f)
}

/**
 * What the shelf remembers: where it stands, which book is pulled out, where every book is in this moment. Make one above the pages of the
 * app, so that it stands where it was left, and give it to everything that shows books. All places are in dp of the window.
 */
@Stable
class ShelfState internal constructor(at: Float, pulled: BookKey?, /** Where the grid stood when it was left; below 0 it begins at the open book. */ internal var gridFrom: Float) {
    constructor() : this(-1f, null, -1f)

    /** Whether a book is in the air: its place on the shelf stays empty meanwhile. Whoever lets books fly says it, see [Flights]. */
    var inTheAir: (String) -> Boolean by mutableStateOf({ false })

    /** Asked when a book is pulled out: true for the first time ever, then a word says how it goes on. */
    var tellOnce: () -> Boolean = { false }

    /** The book that is pulled out. */
    var pulled by mutableStateOf(pulled)
        private set

    /** The book that a finger carries; draw it over everything else with [CarriedBook]. */
    var carried by mutableStateOf<Carried?>(null)
        private set

    internal var scene by mutableStateOf<Scenery?>(null)
        private set
    internal var row by mutableStateOf(BookRow.Empty)
        private set
    /** How far everything is on its way to where it belongs, and how far a finger has led it from there. */
    internal var share by mutableFloatStateOf(1f)
        private set
    internal var hand by mutableFloatStateOf(0f)
        private set
    internal val roll = RowRoll()
    /** The first moment: books come up one after the other, from under the lamp to both sides. */
    internal var dawn by mutableFloatStateOf(0f)
        private set
    /** Books under a finger rise a little, and sink again. Every one has a value of its own: the others need not be drawn anew. */
    private val touches = HashMap<BookKey, RowTouch>()
    internal fun touchOf(key: BookKey): RowTouch = touches.getOrPut(key) { RowTouch() }
    /** A long press: the menu of this book, beside this place in the window (pixels). */
    internal var menu by mutableStateOf<Pair<Book, Rect>?>(null)
        private set
    private var menuOf: BookKey? = null
    /** How far the shelf is spread out into the grid of covers: 0 the shelf, 1 the grid. The ground of the sky rises with this very number. Ask for it while drawing. */
    var spread by mutableFloatStateOf(0f)
        internal set
    internal var cards: GridPlaces? by mutableStateOf(null)
    /** How far the ground is raised over a keyboard. */
    internal var raised: () -> Float by mutableStateOf({ 0f })
    /** Where the buttons of the flap lie that is out. */
    internal val flaps = HashMap<BookKey, FlapPlaces>()
    /** Minutes that books take this reader, as far as somebody asked for them. */
    internal val minutes = mutableStateMapOf<String, Int>()
    /** The small planet that goes round while a file is on its way. */
    internal var turn by mutableFloatStateOf(0f)

    private val arts = HashMap<String, SpineArt>()
    private var kept = at
    /** There were books already: from now on they move instead of standing there. */
    private var shown = false
    private var moving: Job? = null
    private var lead: Lead? = null
    internal var scope: CoroutineScope? = null
    internal var still = false

    // ------------------------------------------------------------------------------------------------ the row

    /** All books that were ever shown here: a spine does not change its shape because a search hides its neighbours. */
    private val met = LinkedHashMap<String, SpineKey>()
    private var form: SpineForm? = null
    private var spines: Map<SpineKey, Spine> = emptyMap()

    internal fun spinesFor(shelf: Shelf, frame: Frame, pull: PullOut, pens: SpinePens): Map<SpineKey, Spine> {
        var fresh = false
        for (book in shelf.books) book.spineKey.let { if (met.put(book.id, it) != it) fresh = true }
        val all = met.values.toList()
        val now = SpineForm(frame.tall, if (fresh || form?.tall != frame.tall) spareWidth(all, frame.tall, room(frame), frame.tall / 1.5f + pull.flap) else form?.wide ?: 1f)
        if (fresh || now != form) {
            spines = spinesOf(all, now, pens.letters)
            form = now
        }
        return spines
    }

    /** The page is left: what was on its way is there when somebody comes back, nothing hangs in the air. */
    internal fun leave(from: CoroutineScope) {
        if (scope !== from) return
        scope = null
        moving?.cancel()
        if (lead != null) {
            lead = null
            arrange(null, led = true)
        }
        share = 1f
        hand = 0f
        carried = null
        menu = null
        menuOf = null
        touches.clear()
        roll.rest()
        if (dawn > 0f) dawn = 1f
    }

    internal fun art(book: Book, spine: Spine, tint: Tint, pens: SpinePens): SpineArt {
        val known = arts[book.id]
        if (known != null && known.book == book && known.spine == spine && known.tint == tint && known.pens === pens) return known
        return SpineArt(book, spine, tint, pens).also { new ->
            // A book that was read a little further has the same pictures.
            if (known != null && known.book.coverPath == book.coverPath) {
                new.cover = known.cover
                if (known.spine.wide == spine.wide && known.spine.strip == spine.strip && known.tint.measure == tint.measure) new.strip = known.strip
            }
            arts[book.id] = new
        }
    }

    /** The left edge of the first book when the row stands at its beginning, and the width between the margins. */
    internal fun origin(frame: Frame): Float = frame.shelf.left + marginOf(frame, left = true)
    internal fun room(frame: Frame): Float = frame.shelf.width - marginOf(frame, left = true) - marginOf(frame, left = false)

    /** Books came, went, or were read: everything goes to its new place in one movement. */
    internal fun show(new: Scenery) {
        val before = scene
        scene = new
        val first = !shown
        // Another window has another shelf: there everything stands in its place already.
        val resized = before != null && (before.frame != new.frame)
        // Before the first books are here nobody knows which one is open: what was pulled out when the app was left stays so.
        val turns = shown && before?.open != new.open
        if (turns || new.shelf.known && pulled != null && (pulled?.book == new.open || new.shelf.books.none { it.id == pulled?.book })) pulled = null
        arrange(if (first || resized) null else if (turns) TURN_MILLIS else PULL_MILLIS)
        if (first) {
            if (kept >= 0f) roll.at = kept.coerceIn(0f, roll.most) else reveal(new.open, middle = true, millis = null)
            if (row.slots.isNotEmpty()) {
                shown = true
                kept = -1f
            }
            if (row.slots.isNotEmpty() || new.shelf.bare) rise()
        } else if (turns) reveal(new.open, millis = TURN_MILLIS)
        else if (resized) reveal(pulled?.book ?: new.open, millis = null)
    }

    private fun rise() {
        if (dawn > 0f) return
        if (still) dawn = 1f
        else scope?.launch { animate(0f, 1f, animationSpec = tween(1000, easing = LinearEasing)) { value, _ -> dawn = value } }
    }

    /** The shelf with this book out of it. */
    private fun with(out: BookKey?, now: Scenery): RowOf =
        RowOf(now.shelf.groups, { now.spines.getValue(it.spineKey) }, now.open, out, now.pull, room(now.frame), now.whole, now.nameWidth, now.noteWidth, now.aside)

    /** Everything goes from where it is in this moment to where it belongs. `led`: a finger has led it away from there, so it has to go in any case. */
    private fun arrange(millis: Int?, curve: Easing = Weighty, led: Boolean = false) {
        val now = scene ?: return
        fun laid(shift: Float) = rowOf(with(pulled, now), row, share, shift, hand)
        var next = laid(0f)
        // When the shelf gets shorter the place in it jumps; the books shall not.
        val jump = roll.resize(if (next.scrolls) next.wide - room(now.frame) else 0f)
        if (jump != 0f) next = laid(jump)
        if (!led && next.standsAs(row)) return
        // News came while a finger holds a book: its way goes on from here.
        lead?.let { finger ->
            next = next.ledTo(rowOf(with(finger.out, now)), finger.reached)
            finger.from = finger.reached
        }
        row = next
        hand = 0f
        share = 0f
        run(if (still) null else millis, curve)
    }

    /** What is left of the way, in this time. */
    private fun run(millis: Int?, curve: Easing = Weighty) {
        moving?.cancel()
        val on = scope
        if (millis == null || on == null) share = 1f
        else moving = on.launch { animate(share, 1f, animationSpec = tween(millis, easing = curve)) { value, _ -> share = value } }
    }

    /** Pulls a book out of the shelf, or puts the one that is out back. */
    fun pull(key: BookKey?) {
        val now = scene ?: return
        if (key != null && (key.book == now.open || standing(key) == null)) return
        pulled = key
        arrange(PULL_MILLIS)
        if (key != null) reveal(key.book, key.nth)
    }

    /** Brings a book of the shelf into view, with some of its neighbours. */
    fun reveal(id: String?, nth: Int = 0, middle: Boolean = false, millis: Int? = PULL_MILLIS) {
        val now = scene ?: return
        val slot = row.find(id?.let { BookKey(it, nth) }) ?: return
        val room = room(now.frame)
        val left = slot.to.x
        val right = left + slot.to.wide(slot.spine, row.pull)
        val air = minOf(52f, (room - (right - left)) / 2)
        val goal = if (middle) (left + right - room) / 2 else roll.at.coerceIn(minOf(right + air - room, left - air), maxOf(right + air - room, left - air))
        roll.glide(scope, goal, if (millis == null || still) null else tween(millis, easing = Weighty))
    }

    /** Another order or other groups: the shelf is seen from its beginning. */
    fun toStart() {
        roll.glide(scope, 0f, if (still) null else tween(PULL_MILLIS, easing = Out))
        cards?.toStart?.invoke()
    }

    /** Brings the open book, or the place it left, into the middle of the view. */
    fun toOpen() {
        val id = scene?.open ?: return
        reveal(id, middle = true)
        cards?.toBook?.invoke(id)
    }

    // ------------------------------------------------------------------------------------------------ places

    /** A book that belongs to the row; one that was taken away stays in it until it has faded. */
    private fun standing(key: BookKey): RowSlot? = row.find(key)?.takeIf { it.at >= 0 }

    /** Where a book is in this moment. Ask for it while drawing. */
    internal fun stand(slot: RowSlot): RowStand = slot.now(share, hand)

    internal fun left(slot: RowSlot, frame: Frame, stand: RowStand = stand(slot)): Float = origin(frame) + stand.x - roll.at

    /** How high a book stands over the floor. */
    internal fun over(slot: RowSlot, stand: RowStand): Float = row.pull.lift * stand.out + TOUCHED * touchOf(slot.key).at * (1f - stand.out)

    /** The middle of the place that the open book left, where its light falls; null when it has none on the shelf or that is out of sight. */
    val beam: Float?
        get() {
            val now = scene ?: return null
            val slot = row.find(now.open ?: return null)?.takeIf { it.at >= 0 } ?: return null
            val x = left(slot, now.frame) + ROW_EMPTY / 2
            return x.takeIf { it > now.frame.shelf.left - 20f && it < now.frame.shelf.right + 20f }
        }

    /** How much of the light of the open book falls on this place. */
    internal fun caught(x: Float): Float {
        val middle = beam ?: return 0f
        val far = (abs(x - middle) / REACHES).coerceAtMost(1f)
        return (1f - far * far).let { it * it }
    }

    /** How far a book has come up at the first moment. */
    internal fun risen(x: Float, frame: Frame): Float {
        if (dawn >= 1f) return 1f
        val far = (abs(x - frame.x) / frame.width).coerceAtMost(0.6f)
        return Out.transform(((dawn - 0.2f - 0.55f * far) / 0.45f).coerceIn(0f, 1f))
    }

    private fun seatOf(slot: RowSlot, frame: Frame): Seat {
        val stand = stand(slot)
        val grown = between(1f, row.pull.grown(slot.spine), stand.out)
        val high = slot.spine.high * grown
        val back = slot.spine.wide * grown
        val front = slot.spine.cover * grown * stand.out
        val left = left(slot, frame, stand)
        val light = maxOf(stand.out, touchOf(slot.key).at, 0.6f * caught(left + back / 2))
        return Seat(left + (back + front) / 2, frame.floor - high / 2 - over(slot, stand), high, back, front, row.pull.flap * stand.out, 1f - light)
    }

    /** Where a book stands on the shelf while the grid opens or closes. */
    internal fun onShelf(key: BookKey): Seat? {
        val now = scene ?: return null
        val slot = standing(key) ?: return null
        return seatOf(slot, now.frame).takeIf { slot.to.gap == 0f }
    }

    /** Opens or closes the grid. `quick`: whoever comes to the page finds it as it was left. */
    internal suspend fun spreadOut(on: Boolean, quick: Boolean) {
        if (on && pulled != null) pull(null)
        val goal = if (on) 1f else 0f
        if (still || quick) spread = goal
        else animate(spread, goal, animationSpec = tween(TURN_MILLIS, easing = Both)) { value, _ -> spread = value }
    }

    /**
     * Where a book is now: in the hand, in the grid, or on the shelf, also when that place is out of sight; null when it is on none of them.
     * Of the open book it is the place where it would stand. Ask for it while drawing: everything may be on its way.
     */
    fun seat(id: String): Seat? {
        val now = scene ?: return null
        if (spread >= 1f) cards?.seat(id)?.let { return it }
        val seat = carried?.takeIf { it.book.id == id }?.let { seatOf(it, now.frame) }
            ?: (pulled?.takeIf { it.book == id }?.let(row::find) ?: row.find(id)?.takeIf { it.at >= 0 })?.let { seatOf(it, now.frame) } ?: return null
        val up = raised()
        return if (up > 0f) seat.copy(y = seat.y - up) else seat
    }

    /** Where the cover of a book is seen now, in the grid or beside its spine: from there it can fly to the page. Null when only its spine is seen. */
    fun cover(id: String): Box? {
        val seat = seat(id) ?: return null
        val frame = scene?.frame ?: return null
        if (seat.front < seat.high * 0.4f || seat.x < frame.shelf.left - 40f || seat.x > frame.width + 40f) return null
        return Box(seat.left + seat.back, seat.top, seat.left + seat.back + seat.front, seat.top + seat.high)
    }

    /**
     * How much of a book that is out stands before this place of the window, in dp, with a little air around it: 0 to 1. On a phone it reaches over the
     * horizon, and what the sky has there would only look out behind it. Ask for it while drawing.
     */
    fun standsBefore(x: Float, y: Float): Float {
        val frame = scene?.frame ?: return 0f
        if (spread > 0f) return 0f
        var most = 0f
        for (slot in row.slots) if (slot.to.out > 0f || slot.from.out > 0f || (slot.lead?.out ?: 0f) > 0f) {
            val stand = stand(slot)
            if (stand.out <= most || inTheAir(slot.key.book) || carried?.key == slot.key) continue
            val left = left(slot, frame, stand)
            val top = frame.floor - slot.spine.high * between(1f, row.pull.grown(slot.spine), stand.out) - over(slot, stand)
            if (x > left - 6f && x < left + stand.wide(slot.spine, row.pull) + 6f && y > top - 2f) most = stand.out
        }
        return most
    }

    /** What is needed to draw a book in the air; null when it was never on the shelf. */
    internal fun volume(id: String): SpineArt? = arts[id]

    // ------------------------------------------------------------------------------------------------ the hand

    internal fun hit(x: Float, y: Float): RowSlot? {
        val now = scene ?: return null
        fun on(slot: RowSlot): Boolean {
            val stand = stand(slot)
            val left = left(slot, now.frame, stand)
            val high = slot.spine.high * between(1f, row.pull.grown(slot.spine), stand.out) + over(slot, stand)
            return x >= left - ROW_GAP / 2 && x < left + stand.wide(slot.spine, row.pull) + ROW_GAP / 2 && y > now.frame.floor - high - 8f && y < now.frame.floor + SIGNS
        }
        return row.find(pulled)?.takeIf(::on) ?: row.slots.firstOrNull { it.at >= 0 && on(it) }
    }

    /** Whether a finger at this place is on a button of the flap of this book. `density`: pixels a dp. */
    internal fun onButton(slot: RowSlot, x: Float, y: Float, density: Float): Boolean {
        val frame = scene?.frame ?: return false
        val stand = stand(slot)
        if (stand.out < 0.9f) return false
        val seat = seatOf(slot, frame)
        val left = seat.left + seat.wide + SPINE_HINGE * stand.out
        return flaps[slot.key]?.buttonAt((x - left) * density, (y - seat.top) * density) == true
    }

    /** A finger rests on a book, or left it. */
    internal fun touch(key: BookKey, on: Boolean) {
        val one = touchOf(key)
        if (still || !on && one.at == 0f && one.job == null) return
        one.job?.cancel()
        one.job = scope?.launch {
            animate(one.at, if (on) 1f else 0f, animationSpec = tween(170, easing = Out)) { value, _ -> one.at = value }
            one.job = null
        }
    }

    /** The book whose menu is open stays raised: one sees what the menu is about. */
    internal fun openMenu(book: Book, at: Rect, key: BookKey? = null) {
        menuOf = key
        menu = book to at
    }

    internal fun closeMenu() {
        menu = null
        menuOf?.let { touch(it, false) }
        menuOf = null
    }

    /** The finger begins to pull a book out (`out`) or to push it back. What is still on its way goes on: the finger only leads it elsewhere from there. */
    internal fun take(key: BookKey, out: Boolean) {
        val now = scene ?: return
        if (standing(key) == null) return
        val finger = Lead(key.takeIf { out })
        lead = finger
        hand = 0f
        row = row.ledTo(rowOf(with(finger.out, now)))
    }

    /** The finger went so much of the way, 0 to 1. */
    internal fun hold(way: Float) {
        val finger = lead ?: return
        finger.reached = way.coerceIn(0f, 1f)
        // On e-ink nothing is seen half-way: it comes at once as soon as letting go would bring it.
        if (still) hand = if (finger.reached >= COMES) 1f else 0f
        else hand = if (finger.from >= 0.98f) 1f else ((finger.reached - finger.from) / (1f - finger.from)).coerceIn(0f, 1f)
    }

    /** The finger lets go: what it began goes on, or back. */
    internal fun release(key: BookKey, out: Boolean) {
        val finger = lead ?: return
        lead = null
        val done = finger.reached >= COMES
        pulled = key.takeIf { done == out && standing(it) != null }
        arrange(PULL_MILLIS, if (done) Out else Weighty, led = true)
        pulled?.let { reveal(it.book, it.nth) }
    }

    /** The book leaves the shelf and goes where the finger goes. */
    internal fun carry(key: BookKey, x: Float, y: Float) {
        val now = scene ?: return
        val slot = standing(key) ?: return
        val seat = seatOf(slot, now.frame)
        lead = null
        touches[key]?.rest()
        carried = Carried(key, slot.book, x, y, seat.x - x, seat.y - y, y, row.pull.lift)
        // The others close up behind it; a place as wide as its spine stays free.
        pulled = null
        arrange(PULL_MILLIS, led = true)
    }

    internal fun carryTo(x: Float, y: Float) {
        carried?.let { it.x = x; it.y = y }
    }

    /** Let go: high enough it shall become the light, otherwise it goes back to where it was. True for the first. */
    internal fun drop(): Boolean {
        val one = carried ?: return false
        val now = scene ?: return false
        val seat = seatOf(one, now.frame)
        if (near(one) > 0.15f || overTheShelf(one, seat, now.frame)) return true
        sendBack(one)
        return false
    }

    /**
     * High enough for the sky. On a phone that lies that is beside the shelf, and over the shelf there is hardly any room: there it is enough to
     * let go where the book came off, and whoever wants to put it back leads it down again.
     */
    private fun overTheShelf(one: Carried, seat: Seat, frame: Frame): Boolean =
        if (frame.scene == Scene.Low) one.y < one.from + PUT_BACK || one.x < frame.beside(one.y)
        else seat.y < frame.horizon.y(seat.x) - 44f

    internal fun sendBack(one: Carried) {
        one.returns = true
        if (still || scope == null) carried = null
        else scope?.launch {
            animate(0f, 1f, animationSpec = tween(PULL_MILLIS, easing = Out)) { value, _ -> one.back = value }
            if (carried === one) carried = null
        }
    }

    /** The finger is gone, however that came: the grid may have opened under it. What it held goes home, and nothing stays raised. */
    internal fun letGo(key: BookKey) {
        lead?.let { release(key, it.out != null) }
        carried?.let { if (it.key == key && !it.returns) sendBack(it) }
        if (menuOf != key) touch(key, false)
    }

    /** It is in the hands of whoever lets books fly. */
    internal fun handOver() {
        carried = null
    }

    /** How near the carried book is to the lamp, 0 to 1: so much of its light is on already. */
    fun near(one: Carried): Float {
        val frame = scene?.frame ?: return 0f
        val whole = hypot(frame.shelf.x.coerceIn(frame.x, maxOf(frame.x, frame.shelf.x)) - frame.x, frame.floor - frame.tall / 2 - frame.y) * 0.82f
        val far = hypot(one.hangsX - frame.x, one.hangsY - frame.y)
        return (1f - ((far - frame.r * 0.35f) / (whole - frame.r * 0.35f).coerceAtLeast(1f)).coerceIn(0f, 1f)) * (1f - one.back)
    }

    /** The nearer it comes to the lamp the more its cover turns to the front. */
    private fun seatOf(one: Carried, frame: Frame): Seat {
        val spine = row.find(one.key)?.spine ?: arts[one.book.id]?.spine ?: return frame.inTheSky()
        val grown = row.pull.grown(spine)
        val x = one.hangsX
        val y = one.hangsY
        val out = Seat(x, y, spine.high * grown, spine.wide * grown, spine.cover * grown)
        val sky = frame.inTheSky().copy(x = x, y = y)
        val held = turned(out, sky, near(one)).copy(flap = row.pull.flap * (1f - (one.from - one.y) / 46f).coerceIn(0f, 1f))
        if (!one.returns) return held
        val slot = row.find(one.key) ?: return held
        val home = seatOf(slot, frame)
        fun way(a: Float, b: Float) = between(a, b, one.back)
        return Seat(
            way(held.x, home.x), way(held.y, home.y), way(held.high, home.high),
            way(held.back, home.back), way(held.front, home.front), way(held.flap, home.flap), way(held.dim, home.dim),
        )
    }

    companion object {
        /** Where the shelf stood and what was pulled out, over the end of the process. */
        val Saver: Saver<ShelfState, Any> = listSaver(
            save = { listOf(it.roll.at, it.pulled?.book, it.pulled?.nth ?: 0, it.cards?.at?.invoke() ?: it.gridFrom) },
            restore = { ShelfState(it[0] as Float, (it[1] as String?)?.let { id -> BookKey(id, it[2] as Int) }, it[3] as Float) },
        )
    }
}

/** Margins of the row: it goes on under them to the edges of the window. */
internal fun marginOf(frame: Frame, left: Boolean): Float {
    val low = frame.scene == Scene.Low
    return (if (low) 18f else frame.side) + if (left) (if (low) 0f else frame.edges.left) else frame.edges.right
}

/** Where every cover lies in the grid. */
internal class GridPlaces(val seat: (String) -> Seat?, val at: () -> Float, val toStart: () -> Unit, val toBook: (String) -> Unit)
