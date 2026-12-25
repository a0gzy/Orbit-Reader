package dev.orbit.reader.stats

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.BookReport
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.data.Settings
import dev.orbit.reader.library.BookInfoDialog
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.rememberHalo
import dev.orbit.reader.look.sky
import dev.orbit.reader.say.t

/** The page of one book on its own, as it opens from the shelf and from the reader. */
@Composable
fun BookStatsScreen(
    library: OrbitLibrary,
    settings: Settings,
    id: String,
    /** See [StatsScreen]. */
    news: Int,
    exchange: String?,
    open: (String) -> Unit,
    /** Opens a book at the beginning of a chapter; null where the app cannot do that. */
    /** `from`: characters of the book before the place that was chosen. */
    openAt: ((id: String, from: Long) -> Unit)? = null,
    /** The stars, the heart or the names of the book were changed here: the shelf has to be read anew, and Dropbox told. */
    changed: () -> Unit = {},
    close: () -> Unit,
) {
    val kept = viewModel(key = "book $id") { KeptBook(createSavedStateHandle()) }
    LifecycleResumeEffect(kept) { onPauseOrDispose { kept.keep() } }
    StatsTheme {
        BookStats(
            library, settings, id, news, exchange, kept.view, kept.byWords, { kept.byWords = it }, open, openAt, changed,
            close = {
                kept.forget()
                close()
            }
        )
    }
}

/**
 * The page of a book as it was left. Reading on from it takes the whole screen away, and coming back must find the same
 * place; inside of the statistics [StatsState] sees to that.
 */
internal class KeptBook(private val saved: SavedStateHandle) : ViewModel() {
    var view by mutableStateOf(BookView(saved["scroll"] ?: 0, saved["read"] ?: 0))
        private set
    var byWords by mutableStateOf(saved["words"] ?: false)

    /** For the time after the system has closed the app. */
    fun keep() {
        saved["scroll"] = view.scroll.value
        saved["read"] = view.read
        saved["words"] = byWords
    }

    /** The next visit begins at the top. */
    fun forget() {
        view = BookView()
        byWords = false
    }
}

/** The answer of the core; without a page when it knows nothing about the book. */
private class BookAnswer(val page: BookPage?, val devices: List<DeviceTime>)

/** How the page is laid out, and what the reader says about the book. */
private class BookLook(val room: Room, val side: Dp, val orbit: Dp, /** A phone on its side: the head has to be seen as a whole. */ val low: Boolean, val note: BookNote)

/** One book: its orbit, its chapters under the finger, the day it ends, and the days spent with it. All of it lies in its own light. */
@Composable
internal fun BookStats(
    library: OrbitLibrary, settings: Settings, id: String, news: Int, exchange: String?, view: BookView,
    /** The columns show words instead of time. */
    byWords: Boolean, showWords: (Boolean) -> Unit,
    /** Null where nothing can be opened: invented books are on no shelf. */
    open: ((String) -> Unit)?, openAt: ((String, Long) -> Unit)?,
    changed: () -> Unit,
    close: () -> Unit,
    sample: Boolean = false,
    /** Leads to everything that was read on a day; null when the page was not opened from the statistics. */
    openDay: ((Int) -> Unit)? = null,
) {
    BackHandler(onBack = close)
    val tints = LocalTints.current
    val layers = LocalLayers.current
    var loaded by remember(id, sample) { mutableStateOf<BookAnswer?>(null) }
    var visit by remember { mutableIntStateOf(0) }
    var edits by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(Unit) {
        visit++
        onPauseOrDispose { }
    }
    val today = rememberToday(visit)
    val scope = rememberCoroutineScope()
    val tell by rememberUpdatedState(changed)
    val note = remember(library, id) { BookNote(library, id, scope, { tell() }, layers::say) }
    LaunchedEffect(id, sample, visit, news, today, edits) {
        if (visit == 0) return@LaunchedEffect
        val page = loadBookPage(library, id, today, sample)
        // Of an invented book there is nothing but its reading, and one that was taken off the shelf cannot be changed.
        if (!sample && page?.report?.onShelf != false) note.load()
        // Opened from the reader before the shelf was ever seen, or gone from it: its light is known before the page is there.
        if (page != null && id !in tints.known) tints.learn(listOf(page.report.face))
        loaded = BookAnswer(page, page?.let { loadDevices(library, it.report, today, sample) }.orEmpty())
    }
    var editing by remember { mutableStateOf(false) }
    InTheLightOf(id.takeIf { it in tints.known }, settings.look) {
        BookFrame(exchange, view.scroll, loaded, note, if (note.card == null) null else ({ editing = true }), close) { answer, look ->
            if (answer.page == null) Remark(t("app.charts.book.unknown"))
            else BookContent(library, settings, answer.page, answer.devices, look, sample, byWords, showWords, open, openAt, openDay, view) { editing = true }
        }
        if (editing) BookInfoDialog(library, id, { editing = false }) {
            edits++
            changed()
        }
    }
}

