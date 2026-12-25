package dev.orbit.reader.stats

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.BookEdit
import dev.orbit.reader.core.BookInfo
import dev.orbit.reader.core.BookReport
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.told
import dev.orbit.reader.library.asEdit
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.fittingTitle
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.grouped
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

// The head of the page about a book: under its orbit, or beside it, the name in the light of its lamp, what the reader himself says of
// it with stars and a heart, and the way into it.

/** What the reader says about a book, and what its file tells. Without an entry on the shelf there is nothing to say. */
@Stable
internal class BookNote(
    private val library: OrbitLibrary, private val id: String, private val scope: CoroutineScope,
    /** The shelf has to be read anew. */
    private val changed: () -> Unit, private val failed: (String) -> Unit,
) {
    var info by mutableStateOf<BookInfo?>(null)
        private set
    val card: BookCard? get() = info?.card

    suspend fun load() {
        info = withContext(Dispatchers.IO) { runCatching { library.bookInfo(id) }.getOrNull() }
    }

    /** The same star again takes the stars away. */
    fun rate(stars: Int) = write { it.copy(rating = (if (it.rating.toInt() == stars) 0 else stars).toUByte()) }
    fun like() = write { it.copy(favorite = !it.favorite) }

    /** Two quick presses are written one after the other, or the first one could win. */
    private val turn = Mutex()

    private fun write(change: (BookEdit) -> BookEdit) {
        val was = info ?: return
        val edit = change(was.card.asEdit())
        // Seen at once, and written beside the screen; also when the page is left in the same moment.
        info = was.copy(card = was.card.copy(rating = edit.rating, favorite = edit.favorite))
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            withContext(NonCancellable) {
                val done = turn.withLock { withContext(Dispatchers.IO) { runCatching { library.editBook(id, edit) } } }
                done.onSuccess { changed() }.onFailure {
                    info = was
                    failed(t("app.charts.book.not.saved", "why" to told(it)))
                }
            }
        }
    }
}

/** The words of the button that leads into a book, the same as in the library. */
internal fun readingWords(percent: Float): String = if (percent >= DONE) t("ui.again") else if (percent > 0f) t("ui.go.on") else t("ui.begin")

/** The last page is never left, so a finished book stands a little before its end, as on the shelf. */
internal val BookReport.finished: Boolean get() = percent >= DONE

/** The sizes a name may have, the largest first: in sp, and in how many lines. */
private val PHONE_NAMES = listOf(42f to 1, 36f to 2, 31f to 2, 27f to 3, 23f to 4, 20f to 5)
private val TABLET_NAMES = listOf(66f to 1, 58f to 2, 50f to 2, 43f to 3, 36f to 3, 30f to 4, 25f to 5)
private val PANE_NAMES = listOf(46f to 1, 40f to 2, 34f to 2, 29f to 3, 24f to 4, 21f to 5)

/**
 * The name of a book under or beside its orbit, who wrote it and where it belongs, and the way into it; no button when
 * it cannot be opened. The same on its own page and on that of the first days.
 */
@Composable
internal fun BookTitle(
    book: BookReport, room: Room, read: (() -> Unit)?,
    /** On the page of the book: its stars and its heart. */
    note: BookNote? = null,
    /** It stands in a column of a page, or on a low screen, and not on a page of its own. */
    inside: Boolean = false,
) {
    val phone = room == Room.Phone
    val align = if (phone) TextAlign.Center else TextAlign.Start
    val name = bookName(note?.card?.title ?: book.title, note?.card?.series ?: book.series, book.number)
    Column(Modifier.fillMaxWidth(), horizontalAlignment = if (phone) Alignment.CenterHorizontally else Alignment.Start) {
        BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = if (phone) Alignment.TopCenter else Alignment.TopStart) {
            val (letters, lines) = fittingTitle(name.title, maxWidth, if (phone) PHONE_NAMES else if (inside) PANE_NAMES else TABLET_NAMES) { titleLetters(it, line = it * 1.08f) }
            Words(tied(name.title), letters, Modifier.semantics { heading() }, align, lines) { title }
        }
        Spacer(Modifier.height(if (phone) 7.dp else 12.dp))
        // Each has a line of its own, or a lonely "1" would stand on the second.
        val lines = listOf(book.author, name.place()).filter { it.isNotEmpty() }
        for (line in lines) Words(line, sayLetters(if (phone) 15.5f else 16.5f), align = align, maxLines = 2) { quiet }
        if (note?.card != null) NoteRow(note, Modifier.padding(top = if (phone) 2.dp else 8.dp).offset(x = if (phone) 0.dp else (-11).dp))
        if (read == null) return@Column
        Spacer(Modifier.height(if (note?.card != null) 8.dp else if (phone) 16.dp else 20.dp))
        MainButton(readingWords(book.percent), action = read)
    }
}

/** Five stars and a heart. */
@Composable
private fun NoteRow(note: BookNote, modifier: Modifier) {
    val card = note.card ?: return
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Stars(card.rating.toInt(), Modifier.weight(1f, fill = false), set = note::rate)
        Spacer(Modifier.width(6.dp))
        Heart(card.favorite, note::like)
    }
}

/** Stars to be pressed: the one that is pressed and all before it light up. Each has the room of a finger, or its fifth of what there is. */
@Composable
internal fun Stars(rating: Int, modifier: Modifier = Modifier, size: Dp = 27.dp, set: (Int) -> Unit) {
    Row(modifier.semantics { stateDescription = if (rating == 0) t("app.charts.stars.none.spoken") else t("app.charts.stars.spoken", "n" to rating) }) {
        for (star in 1..5) {
            val on = star <= rating
            Box(
                Modifier
                    .weight(1f, fill = false)
                    .size(TOUCH)
                    .clip(CircleShape)
                    .clickable(role = Role.Button, onClickLabel = if (star == rating) t("app.charts.stars.off.spoken") else t("app.charts.stars.set.spoken", "n" to star)) { set(star) }
                    .semantics { contentDescription = t("app.charts.stars.one.spoken", "n" to star) },
                contentAlignment = Alignment.Center
            ) { Sign(Signs.STAR, size = size, line = 1.7f, filled = on) { if (on) soft else if (eink) text else quiet.copy(alpha = 0.6f) } }
        }
    }
}

