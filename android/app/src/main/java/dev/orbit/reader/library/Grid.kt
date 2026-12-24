package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import kotlin.math.ceil
import kotlin.math.min

// Where every cover lies in the grid: all books at once, group after group, over the whole ground. Plain numbers in dp, without Android.

/** Heights around the covers of a row: over them the arc, and the name of a group that begins there; under them the words. */
@Immutable
data class CardAir(val arc: Float, val name: Float, val under: (Book, Float) -> Float)

@Immutable
class CoverCell(val key: BookKey, val book: Book, /** The upper left corner of its cover. */ val x: Float, val y: Float)

/** Books under one arc: a group, or the piece of it that lies in one row. `told`: its name stands there, in the next row it would say nothing new. */
@Immutable
class CoverRun(val first: Int, val last: Int, val name: String, val note: String, val told: Boolean)

@Immutable
class CoverPlan(
    val cells: List<CoverCell>, val runs: List<CoverRun>, val card: Float, val columns: Int,
    /** The longest way from the upper edge of a cover to that in the next row. */ val row: Float, val high: Float,
) {
    private val places = HashMap<BookKey, Int>().apply { cells.forEachIndexed { at, cell -> put(cell.key, at) } }
    fun find(id: String): CoverCell? = places[BookKey(id)]?.let(cells::get)
    fun find(key: BookKey): CoverCell? = places[key]?.let(cells::get)

    companion object {
        val Empty = CoverPlan(emptyList(), emptyList(), 0f, 1, 0f, 0f)
    }
}

/** Width of the covers, from one to the next, and how many stand side by side. */
internal data class CardFit(val card: Float, val pitch: Float, val columns: Int)

/** The covers are as large as the screen allows, between these widths. */
private const val LARGE_CARD = 156f
private const val SMALL_CARD = 106f

/** On a phone there are three in a row, on a larger screen all books are seen at once when that is possible. `whole`: how high all rows are together. */
internal fun fitCards(view: Float, high: Float, count: Int, whole: (card: Float, columns: Int) -> Float): CardFit {
    if (view < 560f) {
        val gap = 15f
        val card = (view - gap * 2) / 3
        return CardFit(card, card + gap, 3)
    }
    var card = LARGE_CARD
    while (true) {
        val columns = ((view + card * 0.24f) / (card * 1.24f)).toInt().coerceAtLeast(2)
        val rows = ceil(count / columns.toFloat()).toInt().coerceAtLeast(1)
        // The covers alone are higher than the view already: with many books nobody has to set all their names again and again to find that out.
        if (card > SMALL_CARD && rows * card * 1.5f > high) {
            card -= 2f
            continue
        }
        // The last row shall not be nearly empty, or it looks as if something was missing; only at the end of a long page nobody minds.
        val even = if (rows in 2..3 || rows > 1 && card > SMALL_CARD) ceil(count / rows.toFloat()).toInt().coerceAtLeast(2) else columns
        // And few books do not stand too far from each other.
        if (card <= SMALL_CARD || whole(card, even) <= high) return CardFit(card, min((view - card) / (even - 1).coerceAtLeast(1), card * 1.5f), even)
        card -= 2f
    }
}

private class CoverRow(val first: Int, val last: Int, val told: Boolean)

/** `whole`: the name of the only group, when it has none or when its books belong to none. */
internal fun coversOf(groups: List<Group>, whole: String, view: Float, high: Float, air: CardAir): CoverPlan {
    val shown = groups.filter { it.books.isNotEmpty() }
    val books = shown.flatMap { it.books }
    if (books.isEmpty()) return CoverPlan.Empty
    val starts = shown.runningFold(0) { sum, group -> sum + group.books.size }.dropLast(1).toHashSet()
    fun rows(columns: Int) = books.indices.step(columns).map { first -> min(first + columns, books.size).let { end -> CoverRow(first, end - 1, (first until end).any { it in starts }) } }
    fun over(row: CoverRow) = if (row.told) air.name else air.arc
    fun under(row: CoverRow, card: Float) = (row.first..row.last).maxOf { air.under(books[it], card) }
    val (card, pitch, columns) = fitCards(view, high, books.size) { card, columns -> rows(columns).sumOf { (over(it) + card * 1.5f + under(it, card)).toDouble() }.toFloat() }
    val left = ((view - (min(columns, books.size) - 1) * pitch - card) / 2).coerceAtLeast(0f)
    val seen = HashMap<String, Int>()
    val cells = ArrayList<CoverCell>()
    var y = 0f
    var longest = 0f
    for (row in rows(columns)) {
        for (at in row.first..row.last) {
            val book = books[at]
            val nth = seen.getOrDefault(book.id, 0)
            seen[book.id] = nth + 1
            cells += CoverCell(BookKey(book.id, nth), book, left + (at - row.first) * pitch, y + over(row))
        }
        val whole1 = over(row) + card * 1.5f + under(row, card)
        longest = maxOf(longest, whole1 + air.name - air.arc)
        y += whole1
    }
    val runs = ArrayList<CoverRun>()
    var first = 0
    for (group in shown) {
        val name = groupName(group.name, shown.size, whole)
        val end = first + group.books.size
        var from = first
        while (from < end) {
            val to = min(end, (from / columns + 1) * columns) - 1
            runs += CoverRun(from, to, name, if (from == first) groupNote(group.books) else "", told = from == first)
            from = to + 1
        }
        first = end
    }
    return CoverPlan(cells, runs, card, columns, longest, y)
}