/** What stands there before the book is loaded, and around it: the ground, the light of the book, the way back and the scroll. */
@Composable
private fun BookFrame(
    exchange: String?, scroll: ScrollState, answer: BookAnswer?, note: BookNote, edit: (() -> Unit)?, close: () -> Unit, content: @Composable (BookAnswer, BookLook) -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize().sky()) {
        val height = maxHeight
        val room = roomFor(maxWidth)
        val side = sideOf(room)
        val orbit = when (room) {
            Room.Phone -> minOf(maxWidth - side * 2, maxHeight * 0.52f, 350.dp).coerceAtLeast(220.dp)
            Room.Middle -> 330.dp
            Room.Wide -> minOf(400.dp, maxHeight * 0.53f).coerceAtLeast(230.dp)
        }
        val lamp = if (room == Room.Phone) maxWidth / 2 else (maxWidth - minOf(maxWidth, PAGE_WIDTH)) / 2 + side + orbit / 2
        if (answer != null) BookLight(lamp, orbit, if (room == Room.Phone) orbit * 0.9f else maxWidth * 0.55f) { scroll.value }
        LettersFor(room) {
            Column(Modifier.fillMaxSize().clearOfBars(), horizontalAlignment = Alignment.CenterHorizontally) {
                Column(Modifier.widthIn(max = PAGE_WIDTH).padding(horizontal = side)) {
                    TopLine(t("app.charts.book"), close) {
                        if (edit != null) RoundButton(Signs.PEN, t("app.charts.book.edit.spoken"), signSize = 24.dp, action = edit)
                    }
                }
                if (answer == null) return@Column
                Column(Modifier.fillMaxSize().verticalScroll(scroll), horizontalAlignment = Alignment.CenterHorizontally) {
                    Column(Modifier.widthIn(max = PAGE_WIDTH).fillMaxWidth().padding(start = side, end = side, top = 4.dp, bottom = 36.dp + pageFoot())) {
                        content(answer, BookLook(room, side, orbit, height < 480.dp, note))
                        Exchange(exchange)
                    }
                }
            }
        }
    }
}

/** The night is lit by the book: light around the orbit, which goes up together with it. */
@Composable
private fun BookLight(x: Dp, orbit: Dp, reach: Dp, scrolled: () -> Int) {
    val look = LocalLook.current
    val halo = rememberHalo()
    val bars = pageInsets
    if (look.goal.eink) return
    Spacer(
        // Scrolling moves the drawn light and does not draw it anew.
        Modifier.fillMaxSize().graphicsLayer { translationY = -scrolled().toFloat() }.drawBehind {
            val c = look.now
            // Under the first line of the page; a little too high or too low is not seen in a light so soft.
            val middle = Offset(x.toPx(), bars.getTop(this) + 64.dp.toPx() + orbit.toPx() / 2)
            with(halo) { draw(middle, orbit.toPx() * 0.38f, reach.toPx(), c.glow.copy(alpha = if (c.dark) 0.78f else 0.34f)) }
        }
    )
}

