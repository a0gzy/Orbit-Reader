package dev.orbit.reader.library

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.BookEdit
import dev.orbit.reader.core.BookInfo
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ShelfNames
import dev.orbit.reader.data.told
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.coverFilter
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.Say
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.grouped
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.DrawnCover
import dev.orbit.reader.stats.Stars
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.rememberCover
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.abs
import kotlin.math.floor
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What can be changed about a book, as it stands now. */
internal fun BookCard.asEdit(): BookEdit =
    BookEdit(title, author, series.orEmpty(), seriesIndex?.let(::numberTyped).orEmpty(), tags.joinToString(", "), favorite, category, rating)

/** The number of a volume as one types it: exactly as it is, with the sign that the language has before the tenths, and without the blanks that make a large figure easier to read. */
internal fun numberTyped(index: Float): String = if (index == floor(index)) index.toLong().toString() else index.toString().replace('.', decimal(0.5)[1])

/** Words with the cursor behind the last of them. */
private fun atEnd(text: String) = TextFieldValue(text, TextRange(text.length))

/** What was typed into the fields; read by them alone, so a letter in one does not compose the others anew. */
@Stable
private class Draft(was: BookEdit) {
    var title by mutableStateOf(was.title)
    var author by mutableStateOf(atEnd(was.author))
    var series by mutableStateOf(atEnd(was.series))
    var number by mutableStateOf(was.seriesIndex)
    var tags by mutableStateOf(atEnd(was.tags))
    var favorite by mutableStateOf(was.favorite)
    var category by mutableStateOf(atEnd(was.category))
    var stars by mutableStateOf(was.rating.toInt())

    val edit get() = BookEdit(
        title.trim(), author.text.trim(), series.text.trim(), number.trim(), namesIn(tags.text).joinToString(", "), favorite, category.text.trim(), stars.toUByte()
    )
    /** The same before anything was typed: a blank too many in what the file says is no change of the reader. */
    private val before = edit
    val changes: List<String> get() = changesOf(before, edit)
}

/** What was changed, as it is called on the page. All of it stands inside a sentence. */
internal fun changesOf(was: BookEdit, now: BookEdit): List<String> = listOfNotNull(
    if (was.title != now.title) t("app.library.info.title.in") else null, if (was.author != now.author) t("app.library.info.author.in") else null,
    if (was.series != now.series) t("app.library.info.series.in") else null, if (was.seriesIndex != now.seriesIndex) t("app.library.info.number.in") else null,
    if (was.tags != now.tags) t("app.library.info.tags.in") else null, if (was.favorite != now.favorite) t("app.library.info.favorite.in") else null,
    if (was.category != now.category) t("app.library.info.category.in") else null, if (was.rating != now.rating) t("app.library.info.rating.in") else null,
)

/**
 * The information of a book in a drawer: title, author, series with its number, tags, favourites with a category, stars, and below what
 * its file tells. What was changed takes the place of the words in the file only where it differs from them. `saved` comes after it is
 * written, when the drawer is closed already.
 */
