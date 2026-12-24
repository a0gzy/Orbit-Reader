package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.look.nameHash
import kotlin.math.floor
import kotlin.math.min
import kotlin.math.round
import kotlin.math.sqrt

// How large every spine is and where its words stand, for any book: the rules of the PC program (rules.js, spines.rs), thought anew for a
// shelf that is half as high and for fingers. Plain numbers in dp, without Android.

/** The letters on a spine; the books of a series, or of an author, have one kind together. The narrow one takes every title. */
enum class SpineFace { Narrow, Serif, Plain }

/**
 * A kind of letters as it is reckoned with, everything for letters of size 1: the height of its capitals, how far what is seen of a text
 * reaches over and under the line it stands on, and how wide it is.
 */
class SpineLetters(val cap: Float, val above: (String) -> Float = { cap + crown(it) }, val below: (String) -> Float = ::tail, val width: (String) -> Float)

/** A line of a turned title, and how far from the left side of the spine it stands. */
@Immutable
data class SpineLine(val text: String, val x: Float)

/** One spine as it stands on the shelf. */
@Immutable
data class Spine(
    val face: SpineFace, val wide: Float, val high: Float,
    /** Height of the strip of the cover. Its lower edge is a slant that is `cut` high and goes down to the right when it `falls`. */
    val strip: Float, val cut: Float, val falls: Boolean,
    /** Where the turned title begins, counted from the top; the size of its letters, and its lines. */
    val foot: Float, val size: Float, val lines: List<SpineLine>,
    /** The number in the series, upright under the title, and its baseline; empty without one. */
    val number: String, val numberSize: Float, val numberFoot: Float,
    /** False when the title was too long and has lost its end. */
    val whole: Boolean = true,
) {
    /** Heights of the slanted edge at the left and at the right side. */
    val left: Float get() = if (falls) strip - cut else strip
    val right: Float get() = if (falls) strip else strip - cut

    /** Width of the cover that comes out with it. */
    val cover: Float get() = high / 1.5f
}

/** No spine is narrower: a finger has to hit it. */
internal const val SPINE_LEAST = 46f

/** A book with so many chapters is as thick as a book gets here. */
private const val THICK = 250f

/** In a series with so many volumes the number is what one looks for: it is large there. */
private const val MANY = 5

/** The bright line between the picture and the cloth. */
internal const val SPINE_FOIL = 1.4f

/** The baseline of a number stands so high over the floor, as a part of the height of the tallest book. */
private const val STAND = 0.045f

/** On a shelf lower than this there is no room for a number under the title: it goes before its first word. */
private const val LOW = 104f

/** Smaller letters nobody reads from a tablet on his knees; a face that would need them gives way to the narrow one. */
private const val LEGIBLE = 15f

/** Even the narrow one does not get smaller than this: then rather a part of the title. */
internal const val SMALLEST = 10.5f

/** Capitals with a sign above, short I and Yo, are this much higher than others. */
private const val CROWN = 0.2f
private fun crown(line: String): Float = if ('\u0419' in line || '\u0401' in line) CROWN else 0f

/** Letters that go below their line. */
private val TAILS = "\u0440\u0443\u0444\u0446\u0449\u0434\u0414\u0426\u0429,;gjpqyQ".toSet()
private fun tail(line: String): Float = if (line.any { it in TAILS }) 0.22f else 0f

/** What is seen of a title keeps so far away from both sides of its spine; a long one, which has to be small anyway, may come nearer. */
private fun aside(wide: Float, lines: Int): Float = (wide * if (lines <= 2) 0.125f else 0.09f).coerceAtLeast(4.5f)

/** Lines of a title, and the width of the widest for letters of size 1. `dear`: 1 for good lines, more when a line ends with a short word or is nothing but one. */
internal class WrappedTitle(val lines: List<String>, val em: Float, val dear: Float)

/** Breaks a title into so many lines, the widest of them as narrow as possible; to end a line with a short word costs something. Null when it has fewer words. */
internal fun wrapTitle(words: List<String>, count: Int, width: (String) -> Float): WrappedTitle? {
    if (count < 1 || words.size < count) return null
    val space = width(" ")
    val before = FloatArray(words.size + 1)
    for (at in words.indices) before[at + 1] = before[at] + width(words[at])
    fun long(from: Int, to: Int) = before[to] - before[from] + space * (to - from - 1)
    var best = Float.MAX_VALUE
    var cuts = IntArray(0)
    var em = 0f
    var price = 1f
    val now = IntArray(count + 1).also { it[count] = words.size }
    // A small word alone on its line looks lost.
    fun lost(from: Int, to: Int) = if (count > 1 && to - from == 1 && words[from].length <= 3) 1.35f else 1f
    fun go(line: Int, widest: Float, dear: Float) {
        val from = now[line]
        if (line == count - 1) {
            val whole = maxOf(widest, long(from, words.size))
            val all = dear * lost(from, words.size)
            if (whole * all < best) {
                best = whole * all
                em = whole
                price = all
                cuts = now.copyOf()
            }
            return
        }
        for (to in from + 1..words.size - (count - 1 - line)) {
            now[line + 1] = to
            go(line + 1, maxOf(widest, long(from, to)), dear * maxOf(lost(from, to), if (words[to - 1].length <= 3) 1.12f else 1f))
        }
    }
    go(0, 0f, 1f)
    return WrappedTitle((0 until count).map { words.subList(cuts[it], cuts[it + 1]).joinToString(" ") }, em, price)
}

