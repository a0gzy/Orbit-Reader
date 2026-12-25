package dev.orbit.reader.library

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReportQuery
import dev.orbit.reader.core.ReportSpan
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.core.ShelfView
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Saver
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.inClouds
import dev.orbit.reader.data.localDay
import dev.orbit.reader.data.named
import dev.orbit.reader.data.told
import dev.orbit.reader.look.Tints
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.DONE
import dev.orbit.reader.stats.readingMinutes
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * What the library shows, and what is done to it. There is one for the whole app and it outlives the screen: whoever comes back from a
 * page sees the shelf at once, and only what changed meanwhile moves.
 */
@Stable
class LibraryState(val library: OrbitLibrary, val settings: Settings, val cloud: Cloud, val tints: Tints, val files: CloudBooks) {
    var shelf by mutableStateOf(Shelf())
        private set
    /** Null as long as nothing is known, and on an empty shelf. */
    var sky by mutableStateOf<Sky?>(null)
        private set
    var today by mutableStateOf(Today())
        private set
    /** All books by their ids, whatever the filters let through; those that wait in Dropbox, too. */
    var books by mutableStateOf<Map<String, Book>>(emptyMap())
        private set
    /** Files that are being taken in; they are counted because several ways lead here. */
    var adding by mutableStateOf(0)
        private set

    var query by mutableStateOf("")
    /** Only the books that wait in Dropbox. */
    var onlyCloud by mutableStateOf(false)

    private val turn = Mutex()
    private val own = MainScope()

    /** Everything anew: after a book was closed, after a round of the exchange, and when the view changed. */
    suspend fun refresh() = turn.withLock {
        // A book that was just closed shows where it was left.
        Saver.flush()
        files.recall()
        val view = ShelfView(settings.shelfGroup, settings.shelfSort, settings.shows(Settings.UNREAD), settings.shows(Settings.READING), settings.shows(Settings.FINISHED), query)
        val (all, last, sections) = withContext(Dispatchers.IO) { Triple(library.books(), library.lastBook(), if (onlyCloud) emptyList() else library.arrangeShelf(view)) }
        val waiting = files.waiting
        // The same book stays the same thing, so nothing that did not change is composed anew.
        val known = books
        val told = named(all.map(::bookOf) + waiting).associate { new -> new.id to (known[new.id]?.takeIf { it == new } ?: new) }
        // Colours first: a book that shows up in one and then takes another would flicker. Only at the very first start, when every cover of a large
        // library has to be read for them, nobody waits for that: then the books come in the colours of their names, and get their own a little later.
        val colours = own.launch { tints.learn(told.values.map { it.face }) }
        withTimeoutOrNull(PATIENCE) { colours.join() }
        val ghosts = if (settings.shows(Settings.UNREAD) || onlyCloud) waiting.mapNotNull { told[it.id] }.filter { it.matches(query) } else emptyList()
        val groups = withGhosts(groupsOf(sections, view.group, told::get), ghosts, view.group)
        val finished = all.count { it.percent >= DONE }
        val reading = all.count { it.percent < DONE && it.started }
        books = told
        shelf = Shelf(groups, Counts(all.size - finished - reading, reading, finished, waiting.size, waiting.flatMapTo(LinkedHashSet()) { it.file!!.clouds }.ifEmpty { cloud.connected.mapTo(LinkedHashSet()) { it.kind } }), known = true)
        hang(chosen(all, last))
        today = readToday()
        // Last: at the first time the core reads the whole book for it and counts its words. The sky does not wait for that.
        unroll()
    }

    /** The book of the sky: the one somebody hung there, else the one that was read last, else any that was begun, else any. */
    private fun chosen(all: List<BookCard>, last: String?): Book? {
        // One that waits in Dropbox may hang there, too.
        files.waiting.firstOrNull { it.id == settings.skyBook }?.let { return books[it.id] ?: it }
        fun find(id: String?) = all.firstOrNull { it.id == id }
        val card = find(settings.skyBook) ?: find(last) ?: all.filter { it.started && it.percent < DONE }.maxByOrNull { it.updatedAt } ?: all.maxByOrNull { it.updatedAt }
        return card?.let { books[it.id] ?: bookOf(it) }
    }

    private fun hang(book: Book?) {
        if (book == null) {
            sky = null
            return
        }
        val (before, after) = neighbours(shelf.books, book.id)
        // The way through it is known from the last time as long as it is the same book: it does not go out and come again.
        val known = sky?.takeIf { it.book.id == book.id }?.map
        sky = Sky(sky?.book?.takeIf { it == book } ?: book, known, before, after)
        if (book.here) settings.lampPalette = tints.of(book.id).palette
    }

    /** The chapters of the book in the sky, with the place of the reader. */
    private suspend fun unroll() {
        val book = sky?.book?.takeIf { it.here } ?: return
        val map = mapOf(book)
        if (sky?.book?.id == book.id) sky = sky?.copy(map = map)
    }

    private suspend fun mapOf(book: Book): BookMap? =
        withContext(Dispatchers.IO) { runCatching { library.bookMap(book.id, false) }.getOrNull()?.takeIf { it.chapters.isNotEmpty() } }

    /** Minutes the whole book takes this reader, null when nobody can tell. */
    suspend fun minutesOf(book: Book): Int? = if (!book.here) null else mapOf(book)?.let { map ->
        readingMinutes(map.chapters.sumOf { it.words.toLong() }, map.wordsPerMinute).takeIf { it > 0 }
    }

    /** Hangs another book into the sky. It stays there until one is opened. */
    suspend fun lift(book: Book) {
        settings.skyBook = book.id
        hang(book)
        unroll()
    }