@Composable
fun BookInfoDialog(library: OrbitLibrary, id: String, close: () -> Unit, saved: () -> Unit) {
    val scope = rememberCoroutineScope()
    var info by remember(id) { mutableStateOf<BookInfo?>(null) }
    var names by remember(id) { mutableStateOf<ShelfNames?>(null) }
    var failure by remember(id) { mutableStateOf<String?>(null) }
    LaunchedEffect(id) {
        val answer = withContext(Dispatchers.IO) { runCatching { library.bookInfo(id) to library.shelfNames() } }
        answer.onSuccess { (book, used) ->
            names = used
            info = book
        }.onFailure { failure = told(it) }
    }
    val book = info
    if (book == null) {
        // It takes a moment; only when it does not come something is said.
        failure?.let { Question(t("app.library.info.failed"), t("app.library.info.failed.button"), close, close, no = null) { Words(it, sayLetters(15.5f, FontWeight.Medium)) } }
        return
    }
    val draft = remember(book) { Draft(book.card.asEdit()) }
    var saving by remember(book) { mutableStateOf(false) }
    var asking by remember(book) { mutableStateOf(false) }
    fun save() {
        // Nothing was changed: there is nothing to write, and nobody has to ask Dropbox.
        if (draft.changes.isEmpty()) return close()
        saving = true
        failure = null
        // Whoever closes the drawer in the same moment has pressed the button all the same.
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            withContext(NonCancellable) {
                val done = withContext(Dispatchers.IO) { runCatching { library.editBook(id, draft.edit) } }
                saving = false
                done.onSuccess {
                    close()
                    saved()
                }.onFailure { failure = told(it) }
            }
        }
    }
    // A press beside the drawer is quickly done, and what was typed would be gone.
    Drawer(t("app.library.info"), { if (draft.changes.isEmpty()) close() else asking = true }, wide = 460.dp) {
        val typing = remember { mutableStateOf<NameField?>(null) }
        BoxWithConstraints(Modifier.weight(1f, fill = false)) {
            // Above the keyboard of a phone that lies there is room for the field and the names it may take, and for nothing else.
            val low = maxHeight < 230.dp
            Column {
                Page(draft, book, names, typing, Modifier.weight(1f, fill = false))
                Offered(typing.value)
                failure?.let { Words(it, sayLetters(14.5f), Modifier.padding(start = 24.dp, end = 24.dp, top = 4.dp)) { wrong } }
                if (!low || typing.value == null) Row(
                    Modifier.fillMaxWidth().padding(start = 14.dp, end = 20.dp, top = 6.dp, bottom = 14.dp), Arrangement.End, Alignment.CenterVertically
                ) {
                    PlainButton(t("app.library.info.cancel.button"), colour = { quiet }, action = close)
                    Spacer(Modifier.width(6.dp))
                    LampButton(t("app.library.info.save.button"), high = 48.dp, large = false, enabled = !saving, action = ::save)
                }
            }
        }
    }
    if (asking) Question(t("app.library.info.ask"), t("app.library.info.save.button"), { asking = false; save() }, { asking = false }, no = t("app.library.info.ask.back.button")) {
        Words(t("app.library.info.ask.changed", "names" to listed(draft.changes)), sayLetters(15.5f, FontWeight.Medium, 22f))
        // Not beside the two answers: on a small phone three of them have no room in one line.
        PlainButton(t("app.library.info.ask.drop.button"), Modifier.padding(top = 6.dp).offset(x = (-14).dp), colour = { if (eink) text else soft }) {
            asking = false
            close()
        }
    }
}

/** Everything about the book, one below the other. */
@Composable
private fun Page(draft: Draft, book: BookInfo, names: ShelfNames?, typing: MutableState<NameField?>, modifier: Modifier) {
    val scroll = rememberScrollState()
    Column(modifier.fades(scroll).verticalScroll(scroll).padding(start = 24.dp, end = 24.dp, bottom = 18.dp)) {
        Opinion(draft, book.card, names, typing)
        Spacer(Modifier.height(18.dp))
        Fields(draft, book, names, typing)
        About(book)
    }
    // The keyboard comes after the finger and takes half of the room: the field is brought into sight with its name once more then.
    val field = typing.value
    val density = LocalDensity.current
    LaunchedEffect(field, scroll.viewportSize) { field?.show(density.fade(scroll.viewportSize)) }
}

/** How high the edge is where a page of this height fades away. */
private fun Density.fade(high: Int): Float = 22.dp.toPx().coerceAtMost(high / 8f)

/** What goes on above or below fades into the sheet instead of being cut through the middle of a line; on e-ink a thin line says the same. */
@Composable
private fun Modifier.fades(scroll: ScrollState): Modifier {
    val look = LocalLook.current
    return drawWithContent {
        drawContent()
        val c = look.now
        val high = fade(scroll.viewportSize)
        fun edge(from: Float, to: Float) {
            if (c.eink) drawLine(c.text, Offset(0f, from), Offset(size.width, from), 1.dp.toPx())
            else drawRect(Brush.verticalGradient(listOf(c.shelf, c.shelf.copy(alpha = 0f)), from, to), Offset(0f, minOf(from, to)), Size(size.width, abs(to - from)))
        }
        if (scroll.canScrollBackward) edge(0f, high)
        if (scroll.canScrollForward) edge(size.height, size.height - high)
    }
}

