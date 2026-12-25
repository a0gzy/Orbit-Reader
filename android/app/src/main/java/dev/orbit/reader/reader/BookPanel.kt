package dev.orbit.reader.reader

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookImage
import dev.orbit.reader.core.BookmarkInfo
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.SearchHit
import dev.orbit.reader.core.TocItem
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.ChapterName
import dev.orbit.reader.stats.bookName
import dev.orbit.reader.stats.chapterNames
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

// The drawer of the open book: its chapters, bookmarks and pictures, and the search in its text. As in the other drawers a finger closes
// it; what one types into stands at its foot, beside the thumb and above the keyboard.

/** The parts of the drawer. Each is called as the button that opens it. */
enum class PanelTab(private val button: ToolButton) {
    Chapters(ToolButton.Chapters), Bookmarks(ToolButton.Bookmarks), Pictures(ToolButton.Pictures), Search(ToolButton.Search);

    val label: String get() = button.label
}

@Composable
internal fun BookPanel(
    controller: ReaderController, initial: PanelTab, close: () -> Unit, open: (chapter: Int, offset: Int) -> Unit, view: (picture: Int) -> Unit = {},
) {
    var tab by rememberSaveable(initial) { mutableStateOf(initial) }
    var reversed by rememberSaveable { mutableStateOf(false) }
    val name = remember(controller.outline) { bookName(controller.outline?.title.orEmpty(), "", "").title }
    Drawer(name, close, wide = 460.dp, aside = {
        val turn = if (reversed) t("app.reader.contents.from.first.spoken") else t("app.reader.contents.from.last.spoken")
        if (tab == PanelTab.Chapters) SignButton(ReaderSigns.ORDER, turn, action = { reversed = !reversed }) { if (reversed) lamp else quiet }
    }) {
        Tabs(tab, controller.bookmarks.size) { tab = it }
        Column(Modifier.weight(1f).fillMaxWidth()) {
            when (tab) {
                PanelTab.Chapters -> Contents(controller, reversed, open)
                PanelTab.Bookmarks -> Bookmarks(controller, open)
                PanelTab.Pictures -> PictureGrid(controller, view)
                PanelTab.Search -> Search(controller, open)
            }
        }
    }
}