    /** A book is opened: from now on it is the one that was read last, and that hangs in the sky. */
    fun opened() {
        settings.skyBook = ""
    }

    private suspend fun readToday(): Today {
        val day = localDay()
        val report = withContext(Dispatchers.IO) { library.readingReport(ReportQuery(ReportSpan.DAY, day, day, null, false)) }
        val hours = report.bars.map { bar -> bar.key.toInt() to report.books.mapIndexed { index, book -> book.id to (bar.books.getOrNull(index) ?: 0.0) } }
        // Whole minutes, as the statistics count them.
        return Today(piecesOf(hours), (report.seconds / 60).toInt(), settings.dailyGoal)
    }

    fun aim(minutes: Int) {
        settings.dailyGoal = minutes
        today = today.copy(goal = settings.dailyGoal)
    }

    // ---- What is done to books. Every function gives the words that tell how it went.

    /** `missed`: names of the files that could not be taken in. */
    class Added(val ids: List<String>, val missed: Set<String>, val words: String)

    /** Takes in files: names, and how to read them. */
    suspend fun add(books: List<Pair<String, () -> ByteArray>>): Added? {
        if (books.isEmpty()) return null
        adding++
        val problems = LinkedHashMap<String, String>()
        val came = ArrayList<BookCard>()
        try {
            for ((name, read) in books) try {
                came += withContext(Dispatchers.IO) { library.addBook(name, read()) }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                problems[name] = told(failure)
            } catch (_: OutOfMemoryError) {
                problems[name] = t("app.library.note.add.too.large.in")
            }
            refresh()
        } finally {
            adding--
        }
        return Added(
            came.map { it.id }, problems.keys, when {
                problems.isNotEmpty() -> t("app.library.note.add.failed", "files" to joined(problems.map { (name, why) -> t("app.library.note.add.failed.file", "name" to name, "why" to why) }))
                came.size == 1 -> damageOf(came[0])?.let { t("app.library.note.added.damaged", "damage" to it) } ?: t("app.library.note.added")
                else -> t("app.library.note.added.many", "n" to came.size)
            }
        )
    }

    /** Takes a book off the shelf, or off the device. */
    suspend fun remove(book: Book, delete: Boolean): String {
        val words = try {
            withContext(Dispatchers.IO) { if (delete) library.removeBook(book.id) else library.hideBook(book.id) }
            files.left(book.id, hidden = !delete)
            if (delete) t("app.library.note.removed.device") else t("app.library.note.removed")
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
            t("app.library.note.remove.failed", "why" to told(failure))
        }
        refresh()
        return words
    }

    /** Takes a book that waits in Dropbox off the shelf. */
    suspend fun putAway(book: Book): String {
        book.file?.let { files.putAway(it.key) }
        if (settings.skyBook == book.id) settings.skyBook = ""
        refresh()
        return t("app.library.note.removed.cloud", "title" to book.name, "in" to inClouds(book.file?.clouds.orEmpty()))
    }

    suspend fun like(book: Book): String? = try {
        withContext(Dispatchers.IO) { library.editBook(book.id, library.bookInfo(book.id).card.asEdit().apply { favorite = !book.liked }) }
        refresh()
        if (book.liked) t("app.library.note.liked.off", "title" to book.name) else t("app.library.note.liked", "title" to book.name)
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (failure: Exception) {
        told(failure)
    }

    suspend fun upload(book: Book, kind: CloudKind): String = withContext(Dispatchers.IO) { runCatching { library.uploadBook(cloud.door(kind), book.id, null) } }
        .fold({ t("cloud.journal.sent", "title" to book.name, *named(kind)) }, { t("app.cloud.send.failed", "reason" to told(it), *named(kind)) })

    /** Fetches the book from the first available cloud. */
    suspend fun fetch(book: Book): Result<String> {
        val file = book.file ?: return Result.failure(IllegalStateException(t("app.cloud.no.file")))
        val card = withContext(Dispatchers.IO) { runCatching { library.downloadRemote(cloud.doors(), file, null) } }
        card.getOrNull()?.let {
            files.became(file.key, it.id)
            if (settings.skyBook == book.id) settings.skyBook = it.id
            refresh()
        }
        return card.map { it.id }
    }

    /** All books again, whatever was chosen before. */
    fun showAll() {
        query = ""
        onlyCloud = false
        for (kind in listOf(Settings.UNREAD, Settings.READING, Settings.FINISHED)) settings.setShows(kind, true)
        if (settings.shelfGroup == ShelfGroup.FAVORITES) settings.shelfGroup = ShelfGroup.ALL
    }
}

/** The files of a book that can be read. */
private val BookCard.sound: Long get() = maxOf(files, chapters).toLong()
/** Its long chapters are cut into many files: what is damaged is told by those. */
private val BookCard.cut: Boolean get() = sound * 2 > chapters.toLong() * 3

/** "2 главы из 31": so much of a damaged file cannot be read. */
internal fun lostOf(card: BookCard): String {
    val lost = card.missing.toLong()
    return if (card.cut) many("app.library.info.damaged.parts", lost, "all" to card.sound + lost) else many("app.library.info.damaged.chapters", lost, "all" to card.sound + lost)
}

/** "2 главы из 31 не читаются": the file is damaged, and the rest of it is worth reading. It stands inside a sentence. Null for a sound file. */
internal fun damageOf(card: BookCard): String? {
    val lost = card.missing.toLong()
    if (lost == 0L) return null
    return if (card.cut) many("app.library.note.damage.parts.in", lost, "all" to card.sound + lost) else many("app.library.note.damage.chapters.in", lost, "all" to card.sound + lost)
}

/** So long, in milliseconds, the shelf waits for the colours of its books. */
private const val PATIENCE = 1_200L
