package dev.orbit.reader.library

import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.data.kindOf
import dev.orbit.reader.stats.bookName

// The core divides and orders the books of this device. Those that lie only in Dropbox it does not know, and a series that only the title of a
// book tells it does not see: here they are put among the others, a volume at its place in its series. Plain arithmetic, without Android.

private const val NO_SERIES = "Без серии"
private const val NO_TAGS = "Без тегов"
private const val NO_RATING = "Без оценки"

/** The groups that stand after all named ones. */
internal fun isRest(name: String): Boolean = name == NO_SERIES || name == NO_TAGS || name == NO_RATING

/**
 * Gives books their series and numbers. Where the files say nothing about a series the titles do: "Побережье. Том 4. Ящик". Volumes whose titles
 * begin alike belong together, also when the reader has given another name to the series of one of them. The rule of the PC.
 */
internal fun named(books: List<Book>): List<Book> {
    val told = books.map { bookName(it.title, "", "") }
    val called = HashMap<String, String>()
    books.zip(told) { book, title ->
        if (book.series.isNotEmpty() && title.series.isNotEmpty() && (book.number.isEmpty() || book.number == title.number)) called.putIfAbsent(title.series.lowercase(), book.series)
    }
    return books.zip(told) { book, title ->
        val series = book.series.ifEmpty { called[title.series.lowercase()] ?: title.series }
        book.of(series, if (series.isEmpty()) "" else book.number.ifEmpty { title.number })
    }
}

/**
 * The shelf with the books that lie only in Dropbox, and with volumes in the series that their titles tell. Books of Dropbox have no stars and
 * nobody has marked them, so they are not among the favourites; by tags and by stars they stand with the books that have none.
 */
internal fun withGhosts(groups: List<Group>, ghosts: List<Book>, by: ShelfGroup): List<Group> {
    val volumes = if (by != ShelfGroup.SERIES) emptyList() else groups.filter { it.name == NO_SERIES }.flatMap { it.books }.filter { it.series.isNotEmpty() }
    if (ghosts.isEmpty() && volumes.isEmpty() || by == ShelfGroup.FAVORITES) return groups
    val out = groups.map { group -> group.name to (if (group.name == NO_SERIES) group.books - volumes.toSet() else group.books).toMutableList() }.toMutableList()
    fun group(name: String): MutableList<Book> {
        out.firstOrNull { it.first == name }?.let { return it.second }
        // A new group stands where its name belongs, but before the books that belong to none.
        val at = if (isRest(name)) out.size else out.indexOfFirst { isRest(it.first) || natural(it.first, name) > 0 }.let { if (it < 0) out.size else it }
        return mutableListOf<Book>().also { out.add(at, name to it) }
    }
    for (ghost in (volumes + ghosts).sortedWith { a, b -> natural(a.title, b.title) }) when (by) {
        ShelfGroup.SERIES -> if (ghost.series.isEmpty()) group(NO_SERIES) += ghost else group(ghost.series).let { series ->
            val number = volume(ghost)
            val at = series.indexOfFirst { volume(it) > number }
            series.add(if (at < 0) series.size else at, ghost)
        }
        ShelfGroup.AUTHOR -> group(ghost.author.trim()) += ghost
        ShelfGroup.TAG -> group(NO_TAGS) += ghost
        ShelfGroup.RATING -> group(NO_RATING) += ghost
        ShelfGroup.FORMAT -> group(kindOf(ghost.file?.name.orEmpty())) += ghost
        else -> group("") += ghost
    }
    return out.map { (name, books) -> Group(name, books) }.filter { it.books.isNotEmpty() }
}

private fun volume(book: Book): Double = book.number.replace(',', '.').toDoubleOrNull() ?: Double.MAX_VALUE

/** Whether the search means a book of which only this much is known. */
internal fun Book.matches(query: String): Boolean = query.trim().lowercase().let { words -> words.isEmpty() || listOf(title, author, series).any { words in it.lowercase() } }

/** Names as somebody sorts them by hand: "Том 2" stands before "Том 10". */
internal fun natural(a: String, b: String): Int {
    var i = 0
    var j = 0
    while (i < a.length && j < b.length) {
        if (a[i].isDigit() && b[j].isDigit()) {
            val x = a.substring(i).takeWhile(Char::isDigit)
            val y = b.substring(j).takeWhile(Char::isDigit)
            val (left, right) = x.trimStart('0') to y.trimStart('0')
            val order = if (left.length != right.length) left.length - right.length else left.compareTo(right)
            if (order != 0) return order
            i += x.length
            j += y.length
        } else {
            val order = a[i].lowercaseChar().compareTo(b[j].lowercaseChar())
            if (order != 0) return order
            i++
            j++
        }
    }
    return (a.length - i) - (b.length - j)
}

/** The books beside this one on the shelf as it stands: what a swipe over the sky leads to. A book with several tags counts where it stands first. */
internal fun neighbours(books: List<Book>, id: String): Pair<Book?, Book?> {
    val row = books.distinctBy { it.id }
    val at = row.indexOfFirst { it.id == id }
    return if (at < 0) null to null else row.getOrNull(at - 1) to row.getOrNull(at + 1)
}

/**
 * What was read today as pieces of the horizon. The core counts by hours: in each of them the minutes begin with the hour and the books
 * stand one behind the other, so a whole hour of reading is a whole piece.
 */
internal fun piecesOf(hours: List<Pair<Int, List<Pair<String, Double>>>>): List<Piece> = hours.flatMap { (hour, books) ->
    var at = hour.toFloat()
    val end = hour + 1f
    books.filter { it.second > 0 }.map { (book, seconds) -> Piece(at, (at + (seconds / 3600).toFloat()).coerceAtMost(end), book, seconds).also { at = it.to } }
}

/** One press on a filter leaves only that kind, further ones add to it or take away; without any there are all again. */
internal fun pressed(shown: List<Boolean>, which: Int): List<Boolean> {
    val now = if (shown.all { it }) shown.map { false } else shown
    val new = now.mapIndexed { index, on -> if (index == which) !on else on }
    return if (new.none { it }) new.map { true } else new
}