/** The four parts side by side; the chosen one has a lamp under it, as the pages of the program have on the PC. */
@Composable
private fun Tabs(chosen: PanelTab, marks: Int, choose: (PanelTab) -> Unit) = Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp)) {
    for (tab in PanelTab.entries) {
        val on = tab == chosen
        // Large letters need more than the width of a small phone: the chosen one comes into sight by itself.
        val place = remember { BringIntoViewRequester() }
        LaunchedEffect(on) { if (on) place.bringIntoView() }
        Column(
            Modifier
                .bringIntoViewRequester(place).height(TOUCH).clip(RoundedCornerShape(14.dp)).clickable(role = Role.Tab) { choose(tab) }
                .semantics { selected = on }.padding(horizontal = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Spacer(Modifier.height(11.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Words(tab.label, sayLetters(16f), maxLines = 1, softWrap = false) { if (on) text else quiet }
                if (tab == PanelTab.Bookmarks && marks > 0) Words("$marks", figureLetters(18f), Modifier.padding(start = 6.dp), maxLines = 1, softWrap = false) { quiet }
            }
            Spacer(Modifier.height(4.dp))
            if (on) Box(Modifier.size(5.dp).ground(CircleShape) { lamp })
        }
    }
}

/** Where a list goes on, its lines go softly under the end; the edge of the sheet it lies on goes on over them. */
@Composable
internal fun Modifier.softEnds(list: ScrollableState, far: Dp = 22.dp, hem: Dp = 0.dp): Modifier {
    val look = LocalLook.current
    return drawWithCache {
        val c = look.now
        val high = far.toPx()
        val edge = 1.5f.dp.toPx()
        val above = Brush.verticalGradient(listOf(c.shelf, c.shelf.copy(alpha = 0f)), 0f, high)
        val below = Brush.verticalGradient(listOf(c.shelf.copy(alpha = 0f), c.shelf), size.height - high, size.height)
        onDrawWithContent {
            drawContent()
            // Up to the very end, or slivers of letters would look out there; only the line around a sheet stays in sight, that is its `hem`.
            val end = hem.toPx()
            val across = Size(size.width - 2 * edge, high - end)
            if (list.canScrollBackward && !c.eink) drawRect(above, Offset(edge, end), across)
            if (list.canScrollForward && !c.eink) drawRect(below, Offset(edge, size.height - high), across)
        }
    }
}

/** What a list says when it has nothing to show. */
@Composable
private fun ColumnScope.Nothing(sign: String, words: String, more: String? = null) = Column(
    Modifier.weight(1f).fillMaxWidth().padding(horizontal = 36.dp), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally
) {
    Sign(sign, size = 46.dp, line = 1.3f) { quiet }
    Spacer(Modifier.height(14.dp))
    Words(words, titleLetters(20f), align = TextAlign.Center) { title }
    if (more != null) Words(more, sayLetters(15f, FontWeight.Medium), Modifier.padding(top = 8.dp), align = TextAlign.Center) { quiet }
}

/** The foot of a list, where one types or presses. */
@Composable
private fun Foot(content: @Composable () -> Unit) = Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) { content() }

private val LINE = RoundedCornerShape(14.dp)

/** A piece of the text of the book: its lines run on and are not balanced like a title. */
private val passage get() = titleLetters(17f).copy(lineBreak = LineBreak.Simple)

// ---- Chapters

/** A line of the contents. */
internal class Entry(
    val chapter: Int, val offset: Int, val name: ChapterName, val share: Float,
    /** How deep it lies under the highest line. */
    val deep: Int = 0,
    /** The name of a part: the lines after it lie in it. */
    val over: Boolean = false,
    /** It is one of the chapters, and not the name of a part or what stands before the first of them. */
    val counted: Boolean = !over,
)

/** The contents of a book; one without a table of contents still has chapters. */
internal fun contentsOf(outline: Outline): List<Entry> {
    val places = outline.toc.ifEmpty { outline.chapters.mapIndexed { index, chapter -> TocItem(chapter.title, index.toUInt(), 0u, number = index.toUInt() + 1u) } }
    // A part is no chapter: it is not counted among them.
    val names = chapterNames(places.map { it.title }, places.map { it.number.toInt() })
    val highest = places.minOfOrNull { it.level.toInt() } ?: 0
    val length = outline.length.toLong().coerceAtLeast(1)
    return places.mapIndexed { at, item ->
        val share = ((outline.chapters.getOrNull(item.chapter.toInt())?.start?.toLong() ?: 0L) + item.offset.toLong()).toDouble() / length
        Entry(item.chapter.toInt(), item.offset.toInt(), names[at], share.toFloat(), item.level.toInt() - highest, item.over, item.number > 0u)
    }
}

/** The line of the contents a place belongs to; -1 before the first of them. */
internal fun lineAt(entries: List<Entry>, chapter: Int, offset: Int): Int = entries.indexOfLast { it.chapter < chapter || (it.chapter == chapter && it.offset <= offset) }

/** "9 из 34": how many of the chapters in the list were begun. Names of parts are none; and a plain text is one chapter to the core, a book of FB2 has one for every note. */
internal fun countedTo(entries: List<Entry>, here: Int): String =
    t("app.reader.number.of.all", "n" to entries.take(here + 1).count { it.counted }.coerceAtLeast(1), "all" to entries.count { it.counted })

/** For comparing words: small letters, and "ё" is "е". */
internal fun folded(text: String): String = text.trim().lowercase().replace('ё', 'е')

/** Chapters whose number begins with what was typed, or whose name has it in it. */
internal fun sought(entries: List<Entry>, typed: String): List<IndexedValue<Entry>> {
    val query = folded(typed)
    return entries.withIndex().filter { (_, entry) -> query.isEmpty() || entry.name.number.startsWith(query) || query.length > 1 && query in folded(entry.name.name) }
}

@Composable
private fun ColumnScope.Contents(controller: ReaderController, reversed: Boolean, open: (Int, Int) -> Unit) {
    val outline = controller.outline ?: return
    val entries = remember(outline) { contentsOf(outline) }
    var typed by rememberSaveable { mutableStateOf("") }
    val chapter = controller.chapterIndex
    val offset = controller.chapterOffset
    val here = lineAt(entries, chapter, offset)
    val shown = remember(entries, typed, reversed) { sought(entries, typed).let { if (reversed) it.asReversed() else it } }
    val at = shown.indexOfFirst { it.index == here }
    val flagged = remember(controller.bookmarks, entries) {
        controller.bookmarks.map { lineAt(entries, it.chapter.toInt(), it.offset.toInt()) }.toSet()
    }
    // A column for the numbers as wide as the longest of them; without numbers there is none.
    val figures = remember(entries) { entries.maxOfOrNull { it.name.number.length } ?: 0 }
    if (shown.isEmpty()) Nothing(Signs.LIST, t("app.reader.contents.none"), t("app.reader.contents.none.hint"))
    else BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
        // The open one stands in the upper third, whatever height there is and however long the names before it are. Above it whole lines: where all
        // names are short the list opens without one that is cut.
        val row = with(LocalDensity.current) { TOUCH.roundToPx() }
        val third = -(constraints.maxHeight / 3 / row) * row
        val list = remember { LazyListState(at.coerceAtLeast(0), if (at > 0) third else 0) }
        LaunchedEffect(reversed, typed) { if (typed.isBlank() && at > 0) list.scrollToItem(at, third) else list.scrollToItem(0) }
        LazyColumn(Modifier.fillMaxSize().softEnds(list), state = list, contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)) {
            // Among a few that were looked for, and from the end of the book on, each stands for itself.
            val whole = shown.size == entries.size && !reversed
            items(shown, key = { it.index }) { (index, entry) ->
                val go = { open(entry.chapter, entry.offset) }
                if (entry.over && whole && index != here) PartLine(entry, index in flagged, go)
                else EntryLine(entry, figures, index == here, index < here, index in flagged, if (whole) deeper(entry) else 0.dp, go)
            }
        }
    }
    Foot {
        Field(
            typed, { typed = it }, hint = t("app.reader.contents.field.hint"), sign = Signs.SEARCH, round = 25f,
            options = KeyboardOptions(imeAction = ImeAction.Go), actions = KeyboardActions(onGo = { shown.firstOrNull()?.value?.let { open(it.chapter, it.offset) } }),
            after = {
                if (typed.isEmpty()) Words(countedTo(entries, here), sayLetters(14f), Modifier.padding(horizontal = 14.dp), maxLines = 1, softWrap = false) { quiet }
                else SignButton(Signs.CROSS, t("app.reader.contents.all.spoken"), action = { typed = "" }) { quiet }
            },
        )
    }
}