/** What the reader himself thinks of the book, beside its cover: the stars, the heart, and the shelf of his favourites it belongs to. */
@Composable
private fun Opinion(draft: Draft, card: BookCard, names: ShelfNames?, typing: MutableState<NameField?>) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        CardCover(card, 92.dp)
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Stars(draft.stars, Modifier.offset(x = (-9).dp)) { draft.stars = if (draft.stars == it) 0 else it }
            Favourite(draft.favorite) { draft.favorite = !draft.favorite }
        }
    }
    if (!draft.favorite && draft.category.text.isEmpty()) return
    Spacer(Modifier.height(12.dp))
    val category = remember(draft, names) {
        // Whoever writes down a category means a favourite.
        NameField(names?.categories.orEmpty(), false, { draft.category }) { draft.category = it; if (it.text.isNotBlank()) draft.favorite = true }
    }
    NameInput(category, typing, t("app.library.info.category"), hint = t("app.library.info.category.hint"))
}

/** The cover of a book on the shelf, or the drawn one in its colours. */
@Composable
internal fun CardCover(card: BookCard, width: Dp, modifier: Modifier = Modifier) {
    val c = LocalLook.current.goal
    val shape = RoundedCornerShape(3.dp)
    val cover = rememberCover(card.coverPath, width)
    val room = modifier.size(width, width * 1.5f).clip(shape).background(c.floor).border(1.dp, if (c.eink) c.text else c.text.copy(alpha = 0.18f), shape)
    if (cover.picture != null) Image(cover.picture, null, room, contentScale = ContentScale.Crop, colorFilter = coverFilter(c.eink))
    else if (!cover.expected) DrawnCover(remember(card) { bookOf(card) }, room)
    else Spacer(room)
}

@Composable
private fun Fields(draft: Draft, book: BookInfo, names: ShelfNames?, typing: MutableState<NameField?>) {
    val next = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Next)
    val author = remember(draft, names) { NameField(names?.authors.orEmpty(), false, { draft.author }) { draft.author = it } }
    val series = remember(draft, names) { NameField(names?.series.orEmpty(), false, { draft.series }) { draft.series = it } }
    val tags = remember(draft, names) { NameField(names?.tags.orEmpty(), true, { draft.tags }) { draft.tags = it } }
    val title = remember(draft) { NameField() }
    val number = remember(draft) { NameField() }
    Field(
        // A long title is seen as a whole, but a line of its own it does not begin.
        draft.title, { draft.title = it.replace("\n", " ") }, Modifier.typed(title, typing),
        label = t("app.library.info.title"), hint = book.fileTitle, about = inFile(draft.title, book.fileTitle), single = false, options = next
    )
    Spacer(Modifier.height(14.dp))
    NameInput(author, typing, t("app.library.info.author"), hint = book.fileAuthor, about = inFile(draft.author.text, book.fileAuthor))
    Spacer(Modifier.height(14.dp))
    Row(verticalAlignment = Alignment.Top) {
        NameInput(series, typing, t("app.library.info.series"), Modifier.weight(1f))
        Spacer(Modifier.width(10.dp))
        Field(
            draft.number, { draft.number = it }, Modifier.width(88.dp).typed(number, typing),
            label = t("app.library.info.number"), options = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Next)
        )
    }
    Spacer(Modifier.height(14.dp))
    NameInput(tags, typing, t("app.library.info.tags"), options = KeyboardOptions(imeAction = ImeAction.Done))
}

@Composable
private fun Favourite(on: Boolean, press: () -> Unit) {
    Row(
        Modifier
            .offset(x = (-8).dp)
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.Checkbox, onClick = press)
            .height(48.dp)
            .padding(start = 9.dp, end = 14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Sign(Signs.HEART, size = 26.dp, line = 1.7f, filled = on) { if (on) lamp else if (eink) text else quiet }
        Spacer(Modifier.width(12.dp))
        Words(if (on) t("app.library.book.liked") else t("app.library.info.like"), sayLetters(16f))
    }
}