/**
 * As much of a long title as goes into so many lines of this width; what is missing is shown by an ellipsis at the very end, and no word is
 * broken but one that is too long itself.
 */
internal fun shortenTitle(words: List<String>, count: Int, room: Float, width: (String) -> Float): List<String> {
    val lines = ArrayList<String>()
    var at = 0
    while (at < words.size && lines.size < count) {
        val last = lines.size == count - 1
        var line = words[at]
        var next = at + 1
        while (next < words.size && width("$line ${words[next]}" + if (last && next + 1 < words.size) "…" else "") <= room) line += " " + words[next++]
        if (last && next < words.size) line = line.trimEnd(',', '.', ':', ';', '-', '–', '—') + "…"
        if (width(line) > room) {
            while (width(line) > room && line.length > 2) line = line.trimEnd('…').dropLast(1).trimEnd() + "…"
            // After a broken word no other one follows: the title ends here.
            next = words.size
        }
        lines += line
        at = next
    }
    return lines
}

/** What is known of a spine before its title is set. */
internal class SpineRoom(
    val wide: Float, val high: Float, /** Height of the tallest book there can be. */ val tall: Float,
    val number: String, val numberSize: Float, val numberCap: Float, val falls: Boolean,
)

/** Sets a title as large as it goes, on up to four lines. `share`: how much of the height the strip of the cover may take. */
internal fun setSpine(title: String, face: SpineFace, cut: SpineLetters, room: SpineRoom, share: Float): Spine {
    val low = room.tall < LOW
    val number = if (low) "" else room.number
    val own = title.split(' ', '\u00A0').filter { it.isNotEmpty() }.ifEmpty { listOf("") }
    // As one word with the first one: a number alone at the end of a line belongs to nothing.
    var words = if (low && room.number.isNotEmpty()) listOf("${room.number}  ${own[0]}") + own.drop(1) else own
    val (w, h) = room.wide to room.high
    val slant = round(minOf(w * 0.28f, h * (if (low) 0.12f else 0.2f), h * share * 0.6f))
    val strip = round(minOf(w * 1.5f, h * share)).coerceAtLeast(slant + 6f)
    val gap = room.tall * 0.02f + 2f
    val foot = h - if (number.isEmpty()) room.tall * 0.05f + 1f else room.tall * STAND + room.numberCap * room.numberSize + gap + 2f
    val long = (foot - strip - gap).coerceAtLeast(8f)
    /** From one side of the block to the other as it is seen: with the sign over a capital of its first line and the tails of its last one. */
    fun thick(lines: List<String>) = cut.above(lines.first()) + (lines.size - 1) * LINE + cut.below(lines.last())
    var best = 0f
    var lines = emptyList<String>()
    fun fit() {
        var worth = 0f
        for (count in 1..4) {
            val wrapped = wrapTitle(words, count, cut.width) ?: break
            val size = minOf(long * 0.985f / wrapped.em.coerceAtLeast(0.01f), (w - 2 * aside(w, count)) / thick(wrapped.lines), maxOf(room.tall * 0.17f, 16f))
            // More lines have to be worth it.
            if (size / wrapped.dear > worth * 1.08f) {
                best = size
                worth = size / wrapped.dear
                lines = wrapped.lines
            }
        }
    }
    fit()
    if (best < SMALLEST && words !== own) {
        // The first word is too long to share its line with a number.
        words = listOf(room.number) + own
        fit()
    }
    var size = floor(best * 4) / 4
    var whole = true
    if (size < SMALLEST) {
        // So long a title is not written out: what it begins with says which book it is.
        val count = (((w - 2 * aside(w, 4)) / SMALLEST - cut.cap - 0.1f) / LINE + 1).toInt().coerceIn(1, 4)
        size = SMALLEST
        lines = shortenTitle(words, count, long / SMALLEST, cut.width)
        whole = lines.joinToString(" ") == words.joinToString(" ")
    }
    // What is seen of it stands in the middle, and not only its capitals: tails would touch the side.
    val first = (w - thick(lines) * size) / 2 + cut.above(lines.first()) * size
    val set = lines.mapIndexed { at, line -> SpineLine(line, first + at * size * LINE) }
    return Spine(face, w, h, strip, slant, room.falls, foot, size, set, number, if (low) 0f else room.numberSize, h - room.tall * STAND, whole)
}

/** From one line of a turned title to the next. */
private const val LINE = 0.95f

