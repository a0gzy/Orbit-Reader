package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.look.between
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.round

// Where every book stands on the shelf, and the way there: whenever something changes, all books go from where they are to where they
// belong in one movement. Plain numbers in dp, counted from the beginning of the shelf; without Android.

/** A book in the row. With three tags it stands in three groups: the second number tells them apart. */
@Immutable
data class BookKey(val book: String, val nth: Int = 0)

/** Between two books of a group; the place that the open book left; the hinge between a spine and its cover. */
internal const val ROW_GAP = 3f
internal const val ROW_EMPTY = 38f
internal const val SPINE_HINGE = 1.5f
/** Room before and after a book that is pulled out, and after the last one of a group. */
private const val BEFORE = 8f
private const val AFTER = 12f
private const val AT_END = 6f
/** Between two groups: when they do not fit and scroll, and at most when they do. Then all of them stand together in the middle. */
private const val APART = 22f
private const val FAR = 110f
/** A group tells how many books it has from this number on. */
private const val COUNTED = 5
/** So long may a name be over a short group before it is cut off. */
private const val LONGEST = 190f

/** How a book that is pulled out is seen: a little larger than the others where these are small, over the floor, with the flap of its jacket. */
@Immutable
data class PullOut(
    /** At least so high, so that its words have room. */ val least: Float, val flap: Float, /** So high over the floor. */ val lift: Float,
    /** Not higher than this, or it would reach into the hours of the day. */ val most: Float = Float.MAX_VALUE,
    /** Its spine and its cover together are not wider than this. */ val both: Float = Float.MAX_VALUE,
) {
    fun grown(spine: Spine): Float = minOf(spine.high.coerceIn(least, maxOf(least, most)) / spine.high, both / (spine.wide + spine.cover)).coerceIn(0.8f, 1.4f)
    fun wide(spine: Spine): Float = (spine.wide + spine.cover) * grown(spine) + SPINE_HINGE + flap
}

/** A book at one moment. */
@Immutable
data class RowStand(
    val x: Float,
    /** How far it is pulled out: 0 a spine among others, 1 the whole cover beside it. */
    val out: Float = 0f,
    /** 1 for the place that the open book left. */
    val gap: Float = 0f,
    /** 0 for a book that is not shown any more, or not yet. */
    val here: Float = 1f,
) {
    fun mix(to: RowStand, share: Float) = RowStand(between(x, to.x, share), between(out, to.out, share), between(gap, to.gap, share), between(here, to.here, share))
    /** The width that it takes now. */
    fun wide(spine: Spine, pull: PullOut): Float = between(between(spine.wide, ROW_EMPTY, gap), pull.wide(spine), out)
}

@Immutable
class RowSlot(
    val key: BookKey, val book: Book, val spine: Spine, /** Its place in the row of books; -1 for one that is going away. */ val at: Int,
    val from: RowStand, val to: RowStand,
    /** Where a finger leads it; null when nobody does. The row goes on its own way meanwhile. */ val lead: RowStand? = null,
) {
    /** `share`: how far the row is on its way, `hand`: how far the finger has led it from there. */
    fun now(share: Float, hand: Float = 0f): RowStand {
        val own = if (share >= 1f) to else from.mix(to, share)
        return if (lead == null || hand <= 0f) own else own.mix(lead, hand)
    }
}

/** Left edge, width and presence of a name. */
@Immutable
data class RowReach(val x: Float, val wide: Float, val here: Float) {
    fun mix(to: RowReach, share: Float) = RowReach(between(x, to.x, share), between(wide, to.wide, share), between(here, to.here, share))
}

/** The name under a group. */
@Immutable
class RowLabel(
    val name: String, val note: String, /** A thin line goes on to the end of the group. */ val line: Boolean, /** Under it stand all books, see [ShelfName]. */ val all: Boolean,
    val from: RowReach, val to: RowReach, val lead: RowReach? = null,
) {
    fun now(share: Float, hand: Float = 0f): RowReach {
        val own = if (share >= 1f) to else from.mix(to, share)
        return if (lead == null || hand <= 0f) own else own.mix(lead, hand)
    }
}

/** What the shelf is laid out from. */
internal class RowOf(
    val groups: List<Group>, val spines: (Book) -> Spine, /** The open book leaves a gap; one book may be pulled out. */ val open: String?, val pulled: BookKey?, val pull: PullOut,
    /** The width that fits without scrolling. */ val room: Float,
    /** The name of the only group: a shelf without groups, or one where all belong to none. */ val whole: ShelfName,
    /** Width of a name and of the words beside it. */ val nameWidth: (String) -> Float, val noteWidth: (String) -> Float,
    /** Where there is no line for the names under the floor they stand turned before their books: so much room one needs there. All books together need no name then. */ val aside: Float = 0f,
)