@Composable
private fun BookContent(
    library: OrbitLibrary, settings: Settings, page: BookPage, played: List<DeviceTime>, look: BookLook, sample: Boolean,
    byWords: Boolean, showWords: (Boolean) -> Unit, open: ((String) -> Unit)?, openAt: ((String, Long) -> Unit)?, openDay: ((Int) -> Unit)?,
    view: BookView, edit: () -> Unit,
) {
    val book = page.report
    val map = page.map
    val today = page.today
    val length = remember(book, map) { map?.words()?.sumOf { it.toLong() } ?: book.totalWords.toLong() }
    val cursor = map?.let { rememberChapterCursor(it, book.id) }
    val names = remember(map) { map?.names().orEmpty() }
    val way = remember(book, map) {
        if (map == null || cursor == null) null
        else wayOf(book.days, book.undatedWords.toLong(), length, cursor.scale.share(map.place))
    }
    val reading: (() -> Unit)? = if (book.onShelf && open != null) ({ open(book.id) }) else null

    val read = remember(book) { book.days.filter { it.seconds > 0 }.map { it.date.toInt() } }
    // The newest day with reading is open until another one is chosen. Asked for only inside of the parts
    // that show it, or the whole page would be composed anew for every day under the finger.
    val chosen = { if (view.read in read) view.read else read.last() }
    val pick = remember(view) { { date: Int -> view.read = date } }

    val picture: @Composable () -> Unit = {
        BookOrbit(
            book.title, book.coverPath, book.percent, map, look.orbit, cursor = cursor, onCover = reading,
            book = remember(book) { book.bare }
        )
    }
    val facts = remember(book, map, page.left) {
        val whole = map?.let { readingMinutes(it.words().sumOf { words -> words.toLong() }, it.wordsPerMinute) } ?: 0
        bookFacts(book, map?.let { chapterCount(names) } ?: look.note.card?.chapters?.toInt() ?: 0, whole, page.left)
    }
    val title: @Composable () -> Unit = { BookTitle(book, look.room, reading, look.note, inside = look.low) }
    val chapters: @Composable () -> Unit = { if (map != null && cursor != null) Chapters(settings, map, cursor, book, open != null, openAt, look.side) }
    val ahead = !book.finished && page.left > 0
    val forecast: @Composable () -> Unit = {
        if (ahead) Forecast(page.left, page.pace, page.ofBook, settings.dailyGoal, book.days, today, book = book.id)
    }
    val centred = look.room == Room.Phone
    val story: @Composable () -> Unit = {
        BookStory(book, length, map != null, today, Modifier.padding(top = if (centred) 16.dp else 0.dp), if (centred) TextAlign.Center else TextAlign.Start)
    }
    val days: @Composable () -> Unit = {
        if (read.isNotEmpty()) {
            val day = chosen()
            val span = remember(book, today) { BookSpan(book.days, lastBookDay(book.days, today, book.finished)) }
            val week = rememberWeek(library, book, boundsOf(Span.Week, day).first, today, sample)
            val told = { date: Int ->
                val index = daysBetween(book.days.first().date.toInt(), date)
                if (way == null || cursor == null) "" else chaptersInWords(names, cursor.scale.chaptersBetween(way[index], way[index + 1]))
            }
            Column {
                BookDays(span, today, day, pick, byWords, showWords, week?.weekHours, told, openDay = openDay)
                BestDay(book, today, pick)
            }
        }
    }
    val path: @Composable () -> Unit = {
        if (way != null && cursor != null && read.size >= 3) {
            val wait = if (ahead && page.pace > 0f) daysToFinish(page.left, page.pace) else 0
            BookWay(book.days, way, cursor.scale, names, today, wait, chosen(), pick)
        }
    }
    val hours: @Composable () -> Unit = { if (read.size >= 3) BookHours(book.hours) }
    val devices: @Composable () -> Unit = { if (played.size > 1) BookDevices(played) }
    val about: @Composable () -> Unit = { look.note.card?.let { BookAbout(it, edit) } }
    // Before a book is begun, what it is about matters more than its chapters.
    val new = read.isEmpty() && book.percent <= 0f

    when (look.room) {
        Room.Phone -> {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                picture()
                Spacer(Modifier.height(8.dp))
                title()
                if (facts.isNotEmpty()) BookFacts(facts, column = false, Modifier.padding(top = 20.dp))
                story()
                Spacer(Modifier.height(PART_GAP))
            }
            if (new) Parts(Modifier, about, chapters, forecast) else Parts(Modifier, chapters, forecast, days, path, hours, devices, about)
        }
        Room.Middle -> {
            Beside(picture, 30.dp, Modifier.padding(bottom = 22.dp), title, story)
            if (facts.isNotEmpty()) BookFacts(facts, column = false, Modifier.padding(bottom = 30.dp))
            if (new) Parts(Modifier, about, chapters, forecast) else Parts(Modifier, chapters, forecast, days, path)
            Row(horizontalArrangement = Arrangement.spacedBy(36.dp)) {
                Parts(Modifier.weight(1f), hours)
                if (played.size > 1) Parts(Modifier.weight(1f), devices)
            }
            if (!new) Parts(Modifier, about)
        }
        Room.Wide -> {
            Beside(picture, 46.dp, Modifier.padding(bottom = 24.dp), title, story) {
                if (facts.isNotEmpty()) BookFacts(facts, column = true, Modifier.padding(start = 40.dp, end = 12.dp))
            }
            if (new) Parts(Modifier, about, chapters) else Parts(Modifier, chapters)
            Row(horizontalArrangement = Arrangement.spacedBy(52.dp)) {
                // Without a forecast the hours take its place, or the left half would stand empty.
                val end = if (new) ({}) else about
                if (ahead) Parts(Modifier.weight(1f), forecast, path, end) else Parts(Modifier.weight(1f), path, hours, end)
                if (ahead) Parts(Modifier.weight(1f), days, hours, devices) else Parts(Modifier.weight(1f), days, devices)
            }
        }
    }
}