/** So far to the right begin the lines that lie in others; below the third of them nobody sees a difference any more. */
private fun deeper(entry: Entry): Dp = 14.dp * entry.deep.coerceAtMost(3)

/** The name of a part over the chapters that lie in it. */
@Composable
private fun PartLine(entry: Entry, flagged: Boolean, open: () -> Unit) = Row(
    Modifier
        .fillMaxWidth().heightIn(min = TOUCH).clip(LINE).clickable(role = Role.Button, onClick = open)
        .padding(start = 12.dp + deeper(entry), end = 12.dp, top = 14.dp, bottom = 5.dp),
    verticalAlignment = Alignment.Bottom
) {
    Words(entry.name.name, titleLetters(15.5f), Modifier.weight(1f), maxLines = 2) { quiet }
    if (flagged) Sign(Signs.FLAG, Modifier.padding(start = 10.dp), size = 15.dp, filled = true) { quiet }
}

/** `figures`: so many has the longest number of the list. `passed`: it was read, or left out. */
@Composable
private fun EntryLine(entry: Entry, figures: Int, on: Boolean, passed: Boolean, flagged: Boolean, deep: Dp, open: () -> Unit) = Row(
    Modifier
        .fillMaxWidth().heightIn(min = TOUCH)
        .then(if (on) Modifier.ground(LINE) { if (eink) page else well } else Modifier)
        .clip(LINE).clickable(role = Role.Button, onClick = open)
        .semantics { selected = on }
        .padding(start = 12.dp + deep, end = 12.dp, top = 7.dp, bottom = 7.dp),
    verticalAlignment = Alignment.CenterVertically
) {
    val (number, name) = entry.name
    val column = ((6 + 9 * figures) * LocalDensity.current.fontScale).dp
    if (figures > 0) Words(number, figureLetters(20f), Modifier.widthIn(min = column), TextAlign.End, maxLines = 1, softWrap = false) { if (on) lamp else quiet }
    Words(name.ifEmpty { t("app.reader.chapter.number", "n" to number) }, titleLetters(17f), Modifier.weight(1f).padding(horizontal = 14.dp), maxLines = 2) { if (passed) quiet else text }
    if (flagged) Sign(Signs.FLAG, Modifier.padding(end = 10.dp), size = 15.dp, filled = true) { quiet }
    Words(exactPercent(entry.share), sayLetters(13.5f, FontWeight.Medium), maxLines = 1, softWrap = false) { quiet }
}

