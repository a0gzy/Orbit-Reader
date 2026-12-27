package dev.orbit.reader.reader

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import android.os.SystemClock
import dev.orbit.reader.core.BookImage
import dev.orbit.reader.core.BookmarkInfo
import dev.orbit.reader.core.Footnote
import dev.orbit.reader.core.Mark
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.PlaceLeft
import dev.orbit.reader.core.Position
import dev.orbit.reader.core.ReadingPace
import dev.orbit.reader.data.Saver
import dev.orbit.reader.data.localHour
import dev.orbit.reader.data.told
import dev.orbit.reader.say.t
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What is on the screen at one moment: one page, or two side by side. */
class Screen(
    val chapter: ChapterPages,
    /** Index of the left page; -1 when the left half of a spread is empty. */
    val left: Int,
    val columns: Int,
) {
    /** The first page that actually has text. */
    val firstPage: Int get() = left.coerceAtLeast(0)
    val lastPage: Int get() = (left + columns - 1).coerceIn(0, chapter.pageCount - 1)

    /** Position of the screen: chapter and character offset of its first page. */
    val offset: Int get() = chapter.savedStart(firstPage)
}

/** A page that was left: for a chapter chosen on the map of the book, or for a position from elsewhere. */
data class LeftPage(val chapter: Int, val offset: Int, val chosen: Boolean)

/**
 * Opens a book, keeps the chapters around the reader laid out and moves
 * between screens. All state changes happen on the main thread; text layout
 * and the library run in the background.
 */