/** The whole row as it stands or as it is on its way. */
@Immutable
class BookRow internal constructor(
    val slots: List<RowSlot>, val labels: List<RowLabel>, /** Everything, and whether it is more than fits. */ val wide: Float, val scrolls: Boolean, val pull: PullOut,
) {
    private val places = HashMap<BookKey, Int>(slots.size * 2).apply { slots.forEachIndexed { at, slot -> put(slot.key, at) } }

    fun find(key: BookKey?): RowSlot? = key?.let(places::get)?.let(slots::get)
    /** Where a book stands; one that stands there several times where it stands first. */
    fun find(id: String): RowSlot? = find(BookKey(id))

    companion object {
        val Empty = BookRow(emptyList(), emptyList(), 0f, false, PullOut(0f, 0f, 0f))
    }
}

private class RowLaid(val key: BookKey, val book: Book, val spine: Spine, val at: Int, val stand: RowStand)
private class RowBlock(val books: List<RowLaid>, val wide: Float, val name: String, val note: String, val line: Boolean, val all: Boolean)

/** "11 книг, прочитано 4": beside the name of a long group. */
internal fun groupNote(books: List<Book>): String {
    if (books.size < COUNTED) return ""
    val done = books.count { it.way == Way.Finished }
    // Where only books are shown that were read the second number says nothing new.
    return if (done == 0 || done == books.size) many("ui.count.books", books.size) else many("app.library.group.books.read", books.size, "read" to done)
}

private fun blocks(of: RowOf): List<RowBlock> {
    val seen = HashMap<String, Int>()
    var at = 0
    return of.groups.filter { it.books.isNotEmpty() }.map { group ->
        val name = groupName(group, of.groups.size, of.whole.words)
        val all = of.whole.all && isWhole(group, of.groups.size)
        val ahead = if (all) 0f else of.aside
        var x = ahead
        val books = group.books.mapIndexed { index, book ->
            val nth = seen.getOrDefault(book.id, 0)
            seen[book.id] = nth + 1
            val key = BookKey(book.id, nth)
            val last = index == group.books.lastIndex
            val spine = of.spines(book)
            val stand: RowStand
            if (book.id == of.open) {
                // The light falls into the place it left.
                stand = RowStand(x, gap = 1f)
                x += ROW_EMPTY + if (last) 0f else ROW_GAP
            } else if (key == of.pulled) {
                x += if (index == 0) 0f else BEFORE
                stand = RowStand(x, out = 1f)
                x += of.pull.wide(spine) + if (last) AT_END else AFTER
            } else {
                stand = RowStand(x)
                x += spine.wide + if (last) 0f else ROW_GAP
            }
            RowLaid(key, book, spine, at++, stand)
        }
        if (ahead > 0f) return@map RowBlock(books, x, name, "", false, all)
        val long = of.nameWidth(name)
        val note = groupNote(group.books)
        // A name is not cut off while there is a way: the next group stands a little further then.
        val wide = maxOf(x, minOf(long, LONGEST))
        val told = note.isNotEmpty() && long + of.noteWidth(note) + 20f < x
        RowBlock(books, wide, name, if (told) note else "", x - long - (if (told) of.noteWidth(note) + 10f else 0f) > 56f, all)
    }
}

/** A single group without a name of its own is the whole shelf. */
internal fun isWhole(group: Group, groups: Int): Boolean = groups == 1 && (group.rest || group.name.isEmpty())

/**
 * What stands under a group: its own name, whatever words somebody has made it of. One without a name holds the books that belong to none of the others, and
 * how the shelf is divided says what they are without.
 */
internal fun groupName(group: Group, groups: Int, whole: String): String = when {
    isWhole(group, groups) -> whole
    !group.rest && group.name.isNotEmpty() -> group.name
    // The PC calls them so.
    group.by == ShelfGroup.SERIES -> t("app.library.group.no.series")
    group.by == ShelfGroup.TAG -> t("app.library.group.no.tags")
    group.by == ShelfGroup.RATING -> t("app.library.group.no.rating")
    else -> t("app.library.group.no.author")
}

/** The core calls the groups of a rating by their stars: how many there are, 0 for every other name. */
internal fun starsIn(name: String): Int = if (name.isNotEmpty() && name.all { it == '\u2605' }) name.length else 0

/**
 * Lays the shelf out anew. `old` is what stood there, `share` how far that was on its way and `hand` how far a finger had led it, `shift` how
 * far the view jumped: what is still on its way does not jump with it. Books that are not shown any more go away where they stand.
 */