// ---- Bookmarks

@Composable
private fun ColumnScope.Bookmarks(controller: ReaderController, open: (Int, Int) -> Unit) {
    val marks = controller.bookmarks
    var removed by remember { mutableStateOf<BookmarkInfo?>(null) }
    val list = rememberLazyListState()
    val still = LocalLook.current.still
    // One that was just set, or brought back, comes into sight wherever in the book it stands.
    val known = remember { mutableStateOf(marks) }
    LaunchedEffect(marks) {
        val before = known.value
        known.value = marks
        val new = marks.indexOfFirst { mark -> before.none { it.chapter == mark.chapter && it.offset == mark.offset } }
        if (new < 0 || marks.size != before.size + 1) return@LaunchedEffect
        val third = -list.layoutInfo.viewportSize.height / 3
        if (still) list.scrollToItem(new, third) else list.animateScrollToItem(new, third)
    }
    if (marks.isEmpty()) Nothing(Signs.FLAG, t("app.reader.marks.none"), t("app.reader.marks.none.hint"))
    else LazyColumn(Modifier.weight(1f).fillMaxWidth().softEnds(list), state = list, contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)) {
        // They are in the order of the book. Should two of them ever stand in one place, the list must not fall over it.
        fun again(at: Int) = at > 0 && marks[at].chapter == marks[at - 1].chapter && marks[at].offset == marks[at - 1].offset
        itemsIndexed(marks, key = { at, mark -> "${mark.chapter}:${mark.offset}" + if (again(at)) ":$at" else "" }) { _, mark ->
            Row(
                (if (still) Modifier else Modifier.animateItem())
                    .fillMaxWidth().clip(LINE).clickable(role = Role.Button) { open(mark.chapter.toInt(), mark.offset.toInt()) }.padding(start = 12.dp, top = 11.dp, bottom = 11.dp),
                verticalAlignment = Alignment.Top
            ) {
                // The flag and the cross stand beside the first line, in the middle of its height.
                val line = (17f * SERIF_LINE * LocalDensity.current.fontScale).dp
                Sign(Signs.FLAG, Modifier.padding(top = (line - 20.dp) / 2), size = 20.dp, filled = true) { lamp }
                Column(Modifier.weight(1f).padding(start = 14.dp)) {
                    Words(mark.snippet, passage, maxLines = 4)
                    Words(listed(mark.section, exactPercent(mark.percent)), sayLetters(13.5f, FontWeight.Medium), Modifier.padding(top = 5.dp), maxLines = 2) { quiet }
                }
                SignButton(Signs.CROSS, t("ui.mark.off"), Modifier.offset(y = (line - TOUCH) / 2), action = {
                    removed = mark
                    controller.removeBookmark(mark)
                }) { quiet }
            }
        }
    }
    val marked = controller.current?.let { controller.marksOn(it).isNotEmpty() } == true
    Foot {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SoftButton(if (marked) t("app.reader.marks.remove.button") else t("app.reader.marks.add.button"), sign = Signs.FLAG, high = TOUCH) { controller.toggleBookmark() }
            Spacer(Modifier.weight(1f))
            removed?.let { mark ->
                PlainButton(t("app.reader.marks.undo.button"), sign = Signs.RETURN) {
                    controller.addBookmarkAt(mark.chapter.toInt(), mark.offset.toInt())
                    removed = null
                }
            }
        }
    }
}