/** How much of the height the strip of the cover takes, and how large the letters have to be beside it. The last one takes anything. */
private val SHARES = listOf(0.36f to LEGIBLE + 1.5f, 0.3f to LEGIBLE, 0.25f to 12.5f, 0.2f to 11.5f, 0.14f to 0f)
private val LOW_SHARES = listOf(0.22f to 12.5f, 0.14f to 0f)

/** The strip takes a good third of the height, and less when the title would be too small beside it: rather a ribbon of the cover than a title without its end. */
internal fun layOutSpine(title: String, face: SpineFace, cut: SpineLetters, room: SpineRoom): Spine {
    var set: Spine? = null
    for ((share, least) in if (room.tall < LOW) LOW_SHARES else SHARES) {
        val next = setSpine(title, face, cut, room, share)
        if (next.whole && next.size >= least) return next
        // A lower strip that helps nothing is not worth it.
        if (set == null || next.whole && !set.whole || next.size > set.size + 0.4f || next.lines.sumOf { it.text.length } > set.lines.sumOf { it.text.length }) set = next
    }
    return set!!
}

/** What the spines of a shelf are reckoned from. */
@Immutable
data class SpineForm(
    /** The tallest book there can be. */
    val tall: Float,
    /** How much wider than usual they are, on a shelf that has room to spare. */
    val wide: Float = 1f,
)

internal fun spineHeight(title: String, series: String, tall: Float): Float =
    round(tall * (304 + (nameHash(series.ifEmpty { title }) % 4u).toInt() * 10 + (nameHash(title) % 3u).toInt() * 8) / 350f)

/** A book with many chapters is thick. */
internal fun spineWidth(chapters: Int, tall: Float): Float {
    val most = (tall * 0.33f).coerceIn(56f, 80f)
    val share = ((sqrt(chapters / THICK) - 0.2f) / 0.8f).coerceIn(0f, 1f)
    return SPINE_LEAST + (most - SPINE_LEAST) * share
}

/** What a spine is made from. */
@Immutable
data class SpineKey(val title: String, val author: String, val series: String, val number: String, val chapters: Int)

val Book.spineKey: SpineKey get() = SpineKey(name, author, series, number, chapters)

/**
 * The spines of a shelf. Books that belong together have the same letters and the same slant; letters that would be too small for one of
 * their titles give way to the next kind.
 */
internal fun spinesOf(books: List<SpineKey>, form: SpineForm, cuts: Map<SpineFace, SpineLetters>): Map<SpineKey, Spine> {
    val out = HashMap<SpineKey, Spine>()
    val narrow = cuts.getValue(SpineFace.Narrow)
    for ((name, list) in books.distinct().groupBy { it.series.ifEmpty { it.author } }) {
        // Nobody knows how long a book in Dropbox is: it is as thick as the others of its series.
        val known = list.filter { it.chapters > 0 }
        val usual = if (known.isEmpty()) spineWidth(40, form.tall) else known.map { spineWidth(it.chapters, form.tall) }.average().toFloat()
        val long = list.count { it.series.isNotEmpty() && it.number.isNotEmpty() } >= MANY
        val sizes = if (long) form.tall * 0.15f to 34f else form.tall * 0.095f to 25f
        val biggest = sizes.first.coerceIn(19f, sizes.second)
        val falls = nameHash(name) % 2u == 1u
        val rooms = list.associateWith { book ->
            val wide = round((if (book.chapters > 0) spineWidth(book.chapters, form.tall) else usual) * form.wide)
            val number = if (book.series.isEmpty()) "" else book.number
            val size = min(biggest, (wide - 10f) / narrow.width(number).coerceAtLeast(0.1f))
            SpineRoom(wide, spineHeight(book.title, book.series, form.tall), form.tall, number, size, narrow.cap, falls)
        }
        val first = (nameHash(name) % 3u).toInt()
        val kinds = SpineFace.entries.indices.map { SpineFace.entries[(first + it) % 3] }
        val face = kinds.first { kind ->
            kind == SpineFace.Narrow || list.all { book -> setSpine(book.title, kind, cuts.getValue(kind), rooms.getValue(book), 0.25f).let { it.whole && it.size >= LEGIBLE } }
        }
        for (book in list) out[book] = layOutSpine(book.title, face, cuts.getValue(face), rooms.getValue(book))
    }
    return out
}

/**
 * How much wider than usual the spines may be on a shelf of this width: all of them shall fit, also with one that is pulled out (`out` wide
 * beside its spine). In steps, or every little change would make other spines.
 */
internal fun spareWidth(books: List<SpineKey>, tall: Float, room: Float, out: Float): Float {
    if (books.isEmpty()) return 1f
    val sum = books.sumOf { spineWidth(it.chapters.coerceAtLeast(1), tall).toDouble() }.toFloat()
    val alone = books[0].series.isNotEmpty() && books.all { it.series == books[0].series }
    // One series alone may give way a little when a book is pulled out.
    val free = if (alone) maxOf(room - out, room * 0.87f) else room - out
    return (floor((free - 5f * books.size) / sum * 20) / 20).coerceIn(1f, if (alone) 1.15f else 1.2f)
}