/** "В файле: …" under a field that was changed. */
private fun inFile(value: String, file: String): String? = if (value.trim() != file && file.isNotBlank() && value.isNotBlank()) t("app.library.info.file.says", "text" to file) else null

// ---- Names that were used before.

/** A field of the page, and the names used on the shelf already that it takes; in a `list` they are parted by commas. */
@Stable
private class NameField(
    val names: List<String> = emptyList(), val list: Boolean = false, val value: () -> TextFieldValue = { TextFieldValue() }, val put: (TextFieldValue) -> Unit = {},
) {
    val view = BringIntoViewRequester()
    var size = IntSize.Zero

    /** Scrolls it into sight with some `air`, for at the edges the page fades away. */
    suspend fun show(air: Float) = view.bringIntoView(Rect(0f, -air / 2, size.width.toFloat(), size.height + air))
}

private fun Modifier.typed(field: NameField, typing: MutableState<NameField?>) = bringIntoViewRequester(field.view)
    .onSizeChanged { field.size = it }
    .onFocusChanged { if (it.hasFocus) typing.value = field else if (typing.value === field) typing.value = null }

@Composable
private fun NameInput(
    field: NameField, typing: MutableState<NameField?>, label: String, modifier: Modifier = Modifier, hint: String = "", about: String? = null,
    options: KeyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Next),
) = Field(field.value(), field.put, modifier.typed(field, typing), label = label, hint = hint, about = about, options = options)

/** The names in a list with commas, whatever blanks and commas too many stand there. */
internal fun namesIn(text: String): List<String> = text.split(',').map { it.trim() }.filter { it.isNotEmpty() }

/** What stands in a field, cut where the cursor is: the names before it, the piece of one that is typed there, and the names behind it. */
private class Typed(val before: List<String>, val piece: String, val after: List<String>)

private fun typed(names: List<String>, value: String, list: Boolean, cursor: Int): Typed {
    val from = if (list) value.lastIndexOf(',', cursor - 1) + 1 else 0
    val to = if (list) value.indexOf(',', cursor).let { if (it < 0) value.length else it } else value.length
    val here = value.substring(from, to).trim()
    val before = namesIn(value.take(from))
    // A name that is known is whole; one more letter makes it a piece again.
    val whole = names.any { it.equals(here, ignoreCase = true) }
    return Typed(if (whole) before + here else before, if (whole) "" else here, namesIn(value.drop(to)))
}

/** The names used on the shelf already that go on what is typed; without a piece of one all that do not stand there yet. */
internal fun suggestions(names: List<String>, value: String, list: Boolean, cursor: Int = value.length): List<String> {
    val typed = typed(names, value, list, cursor)
    val there = typed.before + typed.after
    return names.filter { name -> there.none { it.equals(name, ignoreCase = true) } && name.contains(typed.piece, ignoreCase = true) }
        .sortedByDescending { it.startsWith(typed.piece, ignoreCase = true) }.take(12)
}

/** The text of a field after a name was pressed, and where its cursor stands then: the name takes the place of the piece, or comes after what is whole. */
internal fun taken(names: List<String>, value: String, name: String, list: Boolean, cursor: Int = value.length): Pair<String, Int> {
    if (!list) return name to name.length
    val typed = typed(names, value, true, cursor)
    val head = (typed.before + name).joinToString(", ") + ", "
    return head + typed.after.joinToString(", ") to head.length
}

/**
 * The names a field may take, in one line above the buttons as long as somebody types into it: there no keyboard can cover them, whatever field it is,
 * and the page does not move for them.
 */