// ---- Pictures

@Composable
private fun ColumnScope.PictureGrid(controller: ReaderController, view: (Int) -> Unit) {
    LaunchedEffect(controller) { controller.loadImages() }
    val images = controller.images
    val look = LocalLook.current.goal
    when {
        images == null -> Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) { Waiting(Modifier, look.quiet, look.lamp) }
        images.isEmpty() -> Nothing(Signs.PICTURE, t("app.reader.pictures.none"))
        else -> {
            val outline = controller.outline
            Words(many("app.reader.pictures.count", images.size), sayLetters(14f, FontWeight.Medium), Modifier.padding(horizontal = 24.dp, vertical = 6.dp), maxLines = 1) { quiet }
            LazyVerticalGrid(
                GridCells.Adaptive(124.dp), Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(16.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                itemsIndexed(images, key = { _, image -> image.path }) { index, image ->
                    Column(Modifier.clip(RoundedCornerShape(10.dp)).clickable(role = Role.Button) { view(index) }.padding(4.dp)) {
                        Thumbnail(image, Modifier.fillMaxWidth().height(160.dp))
                        Row(Modifier.fillMaxWidth().padding(top = 7.dp)) {
                            Words("${index + 1}", figureLetters(16f), maxLines = 1) { soft }
                            val chapter = outline?.chapters?.getOrNull(image.chapter.toInt())?.title.orEmpty()
                            Words(chapter, sayLetters(13f, FontWeight.Medium), Modifier.padding(start = 6.dp), maxLines = 2) { quiet }
                        }
                    }
                }
            }
        }
    }
}

/** High ones and wide ones stand beside each other on one line, as things on a shelf do. */
@Composable
private fun Thumbnail(image: BookImage, modifier: Modifier) {
    val bitmap by produceState<Bitmap?>(null, image.path) { value = withContext(Dispatchers.IO) { Pictures.load(image.path, 320, 400) } }
    Box(modifier, contentAlignment = Alignment.BottomStart) {
        val shown = bitmap
        if (shown != null) {
            val shape = shown.width.toFloat() / shown.height.coerceAtLeast(1)
            Image(shown.asImageBitmap(), image.alt, Modifier.aspectRatio(shape).clip(RoundedCornerShape(5.dp)), contentScale = ContentScale.FillBounds)
        } else Box(Modifier.fillMaxSize().ground(RoundedCornerShape(8.dp)) { floor }, contentAlignment = Alignment.Center) { Sign(Signs.PICTURE, size = 32.dp) }
    }
}

// ---- Search

/** So many places the core gives at most. */
private const val MOST = 500

/** From so many letters on the search begins by itself: there are names of two letters. */
private const val SHORTEST = 2

/** A line in the list of found places: a chapter, or a place in it. */
internal sealed interface FoundLine {
    data class Of(val section: String) : FoundLine
    data class Place(val index: Int, val hit: SearchHit) : FoundLine
}

/** The found places under the names of their chapters. */
internal fun foundLines(hits: List<SearchHit>): List<FoundLine> = buildList {
    hits.forEachIndexed { index, hit ->
        if (index == 0 || hits[index - 1].section != hit.section) add(FoundLine.Of(hit.section))
        add(FoundLine.Place(index, hit))
    }
}

