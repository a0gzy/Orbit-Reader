package dev.orbit.reader.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.localDay
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.TileBook
import dev.orbit.reader.reader.chaptersOf
import dev.orbit.reader.stats.DONE
import dev.orbit.reader.stats.before
import dev.orbit.reader.stats.rememberCover
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * What the settings show of the reader's own books: his page, his cover in every light, his days beside a goal. It is only looked at, nothing is
 * opened by it. It comes one after the other, the books first: what is not known yet is null, and nobody states anything about it.
 */
@Stable
internal class Opened {
    var books by mutableStateOf<List<BookCard>>(emptyList())
        private set
    /** The books are known, even if there is not a single one. */
    var known by mutableStateOf(false)
        private set
    private var last by mutableStateOf<String?>(null)
    /** A piece of the book that is read, or of a letter of our own where there is none. */
    var sample by mutableStateOf<Sample?>(null)
        private set
    /** Measured words a minute; null before anything was measured. */
    var pace by mutableStateOf<Int?>(null)
        private set
    /** Minutes of the last two weeks, with `today` at the end. */
    var days by mutableStateOf<List<Float>?>(null)
        private set
    var today: LocalDate by mutableStateOf(LocalDate.now())
        private set

    /** The book that is read. */
    val read: BookCard? get() = books.firstOrNull { it.id == last }

    /** The one whose light is on: hung into the sky by hand (`sky`), or read last, or any that was begun, as in the library. */
    fun lit(sky: String): BookCard? =
        books.firstOrNull { it.id == sky } ?: read ?: books.filter { it.started && it.percent < DONE }.maxByOrNull { it.updatedAt } ?: books.maxByOrNull { it.updatedAt }

    suspend fun load(library: OrbitLibrary) {
        val (all, id) = withContext(Dispatchers.IO) { runCatching { library.books() }.getOrDefault(emptyList()) to runCatching { library.lastBook() }.getOrNull() }
        books = all
        last = id
        known = true
        val now = LocalDate.now()
        val seconds = withContext(Dispatchers.IO) { runCatching { library.readingStreak(localDay(now), false).days.associate { it.date to it.seconds } }.getOrDefault(emptyMap()) }
        today = now
        days = (DAYS - 1 downTo 0).map { back -> ((seconds[localDay(now.minusDays(back.toLong()))] ?: 0.0) / 60).toFloat() }
        val book = read
        val (piece, speed) = withContext(Dispatchers.IO) { if (book == null) null to null else pieceOf(library, book.id) }
        pace = speed
        sample = piece ?: OWN_SAMPLE
    }

    companion object {
        const val DAYS = 14

        /** Without a library: only the page of our own. */
        fun none() = Opened().apply {
            known = true
            sample = OWN_SAMPLE
        }
    }
}

/** The text at the place of the reader, and his speed. */
private fun pieceOf(library: OrbitLibrary, book: String): Pair<Sample?, Int?> {
    val map = runCatching { library.bookMap(book, false) }.getOrNull() ?: return null to null
    val outline = runCatching { library.outline(book) }.getOrNull() ?: return null to map.wordsPerMinute.takeIf { it > 0 }
    // The map counts chapters, and texts are asked for by files.
    val chapters = chaptersOf(outline)
    val (at, offset) = chapters.at(map.before(map.chapter.toInt(), map.within))
    // A title page or a picture has nothing to show: the next chapters have.
    val sample = (at until minOf(at + 6, outline.chapters.size)).firstNotNullOfOrNull { file ->
        val chapter = chapters.of(file)
        val piece = runCatching { library.chapter(book, file.toUInt()) }.getOrNull()?.let {
            val within = if (file == at) offset / outline.chapters[file].length.toFloat().coerceAtLeast(1f) else 0f
            sampleOf(it.title, it.text, within)?.let { piece -> piece.copy(title = outline.chapters[file].title, opens = piece.opens && it.opens, heading = it.title) }
        }
        val before = map.chapters.take(chapter).sumOf { it.words.toLong() }.toFloat()
        val all = map.chapters.sumOf { it.words.toLong() }.coerceAtLeast(1L).toFloat()
        piece?.copy(from = before / all, to = (before + map.chapters[chapter].words.toLong()) / all)
    }
    return sample to map.wordsPerMinute.takeIf { it > 0 }
}

/** `news`: bumped when something came from other devices. */
@Composable
internal fun rememberOpened(library: OrbitLibrary?, news: Int = 0): Opened {
    val opened = remember(library) { if (library == null) Opened.none() else Opened() }
    LaunchedEffect(opened, news) { if (library != null) opened.load(library) }
    return opened
}

/** The same book for the small pictures of the lights. */
@Composable
internal fun tileBook(settings: Settings, opened: Opened): TileBook {
    val tints = LocalTints.current
    val lit = opened.lit(settings.skyBook)
    val cover = rememberCover(lit?.coverPath, 64.dp)
    // Without a single book the pictures still show what a light is like: a book in the middle of its way.
    return TileBook(
        if (lit != null) tints.of(lit.id).palette else settings.lampPalette, cover.picture, lit?.percent ?: 0.38f,
        opened.books.filter { it.id != lit?.id }.take(7).map { tints.of(it.id).palette },
        known = opened.known && (cover.picture != null || !cover.expected),
    )
}
