package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.data.titleOf
import dev.orbit.reader.look.BookFace
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.DONE
import dev.orbit.reader.stats.bookName

// What the library shows, as its screens know it: LibraryState.kt makes these from the answers of the core.

/** How far a book is, as the signs under the spines and the filters tell it. */
enum class Way { Unread, Reading, Finished, /** Only in a cloud. */ Cloud }

/** A book on this device, or one that lies only in a cloud. */
@Immutable
class Book(
    val id: String,
    /** The whole title, as the file or the reader calls it. */
    val title: String, val author: String,
    /** Empty when it belongs to none. */
    val series: String,
    /** Its number in the series: "2", "2,5" or nothing. */
    val number: String,
    val coverPath: String?, val way: Way, val percent: Float, val stars: Int, val liked: Boolean, val chapters: Int,
    /** What the core knows about it; null for one that is only in a cloud. */
    val card: BookCard?,
    /** Where it lies, for one that is only there. */
    val file: RemoteBook?,
) {
    /** The name without its series and number: those have places of their own. */
    val name: String = bookName(title, series, number).title
    val here: Boolean get() = card != null
    val fixedPages: Boolean get() = card?.format == "PDF" || card?.format == "CBZ"
    val face: BookFace get() = BookFace(id, title, series.ifEmpty { null }, number.replace(',', '.').toFloatOrNull(), coverPath)

    /** The same book in this series, see [named]. */
    fun of(series: String, number: String): Book =
        if (series == this.series && number == this.number) this else Book(id, title, author, series, number, coverPath, way, percent, stars, liked, chapters, card, file)

    /** "«Хроники побережья», книга 1"; empty when it belongs to none. */
    val inSeries: String
        get() = when {
            series.isEmpty() -> ""
            number.isEmpty() -> t("app.library.book.series", "series" to series)
            else -> t("app.library.book.series.volume", "series" to series, "n" to number)
        }

    /** "Лев Островский. «Хроники побережья», книга 1". */
    val origin: String
        get() = when {
            author.isBlank() -> inSeries
            series.isEmpty() -> author
            else -> t("app.library.book.author.series", "author" to author, "series" to inSeries)
        }

    override fun equals(other: Any?) = other is Book && id == other.id && title == other.title && author == other.author && series == other.series && number == other.number &&
        coverPath == other.coverPath && way == other.way && percent == other.percent && stars == other.stars && liked == other.liked && chapters == other.chapters && card == other.card && file == other.file
    override fun hashCode() = id.hashCode()
}

fun bookOf(card: BookCard): Book = Book(
    card.id, card.title, card.author, card.series.orEmpty(), card.seriesIndex?.let { decimal(it.toDouble()) }.orEmpty(), card.coverPath,
    if (card.percent >= DONE) Way.Finished else if (card.started) Way.Reading else Way.Unread, card.percent, card.rating.toInt(), card.favorite, card.chapters.toInt(), card, null,
)

/** One that lies only in a cloud; as long as nobody has looked into the file its name has to do. */
fun bookOf(file: RemoteBook, peek: RemotePeek?): Book = Book(
    "cloud:" + file.key, peek?.title ?: titleOf(file.name), peek?.author.orEmpty(), peek?.series.orEmpty(),
    peek?.seriesIndex?.let { decimal(it.toDouble()) }.orEmpty(), peek?.coverPath, Way.Cloud, 0f, 0, false, 0, null, file,
)

/** Books that stand together under one name; the name is empty when the shelf is not divided. */
@Immutable
data class Group(
    val name: String, val books: List<Book>,
    /** They belong to none of the others: books without a series, without tags, without stars. They stand last and have no name, only the words of [groupName]. */
    val rest: Boolean = false,
    /** How the shelf is divided: that says what they are without. */
    val by: ShelfGroup = ShelfGroup.ALL,
)

/** How many books there are of each kind, whatever the filters say. */
@Immutable
data class Counts(
    val unread: Int = 0, val reading: Int = 0, val finished: Int = 0, val cloud: Int = 0, /** The clouds in which those lie that are not here. */ val where: Set<CloudKind> = setOf(CloudKind.DROPBOX),
) {
    val here: Int get() = unread + reading + finished
}

/** The whole shelf as it stands now. */
@Immutable
data class Shelf(val groups: List<Group> = emptyList(), val counts: Counts = Counts(), /** False until the core has answered for the first time. */ val known: Boolean = false) {
    val books: List<Book> by lazy { groups.flatMap { it.books } }
    /** There is no book at all, not only none that the filters let through. */
    val bare: Boolean get() = known && counts.here + counts.cloud == 0
}

/** A place in a book: the chapter, and the part of it that lies before. */
data class Spot(val chapter: Int, val within: Float = 0f)

/** A piece of today's reading, in hours: 19.5 is half past seven. The core counts by hours, so a piece begins with its hour. */
@Immutable
data class Piece(val from: Float, val to: Float, val book: String, val seconds: Double)

/** Today on the horizon. */
@Immutable
data class Today(val pieces: List<Piece> = emptyList(), val minutes: Int = 0, /** Minutes a day; 0 without a goal. */ val goal: Int = 0)

/** The book that hangs in the sky. */
@Immutable
data class Sky(
    val book: Book,
    /** Its chapters with the place of the reader; null while they are being read, and for a book that is not here. */
    val map: BookMap?,
    /** Its neighbours on the outer orbit: those that stand beside it on the shelf. */
    val before: Book?, val after: Book?,
)

/** What can be done from the library. The app does it: here nobody knows how. */
@Immutable
data class Hands(
    /** Opens the page of a book, where it was left or at another place. */
    val read: (Book, Spot?) -> Unit = { _, _ -> },
    /** Hangs a book into the sky. */
    val lift: (Book) -> Unit = {},
    /** The page about a book: its orbit, its chapters, its days. */
    val about: (Book) -> Unit = {},
    /** Its title, series, tags and stars, to be changed. */
    val edit: (Book) -> Unit = {},
    val like: (Book) -> Unit = {},
    val remove: (Book) -> Unit = {},
    /** The clouds where somebody is signed in. */
    val clouds: List<CloudKind> = listOf(CloudKind.DROPBOX),
    /** The clouds that the file of a book can still be brought into: those where somebody is signed in and where it does not lie yet. */
    val shores: (Book) -> List<CloudKind> = { emptyList() },
    /** Brings it into one of them. */
    val upload: (Book, CloudKind) -> Unit = { _, _ -> },
    val update: (Book, Boolean) -> Unit = { _, _ -> },
    val hasUpdate: (Book) -> Boolean = { false },
    /** Takes it out of its cloud onto this device, and opens it when asked to. */
    val fetch: (Book, Boolean) -> Unit = { _, _ -> },
    val add: () -> Unit = {},
    val stats: () -> Unit = {},
    val settings: () -> Unit = {},
    /** All files in the clouds, and how the exchange goes. */
    val toClouds: () -> Unit = {},
    val lockScreen: () -> Unit = {},
    /** Minutes a day. */
    val goal: (Int) -> Unit = {},
)