/** The heart of a favourite. */
@Composable
internal fun Heart(on: Boolean, press: () -> Unit) {
    Box(
        Modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(role = Role.Checkbox, onClickLabel = if (on) t("ui.favorite.off") else t("app.charts.favorite.add.spoken"), onClick = press)
            .semantics { contentDescription = t("ui.group.favorites"); stateDescription = if (on) t("app.charts.favorite.is.spoken") else t("app.charts.favorite.not.spoken") },
        contentAlignment = Alignment.Center
    ) { Sign(Signs.HEART, size = 27.dp, line = 1.7f, filled = on) { if (on) lamp else if (eink) text else quiet.copy(alpha = 0.75f) } }
}

// ---- What the numbers say.

/** A strong number and what it counts. */
internal data class BookFact(val value: String, val about: String)

/**
 * The three numbers a book is told with, by where the reader is in it. `whole`: minutes for all of it, `left`: for what is left, 0 when
 * nobody knows them.
 */
internal fun bookFacts(book: BookReport, chapters: Int, whole: Int, left: Int): List<BookFact> = buildList {
    val read = book.seconds >= 60
    val days = book.activeDays.toInt()
    // Reading from before the days were counted has no days: "in 8 days" would be too few.
    if (read) add(BookFact(duration(book.seconds), if (days > 0 && book.undatedSeconds < 60) many("app.charts.over.days", days) else t("ui.done")))
    if (!book.finished && left > 0 && (read || book.percent > 0f)) add(BookFact(roughDuration(left), t("ui.left")))
    if (chapters > 1 && (!read || book.finished)) add(countedFact(many("ui.chapters", chapters), chapters))
    if (whole > 0 && !read && book.percent <= 0f) add(BookFact(roughDuration(whole), t("app.charts.book.time.whole")))
    val speed = toldSpeed(book.seconds, book.wordsPerMinute)
    if (speed > 0) add(BookFact(many("ui.words", speed), t("app.charts.book.words.minute")))
}.take(3)

/** "34 главы" taken apart: the number is the strong one, and its word tells what it counts. */
private fun countedFact(said: String, count: Int): BookFact = BookFact("$count", said.replaceFirst(grouped(count.toLong()), "").trim())

/** The numbers of a book in a row under its button, or in a column beside its orbit. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BookFacts(facts: List<BookFact>, column: Boolean, modifier: Modifier = Modifier) {
    if (facts.isEmpty()) return
    val fact: @Composable (BookFact, Modifier) -> Unit = { it, place ->
        Column(place.semantics(mergeDescendants = true) {}, horizontalAlignment = if (column) Alignment.Start else Alignment.CenterHorizontally) {
            Words(it.value, figureLetters(if (column) 38f else 27f), maxLines = 1, softWrap = false) { title }
            Words(it.about, sayLetters(if (column) 15f else 13.5f), maxLines = 1, softWrap = false) { if (dark) soft else quiet }
        }
    }
    if (column) Column(modifier, verticalArrangement = Arrangement.spacedBy(14.dp)) { for (one in facts) fact(one, Modifier) }
    // Large letters: what has no room beside the others goes below.
    else FlowRow(modifier.fillMaxWidth(), Arrangement.SpaceEvenly, Arrangement.spacedBy(10.dp)) { for (one in facts) fact(one, Modifier.padding(horizontal = 6.dp)) }
}

// ---- What the book is about.

private const val SHORT = 6

/** The words of the publisher, cut after a few lines until somebody wants them all, and the tags of the reader. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BookAbout(card: BookCard, edit: (() -> Unit)?) {
    val text = card.description.trim()
    if (text.isEmpty() && card.tags.isEmpty()) return
    var whole by rememberSaveable(card.id) { mutableStateOf(false) }
    var long by remember(card.id, text) { mutableStateOf(false) }
    Section(t("app.charts.book.about")) {
        if (text.isNotEmpty()) {
            val letters = sayLetters(16f, FontWeight.Medium, 24f)
            Text(
                text, Modifier.widthIn(max = 680.dp), style = letters, color = LocalInks.current.text, maxLines = if (whole) Int.MAX_VALUE else SHORT,
                overflow = TextOverflow.Ellipsis, onTextLayout = { if (!whole) long = it.hasVisualOverflow }
            )
            if (long && !whole) SignWords(Signs.DOWN, t("app.charts.book.about.whole.button"), Modifier.offset(x = (-8).dp)) { whole = true }
        }
        if (card.tags.isNotEmpty()) FlowRow(Modifier.padding(top = 12.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
            for (tag in card.tags) Tag(tag, edit)
        }
    }
}

/** A tag; a press leads to where it can be changed. */
@Composable
private fun Tag(words: String, press: (() -> Unit)?) {
    val shape = RoundedCornerShape(16.dp)
    Box(
        Modifier
            .ground(shape) { if (eink) room else well.copy(alpha = 0.7f) }
            .clip(shape)
            .then(if (press == null) Modifier else Modifier.clickable(role = Role.Button, onClickLabel = t("app.charts.book.tag.edit.spoken"), onClick = press))
            .padding(horizontal = 13.dp, vertical = 6.dp),
    ) { Words(words, sayLetters(14f), maxLines = 1) { if (eink) text else soft } }
}