@Composable
private fun ColumnScope.Search(controller: ReaderController, open: (Int, Int) -> Unit) {
    var query by rememberSaveable { mutableStateOf(controller.searchQuery) }
    val focus = remember { FocusRequester() }
    // Who opens the search wants to type; who comes back to what he found wants to read.
    LaunchedEffect(Unit) { if (controller.searchQuery.isBlank()) runCatching { focus.requestFocus() } }
    val typed = query.trim()
    LaunchedEffect(typed) {
        if (typed == controller.searchQuery.trim()) return@LaunchedEffect
        // What was found for other words must not stand under these.
        if (typed.length < SHORTEST) return@LaunchedEffect controller.search("")
        delay(400)
        controller.search(typed)
    }
    val hits = controller.searchHits
    val asked = controller.searchQuery.isNotBlank()
    val go = { if (typed.isNotEmpty()) controller.search(typed) }
    val lines = remember(hits) { foundLines(hits.orEmpty()) }
    val look = LocalLook.current.goal
    when {
        hits == null -> Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) { Waiting(Modifier, look.quiet, look.lamp) }
        hits.isEmpty() && asked -> Nothing(Signs.SEARCH, t("app.reader.search.none"), t("app.reader.search.none.hint"))
        hits.isEmpty() && typed.length in 1 until SHORTEST -> Nothing(Signs.SEARCH, t("app.reader.search.one.more"), t("app.reader.search.one.more.hint"))
        hits.isEmpty() -> Nothing(Signs.SEARCH, t("app.reader.search.begin"), t("app.reader.search.begin.hint"))
        else -> {
            Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                val places = many("app.reader.search.places", hits.size)
                val chapters = many("app.reader.search.chapters", lines.count { it is FoundLine.Of })
                val found = if (hits.size >= MOST) t("app.reader.search.most", "n" to MOST) else t("app.reader.search.places.chapters", "places" to places, "chapters" to chapters)
                Words(found, sayLetters(14f, FontWeight.Medium), Modifier.weight(1f), maxLines = 1) { quiet }
            }
            val list = rememberLazyListState()
            LazyColumn(Modifier.weight(1f).fillMaxWidth().softEnds(list), state = list, contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = 6.dp)) {
                items(lines) { line ->
                    when (line) {
                        is FoundLine.Of -> Words(line.section, sayLetters(13.5f), Modifier.padding(start = 12.dp, end = 12.dp, top = 12.dp, bottom = 2.dp), maxLines = 1) { quiet }
                        is FoundLine.Place -> Row(
                            Modifier
                                .fillMaxWidth().heightIn(min = TOUCH).clip(LINE)
                                .clickable(role = Role.Button) { open(line.hit.chapter.toInt(), line.hit.offset.toInt()) }.padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Words(marked(line.hit, look), passage, Modifier.weight(1f).padding(end = 14.dp), maxLines = 3)
                            Words(exactPercent(line.hit.percent), sayLetters(13.5f, FontWeight.Medium), maxLines = 1, softWrap = false) { quiet }
                        }
                    }
                }
            }
        }
    }
    Foot {
        Field(
            query, { query = it }, Modifier.focusRequester(focus), hint = t("app.reader.search.field.hint"), sign = Signs.SEARCH, round = 25f,
            options = KeyboardOptions(imeAction = ImeAction.Search), actions = KeyboardActions(onSearch = { go() }),
            after = if (query.isEmpty()) null else { {
                // As long as these words were not looked for.
                if (typed.isNotEmpty() && typed != controller.searchQuery.trim()) SignButton(Signs.ARROW, t("app.reader.search.go.spoken"), action = go) { lamp }
                SignButton(Signs.CROSS, t("app.reader.search.clear.spoken"), action = { query = ""; controller.search("") }) { quiet }
            } },
        )
    }
}

/** The words around a found place; what was looked for stands out. */
private fun marked(hit: SearchHit, look: Night) = buildAnnotatedString {
    val text = hit.snippet
    val count = text.codePointCount(0, text.length)
    // Offsets are in characters; Kotlin strings count UTF-16 units.
    val from = text.offsetByCodePoints(0, hit.markStart.toInt().coerceAtMost(count))
    val to = text.offsetByCodePoints(0, (hit.markStart.toInt() + hit.markLength.toInt()).coerceAtMost(count))
    append(text)
    addStyle(SpanStyle(color = look.lamp, fontWeight = FontWeight.Medium, background = if (look.eink) look.page else look.lamp.copy(alpha = 0.14f)), from, to)
}
