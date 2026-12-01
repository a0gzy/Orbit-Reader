package dev.orbit.reader.reader

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import android.os.SystemClock
import dev.orbit.reader.core.BookImage
import dev.orbit.reader.core.BookmarkInfo
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.Position
import dev.orbit.reader.core.ReadingPace
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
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

/**
 * Opens a book, keeps the chapters around the reader laid out and moves
 * between screens. All state changes happen on the main thread; text layout
 * and the library run in the background.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class ReaderController(
    private val library: OrbitLibrary,
    val bookId: String,
    private val scope: CoroutineScope,
) {
    var outline by mutableStateOf<Outline?>(null)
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

    private val laidOut = HashMap<Int, ChapterPages>()
    private var generation = 0
    private var job: Job? = null
    private val saver = Dispatchers.IO.limitedParallelism(1)

    init {
        scope.launch {
            try {
                val (loaded, start) = withContext(Dispatchers.IO) {
                    library.outline(bookId) to library.openBook(bookId)
                }
                outline = loaded
                position = start
                chapter = start.chapter.toInt().coerceIn(0, (loaded.chapters.size - 1).coerceAtLeast(0))
                offset = start.offset.toInt()
                located = true
                show()
                refreshBookmarks()
                refreshPace()
            } catch (failure: Exception) {
                error = failure.message ?: failure.toString()
            }
        }
    }

    /** Called whenever the page size, the text size or the page count changes. */
    fun setViewport(style: PageStyle, columns: Int) {
        if (style == this.style && columns == this.columns) return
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
        job = scope.launch {
            try {
                val pages = layout(chapter, offset, style)
                if (turn != generation) return@launch
                val page = pages.pageAt(offset)
                settle(Screen(pages, alignLeft(pages, page), columns))
            } catch (failure: Exception) {
                if (turn == generation) error = failure.message ?: failure.toString()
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
        val target = (if (direction > 0) next else previous) ?: return false
        val left = current
        generation++
        job?.cancel()
        settle(target)
        save()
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

    /** Adds the time since the last turn (at most five minutes) and the words. */
    private fun account(words: Int) {
        val now = SystemClock.elapsedRealtime()
        val seconds = if (paused) 0.0 else ((now - since) / 1000.0).coerceAtMost(MAX_PAGE_SECONDS)
        since = now
        if (seconds <= 0.0 && words == 0) return
        scope.launch {
            try {
                withContext(saver) { library.addReading(bookId, seconds, words.toUInt()) }
            } catch (_: Exception) {
                // Statistics are a nicety; reading goes on without them.
            }
        }
        if (++turnsSincePace >= 20) {
            turnsSincePace = 0
            refreshPace()
        }
    }

    /** The app left the screen: the time until now is counted, then the clock stops. */
    fun pause() {
        if (paused) return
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

    /** Minutes left in the chapter and in the book, or null while unknown. */
    fun minutesLeft(screen: Screen): Pair<Int, Int>? {
        val pace = pace ?: return null
        if (pace.wordsPerMinute <= 0) return null
        val inChapter = screen.chapter.wordsFrom(screen.offset)
        var inBook = inChapter.toLong()
        for (index in screen.chapter.index + 1 until pace.chapterWords.size) {
            inBook += pace.chapterWords[index].toLong()
        }
        val speed = pace.wordsPerMinute
        return inChapter / speed to (inBook / speed).toInt()
    }

    // ---- Bookmarks and pictures --------------------------------------------

    private fun refreshBookmarks() {
        scope.launch {
            try {
                bookmarks = withContext(saver) { library.bookmarks(bookId) }
            } catch (_: Exception) {
            }
        }
    }

    /** Bookmarks that fall on the pages of the screen. */
    fun marksOn(screen: Screen): List<BookmarkInfo> {
        val from = screen.chapter.pageStart(screen.firstPage)
        val to = screen.chapter.pageEnd(screen.lastPage)
        return bookmarks.filter {
            it.chapter.toInt() == screen.chapter.index && it.offset.toInt() in from until to
        }
    }

    /** Removes the bookmarks of the current screen, or adds one at its top. */
    fun toggleBookmark() {
        val screen = current ?: return
        val marks = marksOn(screen)
        val targets = if (marks.isEmpty()) {
            listOf(screen.chapter.index to screen.offset)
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
        scope.launch {
            try {
                bookmarks = withContext(saver) {
                    for ((chapter, offset) in marks) {
                        library.toggleBookmark(bookId, chapter.toUInt(), offset.toUInt())
                    }
                    library.bookmarks(bookId)
                }
            } catch (failure: Exception) {
                error = failure.message ?: failure.toString()
            }
        }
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

    /** Opens the book at a share of its whole text, from 0 to 1. */
    fun goToFraction(fraction: Float) {
        val outline = outline ?: return
        val target = (fraction.coerceIn(0f, 1f).toDouble() * outline.length.toLong()).toLong()
        val index = outline.chapters.indexOfLast { it.start.toLong() <= target }.coerceAtLeast(0)
        goTo(index, (target - outline.chapters[index].start.toLong()).toInt())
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
        val entry = outline.toc.lastOrNull {
            it.chapter.toInt() < chapter || (it.chapter.toInt() == chapter && it.offset.toInt() <= offset)
        }
        return entry?.title ?: outline.chapters.getOrNull(chapter)?.title.orEmpty()
    }

    val chapterIndex: Int get() = chapter
    val chapterOffset: Int get() = offset

    /** Where the reader was before a position came from another device. */
    var before by mutableStateOf<Pair<Int, Int>?>(null)
        private set

    /**
     * The saved position changed elsewhere (another device or Moon+ Reader):
     * moves there and remembers the page left, for "Вернуться".
     */
    fun followSaved() {
        if (!located) return
        scope.launch {
            val saved = try {
                withContext(saver) { library.openBook(bookId) }
            } catch (_: Exception) {
                return@launch
            }
            position = saved
            val target = saved.chapter.toInt() to saved.offset.toInt()
            if (target == chapter to offset) return@launch
            before = chapter to offset
            this@ReaderController.chapter = target.first
            this@ReaderController.offset = target.second
            show()
        }
    }

    /** A newer position from elsewhere, waiting for the reader to say yes or no. */
    var offered by mutableStateOf<Position?>(null)
        private set

    /** Like `followSaved`, but asks first (the dialog of Moon+ on opening a book). */
    fun offerSaved() {
        if (!located) return
        scope.launch {
            val saved = try {
                withContext(saver) { library.openBook(bookId) }
            } catch (_: Exception) {
                return@launch
            }
            if (saved.chapter.toInt() to saved.offset.toInt() == chapter to offset) {
                position = saved
                return@launch
            }
            offered = saved
        }
    }

    /** Where the reader was before the book opened at a position from elsewhere. */
    private var offeredBack: Pair<Int, Int>? = null

    /** Share of the book where this device was, when it differs from the screen. */
    var offeredFrom by mutableStateOf<Float?>(null)
        private set

    /**
     * The book opened at a position another device set while it was closed:
     * ask whether to stay there or go back to `place`.
     */
    fun offerLeft(place: dev.orbit.reader.core.PlaceLeft, ask: Boolean) {
        val saved = position ?: return
        val back = place.chapter.toInt() to place.offset.toInt()
        if (back == chapter to offset) return
        if (ask) {
            offeredBack = back
            offeredFrom = place.percent
            offered = saved
        } else {
            before = back
        }
    }

    fun acceptOffered() {
        val saved = offered ?: return
        offered = null
        offeredFrom = null
        if (offeredBack != null) {
            // Already there: the book opened at the new position.
            offeredBack = null
            return
        }
        position = saved
        before = chapter to offset
        chapter = saved.chapter.toInt()
        offset = saved.offset.toInt()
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
        scope.launch {
            try {
                position = withContext(saver) {
                    library.setPosition(bookId, chapter.toUInt(), offset.toUInt())
                }
            } catch (_: Exception) {
            }
        }
    }

    /** Title of the contents entry at a place in the book. */
    fun sectionAt(chapter: Int, offset: Int): String {
        val outline = outline ?: return ""
        val entry = outline.toc.lastOrNull {
            it.chapter.toInt() < chapter || (it.chapter.toInt() == chapter && it.offset.toInt() <= offset)
        }
        return entry?.title ?: outline.chapters.getOrNull(chapter)?.title.orEmpty()
    }

    /** Goes back to the page left by `followSaved`. */
    fun goBack() {
        val (chapter, offset) = before ?: return
        before = null
        goTo(chapter, offset)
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
     * the device; the words passed count as read.
     */
    fun scrolledTo(pages: ChapterPages, offset: Int, previous: ChapterPages?) {
        val old = chapter to this.offset
        if (old == pages.index to offset && current?.chapter === pages) return
        val words = when {
            pages.index == old.first && offset > old.second -> pages.wordsBetween(old.second, offset)
            pages.index == old.first + 1 && previous?.index == old.first ->
                previous.wordsFrom(old.second) + pages.wordsBetween(0, offset)
            else -> 0
        }
        val screen = Screen(pages, pages.pageAt(offset), 1)
        scrolled = screen
        current = screen
        chapter = pages.index
        this.offset = offset
        save()
        account(words)
    }

    /** Opens the previous (-1) or next (+1) chapter at its start. */
    fun chapterStep(direction: Int) {
        val outline = outline ?: return
        val target = chapter + direction
        if (target in outline.chapters.indices) goTo(target, 0)
    }

    companion object {
        /** Longer pauses on one page are not counted as reading. */
        private const val MAX_PAGE_SECONDS = 300.0
    }

    private fun save() {
        val (savedChapter, savedOffset) = chapter to offset
        scope.launch {
            try {
                position = withContext(saver) {
                    library.setPosition(bookId, savedChapter.toUInt(), savedOffset.toUInt())
                }
            } catch (failure: Exception) {
                error = failure.message ?: failure.toString()
            }
        }
    }
}
