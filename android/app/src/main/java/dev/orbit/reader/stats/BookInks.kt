package dev.orbit.reader.stats

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.BookFace
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Tints
import dev.orbit.reader.look.mix
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The colours of one book, the same in every chart and list: a book looks here as it looks on the shelf. */
@Immutable
data class BookInk(
    /** Pieces of charts: columns, sectors, days, and the end of a spine that lies in the pile. */
    val bar: Color,
    /** The cloth of its spine, where the light falls on it and where it is darkest. It carries words. */
    val deep: Color, val foot: Color,
    /** The book while it is meant: its figures and marks on the ground of the page. */
    val glow: Color,
    /** Words on the cloth. */
    val on: Color,
    /** Figures and marks on the cloth. */
    val shine: Color,
    /** On e-ink books differ by pattern. */
    val fill: Fill = Fill.Solid,
) {
    val ink: Ink get() = Ink(bar, fill)
    /** Strokes on the cloth that tell something: lighter than the columns above them, for on some cloth those can hardly be seen. */
    val stroke: Color get() = mix(bar, shine, 0.72f)
}

/** The colours of all books; decided once over the whole library, so a book never changes its colour. */
@Immutable
class BookInks(private val inks: Map<String, BookInk>, private val other: BookInk) {
    fun of(id: String?): BookInk = inks[id] ?: other

    /**
     * On e-ink the three most read books of what is shown get a pattern each and the rest are
     * outlines: four patterns are all there is, and names stand beside them. With colours
     * nothing changes, those belong to the book and not to its place in a list.
     */
    fun patterned(shown: List<ReportBook>, eink: Boolean): BookInks {
        if (!eink) return this
        return BookInks(
            shown.withIndex().associate { (index, book) -> book.id to other.copy(fill = PATTERNS.getOrElse(index) { Fill.Outline }) },
            other
        )
    }
}

private val PATTERNS = listOf(Fill.Solid, Fill.Hatch, Fill.BackHatch)

val LocalBookInks = staticCompositionLocalOf<BookInks> { error("No colours of books") }

/** The inks of the theme that is on for colours that were given out by [hueBooks]. */
@Composable
fun rememberBookInks(hues: Map<String, HueChoice>): BookInks {
    val inks = LocalInks.current
    return remember(hues, inks) {
        if (inks.eink) return@remember BookInks(emptyMap(), BookInk(inks.text, inks.surface, inks.surface, inks.text, inks.text, inks.text, Fill.Outline))
        // Several books together, or one nobody knows: the colour of the room and of no cover.
        val other = BookInk(inks.rest.color, inks.night.shelf, inks.night.floor, inks.quiet, inks.text, inks.quiet)
        BookInks(hues.mapValues { (_, choice) -> inkOf(choice, inks.dark) }, other)
    }
}

/** The colours of these books alone, for a piece that is drawn without the statistics around it. */
@Composable
fun rememberBookInks(books: List<ReportBook>): BookInks {
    val tints = LocalTints.current
    val hues by produceState(emptyMap<String, HueChoice>(), books, tints) { value = hueBooks(tints, books) }
    return rememberBookInks(hues)
}

fun inkOf(choice: HueChoice, dark: Boolean): BookInk {
    val hue = CHART_HUES[choice.palette]
    // Cloth is cloth, by day too: the spines are the same as on the shelf.
    val own = Night.ofBook(choice.palette)
    return BookInk(
        bar = Color(rgb(hue.bar(dark, choice.shade))),
        deep = own.clothTop(choice.cloth), foot = own.clothFoot(choice.cloth),
        glow = Color(rgb(hue.glow(dark, choice.shade))),
        on = own.name,
        // Of the cloth and not of the charts, so it does not change with the shade a book has there.
        shine = mix(Color(rgb(hue.glow(true, 0))), own.text, 0.6f),
    )
}

/**
 * The books that need colours, the first read first: neighbours in this order are the ones that
 * meet in the charts. Books from before days were counted come before all others, in the order of
 * their series. At the end stand the volumes of these series that were not read yet: a series gets
 * its colours at once, so they are the same on a device where other volumes were read first.
 */
fun booksToColour(all: ReadingReport, shelf: List<BookCard>): List<ReportBook> {
    val names = all.books.map { bookName(it.title, it.series, it.number) }
    val first = all.books.indices.map { at -> all.bars.indexOfFirst { (it.books.getOrNull(at) ?: 0.0) > 0 } }
    fun older(at: Int): Boolean {
        val dated = all.bars.sumOf { it.books.getOrNull(at) ?: 0.0 }
        return first[at] < 0 || all.books[at].seconds - dated >= 60
    }
    val read = all.books.indices.sortedWith(
        compareBy<Int>({ if (older(it)) -1 else first[it] }, { names[it].series }, { volume(names[it].number) }, { all.books[it].id })
    ).map { all.books[it] }
    val known = all.books.map { it.id }.toSet()
    val series = names.map { it.series }.filter { it.isNotEmpty() }.toSet()
    val waiting = shelf.filter { it.id !in known }.map { card ->
        val number = card.seriesIndex?.let { short(it.toDouble()) }.orEmpty()
        ReportBook(
            id = card.id, title = card.title, author = card.author, series = card.series.orEmpty(), number = number,
            coverPath = card.coverPath, seconds = 0.0, words = 0uL, percent = card.percent, onShelf = true
        ) to bookName(card.title, card.series.orEmpty(), number)
    }.filter { (_, name) -> name.series in series }
        .sortedWith(compareBy({ it.second.series }, { volume(it.second.number) }, { it.first.id }))
    // Of a series of a hundred volumes the next ones are enough, the others wait for their turn.
    return read + waiting.groupBy { it.second.series }.flatMap { (_, volumes) -> volumes.take(CHART_HUES.size).map { it.first } }
}

/** The books of one bar of a report with what was read of them there, the longest read first. */
internal fun booksOf(report: ReadingReport, bar: ReportBar): List<ReportBook> {
    val read = bar.books.indices.filter { bar.books[it] > 0 }
    val times = addedUp(read.map { bar.books[it] }, bar.seconds)
    return read.mapIndexed { index, book -> report.books[book].copy(seconds = times[index], words = bar.bookWords[book]) }.sortedByDescending { it.seconds }
}

/** The name of a book beside its spine or in a list: its series and number are said elsewhere. */
internal val ReportBook.name: String get() = bookName(title, series, number).title

/** What decides about its colours, as the library tells it of the books on the shelf. */
internal val ReportBook.face: BookFace get() = BookFace(id, title, series.ifEmpty { null }, number.replace(',', '.').toFloatOrNull(), coverPath)

/** "2", "10" and "10,5" in their order and not in that of the letters. */
private fun volume(number: String): Double = number.replace(',', '.').toDoubleOrNull() ?: 0.0

/**
 * Gives every book its colours, looking at the covers that were not seen yet: those of books that left the shelf, and the invented
 * ones. What the library has told of a book already stays as it is. The books come in the order of [booksToColour].
 */
internal suspend fun hueBooks(tints: Tints, books: List<ReportBook>): Map<String, HueChoice> {
    val fresh = books.filter { it.id !in tints.known }
    if (fresh.isNotEmpty()) tints.learn(fresh.map { it.face })
    return withContext(Dispatchers.Default) {
        val own = books.map { tints.of(it.id) }
        val shades = chooseShades(own.map { it.palette })
        books.indices.associate { books[it].id to HueChoice(own[it].palette, shades[it], own[it].tone) }
    }
}