@Composable
private fun Offered(field: NameField?) {
    val still = LocalLook.current.still
    val value = field?.value?.invoke()
    val offered = remember(field, value) { if (field == null || value == null) emptyList() else suggestions(field.names, value.text, field.list, value.selection.end) }
    val scroll = rememberScrollState()
    LaunchedEffect(offered) { scroll.scrollTo(0) }
    // What it offered last, for the moment of folding.
    val last = remember { arrayOf(emptyList<String>()) }
    if (offered.isNotEmpty()) last[0] = offered
    AnimatedVisibility(
        offered.isNotEmpty(), enter = if (still) EnterTransition.None else expandVertically(answering()) + fadeIn(answering()),
        exit = if (still) ExitTransition.None else shrinkVertically(answering()) + fadeOut(answering()),
    ) {
        Row(Modifier.horizontalScroll(scroll).padding(start = 24.dp, end = 24.dp, top = 6.dp, bottom = 4.dp), Arrangement.spacedBy(8.dp)) {
            val shape = RoundedCornerShape(20.dp)
            for (name in last[0]) Row(
                Modifier
                    .ground(shape) { if (eink) room else well }
                    .clip(shape)
                    .clickable(role = Role.Button, onClickLabel = t("app.library.info.take.spoken")) {
                        if (field == null || value == null) return@clickable
                        val (text, cursor) = taken(field.names, value.text, name, field.list, value.selection.end)
                        field.put(TextFieldValue(text, TextRange(cursor)))
                    }
                    .height(40.dp)
                    .widthIn(max = 300.dp)
                    .padding(horizontal = 15.dp),
                verticalAlignment = Alignment.CenterVertically
            ) { Words(name, sayLetters(14.5f), maxLines = 1) }
        }
    }
}

// ---- What the file tells.

/** One thing that is known about a book: what it is, and what it says. */
internal data class Known(val about: String, val value: String)

/** "12,3 МБ". */
internal fun megabytes(bytes: ULong): String {
    val size = bytes.toDouble() / 1_000_000
    return if (size >= 1) t("app.library.size.mb", "n" to decimal(size)) else t("app.library.size.kb", "n" to (bytes.toLong() / 1000).coerceAtLeast(1))
}

/** Everything about the file and the reading of a book, without what nobody knows. `added`: the day it came to the shelf, in words. */
internal fun knownOf(book: BookInfo, added: String): List<Known> = buildList {
    val card = book.card
    if (card.percent > 0f || card.started) add(Known(t("app.library.info.read"), t("ui.percent", "n" to progress(card.percent))))
    if (book.readingSeconds >= 60) add(Known(t("app.library.info.time"), duration(book.readingSeconds)))
    if (book.wordsRead > 0uL) add(Known(t("app.library.info.words"), grouped(book.wordsRead.toLong())))
    val unit = if (card.format == "PDF" || card.format == "CBZ") "ui.page.count" else "ui.chapters"
    if (card.chapters > 0u) add(Known(t("app.library.info.length"), many(unit, card.chapters.toLong())))
    if (card.missing > 0u) add(Known(t("app.library.info.damaged"), lostOf(card)))
    if (added.isNotEmpty()) add(Known(t("app.library.info.added"), added))
    add(Known(t("app.library.info.file"), listed(listOf(card.format, megabytes(card.size)).filter { it.isNotEmpty() })))
    if (book.filename.isNotEmpty()) add(Known(t("app.library.info.file.name"), book.filename))
}

@Composable
private fun About(book: BookInfo) {
    Rule(Modifier.padding(vertical = 18.dp))
    val added = remember(book) { if (book.addedAt == 0uL) "" else DateFormat.getDateInstance(DateFormat.LONG, Locale.forLanguageTag(Say.language.tag)).format(Date(book.addedAt.toLong() * 1000)) }
    for ((about, value) in remember(book, added) { knownOf(book, added) }) {
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp).semantics(mergeDescendants = true) {}) {
            Words(about, sayLetters(14.5f, FontWeight.Medium), Modifier.width(132.dp)) { quiet }
            Words(value, sayLetters(14.5f), Modifier.weight(1f))
        }
    }
    if (book.card.description.isBlank()) return
    Words(t("app.library.info.description"), figureLetters(21f), Modifier.padding(top = 20.dp, bottom = 6.dp))
    Words(book.card.description.trim(), sayLetters(15.5f, FontWeight.Medium, 23f)) { if (dark) text.copy(alpha = 0.9f) else text }
}

/** A thin line between two parts of a sheet. */
@Composable
internal fun Rule(modifier: Modifier = Modifier) = Spacer(modifier.fillMaxWidth().height(1.dp).ground(RoundedCornerShape(0.dp)) { if (eink) text else quiet.copy(alpha = 0.2f) })