/** The map of the chapters as both pages with an orbit show it. One chapter is no map: the orbit has said it already. */
@Composable
internal fun Chapters(
    settings: Settings, map: BookMap, cursor: ChapterCursor, book: BookReport, readable: Boolean,
    openAt: ((String, Long) -> Unit)?, side: Dp,
) {
    if (map.chapters.size < 2) return
    LaunchedEffect(cursor.chosen) { if (cursor.chosen != null && !settings.statsTouched) settings.statsTouched = true }
    val from: ((Int) -> Unit)? = if (book.onShelf && readable && openAt != null) ({ openAt(book.id, map.before(it)) }) else null
    ChapterMap(map, from, cursor = cursor, bleed = side, hint = !settings.statsTouched)
}

/** On a wide screen the title stands beside the orbit, and the map still fits below them. */
@Composable
internal fun Beside(
    picture: @Composable () -> Unit, gap: Dp, modifier: Modifier, title: @Composable () -> Unit, below: @Composable () -> Unit, after: @Composable () -> Unit = {},
) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        picture()
        Spacer(Modifier.width(gap))
        Column(Modifier.weight(1f)) {
            title()
            Spacer(Modifier.height(18.dp))
            below()
        }
        after()
    }
}

/** The week of the diary that begins on `monday`: its hours by days. Null while it is being loaded. */
@Composable
private fun rememberWeek(library: OrbitLibrary, book: BookReport, monday: Int, today: Int, sample: Boolean): ReadingReport? {
    val week by produceState<Pair<Int, ReadingReport>?>(null, monday, book) {
        value = monday to loadReport(library, Span.Week, monday, today, book.id, sample)
    }
    // The hours of the week before would stand in the wrong days.
    return week?.takeIf { it.first == monday }?.second
}
