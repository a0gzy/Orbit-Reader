package dev.orbit.reader.reader

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.Position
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
        val pages = withContext(Dispatchers.Default) {
            val content = withContext(Dispatchers.IO) { library.chapter(bookId, index.toUInt()) }
            ChapterPages.build(index, content, style, anchor)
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
        generation++
        job?.cancel()
        settle(target)
        save()
        return true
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