internal fun rowOf(of: RowOf, old: BookRow = BookRow.Empty, share: Float = 1f, shift: Float = 0f, hand: Float = 0f): BookRow {
    val blocks = blocks(of)
    val sum = blocks.sumOf { it.wide.toDouble() }.toFloat()
    val between = (blocks.size - 1).coerceAtLeast(0)
    val inner = sum + between * APART
    val scrolls = inner > of.room
    val gap = if (scrolls || between == 0) APART else ((of.room - sum) / between).coerceIn(APART, FAR)
    val first = if (scrolls) 0f else round((of.room - sum - between * gap) / 2)
    val slots = ArrayList<RowSlot>()
    val labels = ArrayList<RowLabel>()
    // A name goes along with its books.
    val names = old.labels.map { it to it.now(share, hand).let { now -> now.copy(x = now.x + shift) } }.filter { it.second.here > 0f }.toMutableList()
    var x = first
    for (block in blocks) {
        for (laid in block.books) {
            val to = laid.stand.copy(x = round(laid.stand.x + x))
            val from = old.find(laid.key)?.now(share, hand)?.let { it.copy(x = it.x + shift) } ?: to.copy(here = 0f)
            slots += RowSlot(laid.key, laid.book, laid.spine, laid.at, from, to)
        }
        val to = RowReach(round(x), block.wide, 1f)
        val near = names.filter { it.first.name == block.name }.minByOrNull { abs(it.second.x - to.x) }
        if (near != null) names -= near
        labels += RowLabel(block.name, block.note, block.line, block.all, near?.second ?: to.copy(here = 0f), to)
        x += block.wide + gap
    }
    val there = slots.mapTo(HashSet()) { it.key }
    for (slot in old.slots) if (slot.key !in there) {
        val from = slot.now(share, hand).let { it.copy(x = it.x + shift) }
        if (from.here > 0f) slots += RowSlot(slot.key, slot.book, slot.spine, -1, from, from.copy(here = 0f))
    }
    for ((label, now) in names) labels += RowLabel(label.name, "", false, label.all, now, now.copy(here = 0f))
    return BookRow(slots, labels, if (scrolls) inner else of.room, scrolls, of.pull)
}

/**
 * The same books while a finger leads them to where they stand in `goal`. `gone`: so much of that way was done already when the row was laid
 * anew under the finger; from there it goes on.
 */
internal fun BookRow.ledTo(goal: BookRow, gone: Float = 0f): BookRow {
    val names = goal.labels.filter { it.to.here > 0f }
    return BookRow(
        slots.map { slot ->
            val lead = goal.find(slot.key)?.to
            if (slot.at < 0 || lead == null) slot else RowSlot(slot.key, slot.book, slot.spine, slot.at, slot.from, slot.to.mix(lead, gone), lead)
        },
        labels.mapIndexed { at, label ->
            val lead = names.getOrNull(at)?.takeIf { it.name == label.name }?.to
            if (label.to.here == 0f || lead == null) label else RowLabel(label.name, label.note, label.line, label.all, label.from, label.to.mix(lead, gone), lead)
        },
        wide, scrolls, pull,
    )
}

/** Whether both rows end in the same picture: then nothing has to move. */
internal fun BookRow.standsAs(other: BookRow): Boolean {
    val here = slots.filter { it.at >= 0 }
    val there = other.slots.filter { it.at >= 0 }
    if (here.size != there.size || scrolls != other.scrolls || wide != other.wide || pull != other.pull) return false
    for (at in here.indices) if (here[at].key != there[at].key || here[at].to != there[at].to || here[at].spine != there[at].spine || here[at].book != there[at].book) return false
    val names = labels.filter { it.to.here > 0f }
    val others = other.labels.filter { it.to.here > 0f }
    fun same(a: RowLabel, b: RowLabel) = a.name == b.name && a.note == b.note && a.line == b.line && a.all == b.all && a.to == b.to
    return names.size == others.size && names.indices.all { same(names[it], others[it]) }
}

/** The books a finger can see or will see soon: `from` and `to` are the edges of the view, `share` how far the row is on its way. */
internal fun BookRow.seen(from: Float, to: Float, share: Float): List<RowSlot> = slots.filter { slot ->
    var left = slot.to.x
    var right = left + slot.to.wide(slot.spine, pull)
    fun also(stand: RowStand) {
        left = minOf(left, stand.x)
        right = maxOf(right, stand.x + stand.wide(slot.spine, pull))
    }
    if (share < 1f) also(slot.from)
    slot.lead?.let(::also)
    right > from && left < to && (share < 1f || slot.at >= 0)
}