class ReaderController(
    private val library: OrbitLibrary,
    val bookId: String,
    private val scope: CoroutineScope,
    /** The place to open instead of the saved one, see [choose]. */
    chosen: Long? = null,
) {
    var outline by mutableStateOf<Outline?>(null)
        private set
    /** Its chapters, which may lie in several files. */
    internal var chapters: Chapters = Chapters(IntArray(0)) { false }
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var current by mutableStateOf<Screen?>(null)
        private set
    var next by mutableStateOf<Screen?>(null)
        private set
    var previous by mutableStateOf<Screen?>(null)
        private set

    /** The saved record of the book: percent, bookmarks, device. */
    var position by mutableStateOf<Position?>(null)
        private set

    /** Bookmarks with their text, in reading order. */
    var bookmarks by mutableStateOf<List<BookmarkInfo>>(emptyList())
        private set

    /** The last search in this book and what it found; null while searching. */
    var searchQuery by mutableStateOf("")
        private set
    var searchHits by mutableStateOf<List<dev.orbit.reader.core.SearchHit>?>(emptyList())
        private set
    private var searchJob: Job? = null

    fun search(query: String) {
        searchQuery = query
        searchJob?.cancel()
        if (query.isBlank()) {
            searchHits = emptyList()
            return
        }
        searchHits = null
        searchJob = scope.launch {
            searchHits = try {
                withContext(Dispatchers.IO) { library.search(bookId, query) }
            } catch (_: Exception) {
                emptyList()
            }
        }
    }

    /** Illustrations in reading order; null until first asked for. */
    var images by mutableStateOf<List<BookImage>?>(null)
        private set

    /** Reading speed and chapter sizes for the time left; null while counting. */
    var pace by mutableStateOf<ReadingPace?>(null)
        private set

    private var style: PageStyle? = null
    private var columns = 1

    /** Where the reader is: survives re-layout when the page size changes. */
    private var chapter by mutableIntStateOf(0)
    private var offset by mutableIntStateOf(0)
    private var located = false

    /** The place this reader knows to be on the disk: another one there came from elsewhere. */
    private var kept = 0 to 0

    /** The other devices are being asked whether somebody has read on, or have not answered yet, see [asks]. */
    private var asking = false

    /** A page was turned meanwhile: it is not yet written as read now. */
    private var unsure = false

    /** Called when a newer place than this reader's turns up on the disk. */
    var news: () -> Unit = {}

    /**
     * On the way to a place whose text is still being laid out. What the scroll
     * view reports until then belongs to the place that was left.
     */
    private var travelling = false

    private val laidOut = object : LinkedHashMap<Int, ChapterPages>(8, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Int, ChapterPages>?) =
            outline?.fixedPages == true && size > 4
    }
    private var generation = 0
    private var job: Job? = null

    init {
        scope.launch {
            try {
                val (loaded, start) = withContext(Dispatchers.IO) {
                    library.outline(bookId) to library.openBook(bookId)
                }
                chapters = chaptersOf(loaded)
                outline = loaded
                position = start
                kept = start.place
                arrived = kept
                chapter = start.chapter.toInt().coerceIn(0, (loaded.chapters.size - 1).coerceAtLeast(0))
                offset = start.offset.toInt()
                located = true
                if (chosen == null) show() else choose(chosen)
                refreshBookmarks()
                refreshPace()
            } catch (failure: Exception) {
                error = told(failure)
            }
        }
    }

    /** Called whenever the page size, the text size or the page count changes. */
    fun setViewport(style: PageStyle, columns: Int) {
        if (style == this.style && columns == this.columns) return
        // The scroll view says where it really is before the text is laid out anew.
        settleScroll?.invoke()
        this.style = style
        this.columns = columns
        laidOut.clear()
        show()
    }

    private suspend fun layout(index: Int, anchor: Int?, style: PageStyle): ChapterPages {
        if (anchor == null) laidOut[index]?.let { return it }
        val toc = outline?.toc.orEmpty()
            .filter { it.chapter.toInt() == index }
            .map { it.offset.toInt() to it.title }
        val pages = withContext(Dispatchers.Default) {
            val content = withContext(Dispatchers.IO) { library.chapter(bookId, index.toUInt()) }
            ChapterPages.build(index, content, style, anchor, toc)
        }
        if (style == this.style) laidOut[index] = pages
        return pages
    }

    /** Lays out the current chapter so that a page starts at the position. */
    private fun show() {
        val style = style ?: return
        val outline = outline ?: return
        if (!located || outline.chapters.isEmpty()) return
        val turn = ++generation
        job?.cancel()
        travelling = true
        job = scope.launch {
            try {
                val pages = layout(chapter, offset, style)
                if (turn != generation) return@launch
                // The page made to start at the place. Looking it up again would give the
                // page before, when the place is an empty line that no page starts with.
                val page = if (pages.anchorPage >= 0) pages.anchorPage else pages.pageAt(offset)
                settle(Screen(pages, alignLeft(pages, page), columns))
            } catch (failure: Exception) {
                if (turn == generation) {
                    travelling = false
                    error = told(failure)
                }
            }
        }
    }

    /** The left page of the spread that contains `page`. */
    private fun alignLeft(pages: ChapterPages, page: Int): Int {
        if (columns == 1) return page
        // Spreads are counted from the anchored page, or from the first page.
        val base = if (pages.anchorPage >= 0) pages.anchorPage % 2 else 0
        return if ((page - base) % 2 == 0) page else page - 1
    }

    private fun settle(screen: Screen) {
        travelling = false
        current = screen
        chapter = screen.chapter.index
        offset = screen.offset
        next = within(screen, +1)
        previous = within(screen, -1)
        val style = style ?: return
        val outline = outline ?: return
        val turn = generation
        // Neighbouring chapters are prepared ahead so turning never waits.
        scope.launch {
            try {
                if (next == null && chapter + 1 < outline.chapters.size) {
                    val pages = layout(chapter + 1, null, style)
                    if (turn == generation && current === screen) {
                        next = Screen(pages, alignLeft(pages, 0), columns)
                    }
                }
                if (previous == null && chapter > 0) {
                    val pages = layout(chapter - 1, null, style)
                    if (turn == generation && current === screen) {
                        previous = Screen(pages, alignLeft(pages, pages.pageCount - 1), columns)
                    }
                }
            } catch (_: Exception) {
                // The neighbour stays unavailable; the current page is intact.
            }
        }
    }

    /** The neighbouring screen inside the same chapter, if there is one. */
    private fun within(screen: Screen, direction: Int): Screen? {
        val left = screen.left + direction * screen.columns
        val inside = if (direction > 0) left < screen.chapter.pageCount else left + screen.columns > 0
        return if (inside) Screen(screen.chapter, left, screen.columns) else null
    }

    /** Moves one screen forward (+1) or back (-1). Returns false at the ends. */
    fun turn(direction: Int): Boolean {
        // Until the new text is laid out the neighbours are those of the place that
        // was left: a turn would go back there and save it. And while somebody is asked about
        // a newer place, a page saved now would win over it.
        if (travelling || offered != null) return false
        val target = (if (direction > 0) next else previous) ?: return false
        val left = current
        generation++
        job?.cancel()
        settle(target)
        save()
        readOn()
        looking = false
        // Words count as read only when the reader moves on past them.
        val words = if (direction > 0 && left != null) {
            left.chapter.words(left.firstPage, left.lastPage)
        } else {
            0
        }
        account(words)
        return true
    }

    // ---- Reading statistics -------------------------------------------------

    private var since = SystemClock.elapsedRealtime()
    private var paused = false
    private var turnsSincePace = 0

    /** Seconds since words were last counted: a pause in the middle of a page must not cost its words. */
    private var unspent = 0.0

    /**
     * The scroll view keeps its place itself and tells it from time to time;
     * asked here for the last time before the clock stops.
     */
    var settleScroll: (() -> Unit)? = null

    /**
     * Adds the time since the last turn (at most five minutes) and the words.
     * Pages leafed through faster than anyone reads are not counted as read.
     */
    private fun account(words: Int) {
        val now = SystemClock.elapsedRealtime()
        val seconds = if (paused) 0.0 else ((now - since) / 1000.0).coerceAtMost(MAX_PAGE_SECONDS)
        since = now
        unspent += seconds
        val read = minOf(words, (unspent * MAX_WORDS_PER_SECOND).toInt())
        if (words > 0) unspent = 0.0
        if (seconds <= 0.0 && read == 0) return
        val hour = localHour()
        // Statistics are a nicety: a failed write is not reported.
        Saver.write { library.addReading(bookId, seconds, read.toUInt(), hour) }
        if (++turnsSincePace >= 20) {
            turnsSincePace = 0
            refreshPace()
        }
    }

    /** The app left the screen: the time until now is counted, then the clock stops. */
    fun pause() {
        if (paused) return
        settleScroll?.invoke()
        account(0)
        paused = true
    }

    fun resume() {
        paused = false
        since = SystemClock.elapsedRealtime()
    }

    private fun refreshPace() {
        scope.launch {
            try {
                pace = withContext(Dispatchers.IO) { library.readingPace(bookId) }
            } catch (_: Exception) {
            }
        }
    }

    /**
     * Minutes left in the chapter and in the book at the measured speed or at
     * the given one (words per minute), or null while unknown.
     */
    fun minutesLeft(screen: Screen, at: Int? = null): Pair<Int, Int>? {
        if (outline?.fixedPages == true) return null
        val pace = pace ?: return null
        val speed = at ?: pace.wordsPerMinute
        if (speed <= 0) return null
        val here = screen.chapter.index
        val end = chapters.files(chapters.of(here)).last
        var inChapter = screen.chapter.wordsFrom(screen.offset).toLong()
        var after = 0L
        for (index in here + 1 until pace.chapterWords.size) {
            val words = pace.chapterWords[index].toLong()
            if (index <= end) inChapter += words else after += words
        }
        return (inChapter / speed).toInt() to ((inChapter + after) / speed).toInt()
    }

    // ---- Bookmarks and pictures --------------------------------------------

    fun refreshBookmarks() {
        scope.launch {
            try {
                bookmarks = Saver.write { library.bookmarks(bookId) }.await()
            } catch (_: Exception) {
            }
        }
    }

    /** Bookmarks that fall on the pages of the screen. */
    fun marksOn(screen: Screen): List<BookmarkInfo> {
        val pages = screen.chapter
        var from = pages.pageStart(screen.firstPage)
        var to = pages.pageEnd(screen.lastPage)
        if (screen === scrolled) {
            // Scrolled text stands between the pages: what is seen starts at the saved place.
            val bottom = pages.yOf(offset) + pages.style.pageHeight
            from = offset
            to = if (bottom >= pages.height) pages.pageEnd(pages.pageCount - 1) else pages.offsetAtY(bottom.toFloat())
        }
        return bookmarks.filter {
            it.chapter.toInt() == screen.chapter.index && it.offset.toInt() in from until to
        }
    }

    /** Removes the bookmarks of the current screen, or adds one at its top. */
    fun toggleBookmark() {
        settleScroll?.invoke()
        val screen = current ?: return
        val marks = marksOn(screen)
        val targets = if (marks.isEmpty()) {
            listOf(screen.chapter.index to if (screen === scrolled) offset else screen.offset)
        } else {
            marks.map { it.chapter.toInt() to it.offset.toInt() }
        }
        change(targets)
    }

    fun removeBookmark(mark: BookmarkInfo) = change(listOf(mark.chapter.toInt() to mark.offset.toInt()))

    /** A bookmark at a place in a chapter (from selected words); nothing if one is there. */
    fun addBookmarkAt(chapter: Int, offset: Int) {
        if (bookmarks.none { it.chapter.toInt() == chapter && it.offset.toInt() == offset }) {
            change(listOf(chapter to offset))
        }
    }

    private fun change(marks: List<Pair<Int, Int>>) {
        val written = Saver.write {
            for ((chapter, offset) in marks) {
                library.toggleBookmark(bookId, chapter.toUInt(), offset.toUInt())
            }
            library.bookmarks(bookId)
        }
        scope.launch {
            try {
                bookmarks = written.await()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                error = told(failure)
            }
        }
    }

    /** What the note says to which a sign in a chapter leads; null when nothing is there. */
    suspend fun footnote(chapter: Int, from: Int): Footnote? = try {
        withContext(Dispatchers.IO) { library.footnote(bookId, chapter.toUInt(), from.toUInt()) }
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        null
    }

    /** Loads the list of pictures once, when the reader first looks at it. */
    fun loadImages() {
        if (images != null) return
        scope.launch {
            images = try {
                withContext(Dispatchers.IO) { library.images(bookId) }
            } catch (_: Exception) {
                emptyList()
            }
        }
    }

    /** Opens the book at a place inside a chapter, in characters. */
    fun goTo(chapter: Int, offset: Int) {
        val outline = outline ?: return
        if (outline.chapters.isEmpty()) return
        this.chapter = chapter.coerceIn(0, outline.chapters.size - 1)
        this.offset = offset.coerceIn(0, outline.chapters[this.chapter].length.toInt())
        show()
        save()
    }

    /**
     * Opens a chapter chosen on the map of the book, or a place that was chosen on the orbit, `from` characters into the book, and remembers
     * the page left, for "Вернуться".
     */
    fun choose(from: Long) {
        // The scroll view says where it really is before that place is left.
        settleScroll?.invoke()
        val left = LeftPage(this.chapter, offset, chosen = true)
        val (file, at) = chapters.at(from)
        goTo(file, at)
        before = left.takeIf { it.chapter != this.chapter || it.offset != offset }
        looking = before != null
    }

    /** Somebody looks around in the book: he has jumped and not read on since. */
    private var looking = false

    /**
     * Goes to a place the reader pointed at and remembers the page left, for "Вернуться". Who looks around jumps several times: until he
     * reads on, the way back leads to the page from which he set out.
     */
    fun leap(chapter: Int, offset: Int) {
        // The scroll view says where it really is before that place is left.
        settleScroll?.invoke()
        val left = before?.takeIf { looking } ?: LeftPage(this.chapter, this.offset, chosen = true)
        goTo(chapter, offset)
        before = left.takeIf { it.chapter != this.chapter || it.offset != this.offset }
        looking = before != null
    }

    /** Share of the book before the current screen, from 0 to 1. */
    fun fraction(): Float {
        val outline = outline ?: return 0f
        val start = outline.chapters.getOrNull(chapter)?.start?.toLong() ?: 0L
        return ((start + offset).toDouble() / outline.length.toLong().coerceAtLeast(1)).toFloat()
    }

    /** Title of the section being read: the nearest contents entry before it. */
    fun sectionTitle(): String {
        val outline = outline ?: return ""
        if (outline.fixedPages) return t("ui.page", "n" to chapter + 1)
        val entry = outline.toc.lastOrNull {
            it.chapter.toInt() < chapter || (it.chapter.toInt() == chapter && it.offset.toInt() <= offset)
        }
        return entry?.title ?: outline.chapters.getOrNull(chapter)?.title.orEmpty()
    }

    /**
     * Whether the text of a file begins in the middle of a chapter: the maker of the book has cut it there. That the contents lead to a place
     * further down in it changes nothing.
     */
    fun goesOn(file: Int): Boolean = file > 0 && (outline?.toc.orEmpty().firstOrNull { it.chapter.toInt() == file }?.let { it.offset > SOON } ?: true)

    /** What stands before the first chapter, a cover, a title page. */
    val isFront: Boolean get() = chapters.of(chapter) == 0 && outline?.chapters?.firstOrNull()?.let { !it.goesOn && it.number == 0u } == true

    val chapterIndex: Int get() = chapter
    val chapterOffset: Int get() = offset

    /** The page the reader can go back to. */
    var before by mutableStateOf<LeftPage?>(null)
        private set

    /** Screens turned since a place from elsewhere took that of the page to go back to. */
    private var passed = 0

    /** The page here gave way to a place from elsewhere. The way back to it stays until somebody has read on there, or puts it away. */
    private fun gaveWay(chapter: Int, offset: Int) {
        // A second such place, and nobody has read on at the first one: the page he was reading here is still the one before it.
        if (before?.chosen == false && passed == 0) return
        before = LeftPage(chapter, offset, chosen = false)
        passed = 0
    }

    private fun readOn() {
        if (before?.chosen == false && ++passed > SETTLED) before = null
    }

    /** Somebody was told here of a place from elsewhere: he was asked, or the text went there. */
    private var heard = false

    /** The place the disk had when the book was opened. */
    private var arrived = 0 to 0

    /**
     * The saved position changed elsewhere (another device or Moon+ Reader):
     * moves there and remembers the page left, for "Вернуться". `left`: what the round of the exchange says about the page here.
     */
    fun followSaved(left: PlaceLeft? = null) {
        if (!located) return
        scope.launch {
            val saved = try {
                Saver.write { library.openBook(bookId) }.await()
            } catch (_: Exception) {
                return@launch
            }
            position = saved
            if (saved.place == kept) {
                tellLate(left, ask = false)
                return@launch
            }
            learn(saved)
            if (saved.place == chapter to offset) return@launch
            gaveWay(chapter, offset)
            this@ReaderController.chapter = saved.place.first
            this@ReaderController.offset = saved.place.second
            show()
        }
    }

    /** Another place than this reader's is on the disk: it was read elsewhere. */
    private fun learn(saved: Position) {
        kept = saved.place
        unsure = false
        heard = true
    }

    /**
     * The book was opened in the middle of a round: the new place was on the disk already, and only at its end the round said which page
     * had been there before. Nobody else knows that page any more.
     */
    private fun tellLate(left: PlaceLeft?, ask: Boolean) {
        if (left != null && !heard) offerLeft(left, ask)
    }

    /** A newer position from elsewhere, waiting for the reader to say yes or no. */
    var offered by mutableStateOf<Position?>(null)
        private set

    /** Like `followSaved`, but asks first (the dialog of Moon+ on opening a book). */
    fun offerSaved(left: PlaceLeft? = null) {
        if (!located) return
        scope.launch {
            val saved = try {
                Saver.write { library.openBook(bookId) }.await()
            } catch (_: Exception) {
                return@launch
            }
            // Asked about already, or this reader's own.
            if (saved.place == kept) {
                tellLate(left, ask = true)
                return@launch
            }
            learn(saved)
            if (saved.place == chapter to offset) position = saved else offered = saved
        }
    }

    /** Where the reader was before the book opened at a position from elsewhere. */
    private var offeredBack: Pair<Int, Int>? = null

    /** The place of this device while a newer one is offered: chapter and characters in it. */
    val offeredHere: Pair<Int, Int> get() = offeredBack ?: (chapter to offset)

    /** Share of the book where this device was, when it differs from the screen. */
    var offeredFrom by mutableStateOf<Float?>(null)
        private set

    /**
     * The book opened at a position another device set while it was closed:
     * ask whether to stay there or go back to `place`. Whoever has read on there, or
     * has chosen another place himself, has answered already: he only gets the way back.
     */
    fun offerLeft(place: PlaceLeft, ask: Boolean) {
        val saved = position ?: return
        val back = place.chapter.toInt() to place.offset.toInt()
        heard = true
        if (back == chapter to offset) return
        val moved = kept != arrived
        if (ask && !moved) {
            offeredBack = back
            offeredFrom = place.percent
            offered = saved
        } else if (!moved || before == null) {
            gaveWay(back.first, back.second)
        }
    }

    /** The page of this device while the question is open: the disk has the other one. */
    val offeredPage: PlaceLeft
        get() = offeredHere.let { (chapter, offset) -> PlaceLeft(bookId, chapter.toUInt(), offset.toUInt(), offeredFrom ?: fraction()) }

    fun acceptOffered() {
        val saved = offered ?: return
        offered = null
        offeredFrom = null
        val back = offeredBack
        offeredBack = null
        // The book opened at the new position already, unless a still newer one came
        // while the question was on the screen.
        if (back != null && saved == position) return
        position = saved
        (back ?: (chapter to offset)).let { (chapter, offset) -> gaveWay(chapter, offset) }
        chapter = saved.chapter.toInt()
        offset = saved.offset.toInt()
        // It is on the disk, unless a still newer one is: then that is asked about next.
        save()
        show()
    }

    /** Stays on this page: it is saved again as the newest position everywhere. */
    fun declineOffered() {
        offered = null
        offeredFrom = null
        offeredBack?.let { (chapter, offset) ->
            offeredBack = null
            goTo(chapter, offset)
            return
        }
        // The text may have moved on since it was last reported.
        settleScroll?.invoke()
        save()
    }

    /** Title of the contents entry at a place in the book. */
    fun sectionAt(chapter: Int, offset: Int): String {
        val outline = outline ?: return ""
        val entry = outline.toc.lastOrNull {
            it.chapter.toInt() < chapter || (it.chapter.toInt() == chapter && it.offset.toInt() <= offset)
        }
        return entry?.title ?: outline.chapters.getOrNull(chapter)?.title.orEmpty()
    }

    /** Goes back to the page that was left. */
    fun goBack() {
        val left = before ?: return
        before = null
        goTo(left.chapter, left.offset)
    }

    fun forgetBack() {
        before = null
    }

    // ---- Continuous scrolling -------------------------------------------------

    /** A chapter laid out for the current page size (from the cache when it is there). */
    suspend fun chapterPages(index: Int): ChapterPages? {
        val style = style ?: return null
        val outline = outline ?: return null
        if (index !in outline.chapters.indices) return null
        return try {
            layout(index, null, style)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null
        }
    }

    val chapterCount: Int get() = outline?.chapters?.size ?: 0

    /** The screen this controller set last; the scroll view knows it set it itself. */
    var scrolled: Screen? = null
        private set

    /**
     * The scroll view stopped with `offset` of a chapter at the top: saved on
     * the device; the words passed count as read. False when this is no time for it.
     */
    fun scrolledTo(pages: ChapterPages, offset: Int, previous: ChapterPages?): Boolean {
        // While the question about a newer place is open, that one must stay on the disk.
        if (travelling || offered != null) return false
        val old = chapter to this.offset
        if (old == pages.index to offset && current?.chapter === pages) return true
        val words = when {
            pages.index == old.first && offset > old.second -> pages.wordsBetween(old.second, offset)
            pages.index == old.first + 1 && previous?.index == old.first ->
                previous.wordsFrom(old.second) + pages.wordsBetween(0, offset)
            else -> 0
        }
        val screen = Screen(pages, pages.pageAt(offset), 1)
        // The text is moved by a finger's breadth, too: only another page is one more.
        val further = current?.let { it.chapter !== pages || it.left != screen.left } ?: true
        scrolled = screen
        current = screen
        chapter = pages.index
        this.offset = offset
        looking = false
        save()
        if (further) readOn()
        account(words)
        return true
    }

    /**
     * Back to pages after scrolling: the pages before and after this one are
     * still those of the place where scrolling began, and are laid out anew.
     */
    fun returnToPages() {
        if (current != null && current === scrolled) show()
    }

    /** Opens the previous (-1) or next (+1) chapter at its start. */
    fun chapterStep(direction: Int) {
        val target = chapters.of(chapter) + direction
        if (target in 0 until chapters.count) leap(chapters.files(target).first, 0)
    }

    companion object {
        /** Longer pauses on one page are not counted as reading. */
        private const val MAX_PAGE_SECONDS = 300.0

        /** A line of the contents that leads so near to the beginning of a file still means it. */
        private const val SOON = 100u

        /** So many screens after a place from elsewhere was taken nobody goes back to the one before; the same number as on the PC. */
        private const val SETTLED = 6

        /** 1500 words a minute: beyond that pages are leafed through, not read. */
        private const val MAX_WORDS_PER_SECOND = 25.0
    }

    /**
     * Whether the other devices are being asked now. A page turned a second after the return
     * would count as read later than the chapters somebody has read elsewhere meanwhile, and
     * those would be lost everywhere without a question. So until the answer is there pages
     * give way to them; when nobody has read on, the page on the screen is read from now on,
     * as long as the reader is `here` and looks at it, or at a menu over it.
     * Without a network nobody has `answered`, and nobody knows: then pages go on giving way.
     * The next round that gets through counts them, with the time they were read at.
     */
    fun asks(on: Boolean, here: Boolean = true, answered: Boolean = true) {
        if (!on && !answered) return
        asking = on
        if (on || !unsure || !here) return
        unsure = false
        val place = kept
        write { library.confirmPosition(bookId, mark(place)) }
    }

    private fun save() {
        val (from, to) = kept to (chapter to offset)
        val sure = !asking
        kept = to
        if (from != to) unsure = !sure
        write { library.movePosition(bookId, mark(from), mark(to), sure) }
    }

    private fun write(place: () -> Position?) {
        val written = Saver.write(place)
        scope.launch {
            try {
                // Null: nothing was written over a place that came from elsewhere.
                val saved = written.await()
                if (saved == null) news() else position = saved
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                error = told(failure)
            }
        }
    }
}

private val Position.place: Pair<Int, Int> get() = chapter.toInt() to offset.toInt()

private fun mark(place: Pair<Int, Int>) = Mark(place.first.toUInt(), place.second.toUInt())
