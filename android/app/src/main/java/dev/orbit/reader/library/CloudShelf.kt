package dev.orbit.reader.library

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.look.Choice
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.rememberHalo
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.clearOfBars
import dev.orbit.reader.stats.counted
import dev.orbit.reader.stats.pageFoot
import dev.orbit.reader.stats.skyOf
import java.util.Locale
import kotlin.math.roundToInt

// The page "Dropbox": how the exchange goes, and the books of the folder. Those that are not on this device come first; the files
// themselves are in CloudTile.kt.

/** A file of the folder as the page shows it. */
internal class CloudFile(val file: RemoteBook, val book: Book) {
    /** Its book on this device. */
    val here: String? get() = file.bookId
    override fun equals(other: Any?) = other is CloudFile && file == other.file && book == other.book
    override fun hashCode() = file.hashCode()
}

/** The files the search means, the new ones apart from those on the shelf; `all` counts every file, whatever is searched for. */
internal class Folder(val new: List<CloudFile>, val here: List<CloudFile>, val all: Int)

/** `stays`: files that were new a moment ago. They stay among the new ones when they have come: a list that runs away under the finger is no list. */
internal fun folderOf(files: List<RemoteBook>, peeks: Map<String, RemotePeek>, query: String, stays: Set<String> = emptySet()): Folder {
    val words = query.trim().lowercase(Locale.ROOT)
    val shown = files.map { CloudFile(it, bookOf(it, peeks[it.name])) }.filter { one ->
        words.isEmpty() || listOf(one.file.name, one.book.title, one.book.author, one.book.series).any { words in it.lowercase(Locale.ROOT) }
    }
    val (new, here) = shown.partition { it.here == null || it.file.name in stays }
    return Folder(new, here, files.size)
}

/** How the page is laid out. */
private class Sheet(val phone: Boolean, val wide: Boolean) {
    val side: Dp = if (phone) 16.dp else 28.dp
}

/**
 * All book files of the folder in Dropbox with covers and titles, read from parts of the files. A tap opens a book that is here, and
 * brings another one first. `open` gets the id of a book on this device; `settings` leads to where one signs in.
 */
@Composable
fun CloudShelf(files: CloudBooks, cloud: Cloud, fetches: Fetches, open: (String) -> Unit, settings: () -> Unit, close: () -> Unit) {
    BackHandler(onBack = close)
    LaunchedEffect(cloud.signedIn) {
        files.recall()
        files.askAlong(all = true)
    }
    val list = files.files
    // After the list has come its new files are looked into, and the page says so as long as it lasts.
    val busy = files.loading || files.looking
    val grid = rememberLazyGridState()
    // Asked anew by the reader himself everything goes to its place, but what he looks at does not move.
    var round by remember { mutableIntStateOf(0) }
    val ask: () -> Unit = {
        if (!busy) {
            grid.requestScrollToItem(grid.firstVisibleItemIndex, grid.firstVisibleItemScrollOffset)
            round++
            files.askAlong(all = true)
        }
    }
    var query by rememberSaveable { mutableStateOf("") }
    var onlyNew by rememberSaveable { mutableStateOf(false) }
    var journal by remember { mutableStateOf(false) }
    BoxWithConstraints(Modifier.fillMaxSize().skyOf().clearOfBars(), contentAlignment = Alignment.TopCenter) {
        val room = maxWidth / LocalDensity.current.fontScale.coerceAtLeast(1f)
        val sheet = Sheet(phone = room < 600.dp, wide = room >= 860.dp)
        val stays = remember(round) { HashSet<String>() }
        val folder = remember(list, files.peeks, query, stays) {
            for (file in list.orEmpty()) if (file.bookId == null) stays += file.name
            folderOf(list.orEmpty(), files.peeks, query, stays)
        }
        val search: @Composable (Modifier) -> Unit = { Search(query, it) { words -> query = words } }
        val filter: @Composable () -> Unit = {
            val sign: (@Composable () -> Unit)? = if (onlyNew) ({ Sign(Signs.CHECK, size = 17.dp, line = 2.6f) { if (eink) text else soft } }) else null
            Choice("Только новые", onlyNew, role = Role.Checkbox, high = 44.dp, sign = sign) { onlyNew = !onlyNew }
        }
        Column(Modifier.widthIn(max = 1320.dp).fillMaxSize()) {
            Head(cloud, sheet, busy, ask, close) {
                if (folder.all == 0) return@Head
                search(Modifier.width(320.dp))
                Spacer(Modifier.width(10.dp))
                filter()
                Spacer(Modifier.width(6.dp))
            }
            if (!cloud.signedIn) return@Column Missing(
                "Dropbox не${NBSP}подключён",
                "Подключите его, и здесь появятся книги из${NBSP}вашей папки с${NBSP}обложками, а${NBSP}место в${NBSP}книге станет общим с${NBSP}компьютером и${NBSP}Moon+ Reader",
                "Подключить", settings, sign = Signs.CLOUD
            )
            val exchange: @Composable (Modifier) -> Unit = { ExchangeLine(cloud, oneLine = !sheet.phone, it, settings) { journal = true } }
            val trouble = files.error
            if (folder.all == 0) {
                exchange(Modifier.padding(horizontal = sheet.side).padding(top = 4.dp))
                // Refused, the lamp above says what helps.
                fun button(words: String) = words.takeUnless { cloud.refused }
                return@Column when {
                    list == null && trouble == null -> Missing("Смотрим, что лежит в${NBSP}папке", "", null, {}, Signs.FOLDER, busy = true)
                    list == null -> Missing("Папка не${NBSP}открылась", trouble.orEmpty(), button("Повторить"), ask, Signs.CLOUD_WRONG, busy, wrong = true)
                    else -> Missing(
                        "В${NBSP}папке пока нет книг", "Положите файлы книг в${NBSP}${cloud.root}, и${NBSP}они появятся здесь", button("Обновить"), ask, Signs.FOLDER, busy
                    )
                }
            }
            // Refused, it is the same as in the line of the exchange, and asking once more would not help.
            Trouble(trouble.takeUnless { cloud.refused }, busy, sheet, ask)
            Files(files, fetches, folder, onlyNew, query, sheet, grid, refused = cloud.refused, press = rememberPress(fetches, cloud, open), showAll = {
                query = ""
                onlyNew = false
            }) {
                exchange(Modifier)
                if (!sheet.wide) Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    search(Modifier.weight(1f))
                    Spacer(Modifier.width(4.dp))
                    filter()
                }
            }
        }
    }
    if (journal) Journal(cloud.log) { journal = false }
}

/** Back, what page this is and which folder it shows, and the one more look into it. It alone stays when the books are scrolled; `tools` stand there where there is room. */
@Composable
private fun Head(cloud: Cloud, sheet: Sheet, busy: Boolean, ask: () -> Unit, close: () -> Unit, tools: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = sheet.side - 13.dp, end = sheet.side - 12.dp).heightIn(min = 64.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        RoundButton(Signs.BACK, "Назад", signSize = 25.dp, action = close)
        Column(Modifier.weight(1f).padding(start = 6.dp)) {
            Words("Dropbox", figureLetters(29f), Modifier.semantics { heading() }, maxLines = 1)
            if (cloud.signedIn) Words("Папка ${cloud.root}", sayLetters(13.5f, FontWeight.Medium), maxLines = 1) { quiet }
        }
        if (!cloud.signedIn) return@Row
        if (sheet.wide) tools()
        if (busy) Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) { Turning(23.dp, "Обновляется") }
        else RoundButton(Signs.TURN, "Обновить список", action = ask)
    }
}

@Composable
private fun Search(query: String, modifier: Modifier, change: (String) -> Unit) {
    val empty: (@Composable RowScope.() -> Unit)? = if (query.isEmpty()) null else ({ RoundButton(Signs.CROSS, "Стереть", size = 44.dp, signSize = 19.dp) { change("") } })
    // Large letters leave no room for all that can be looked for.
    val hint = if (LocalDensity.current.fontScale > 1.15f) "Найти" else "Книга, автор, серия"
    Field(query, change, modifier, hint = hint, sign = Signs.SEARCH, round = 22f, high = 44f, after = empty)
}

/** What a press on a book does. One that has to be brought first opens when it is here, but only while this page is still looked at. */
@Composable
private fun rememberPress(fetches: Fetches, cloud: Cloud, open: (String) -> Unit): (CloudFile) -> Unit {
    val opening by rememberUpdatedState(open)
    val layers = LocalLayers.current
    val wished = remember { arrayOf<Book?>(null) }
    DisposableEffect(fetches) { onDispose { wished[0]?.let(fetches::forget) } }
    return remember(fetches, cloud) {
        { one ->
            wished[0]?.let(fetches::forget)
            wished[0] = one.book
            val here = one.here
            when {
                here != null -> opening(here)
                cloud.refused -> layers.say("Сначала войдите в Dropbox заново")
                else -> fetches.fetch(one.book) { opening(it) }
            }
        }
    }
}

/** The books of the folder: the new ones, then those that are on this device already. What stands `above` them goes with them when they are scrolled. */
@Composable
private fun Files(
    files: CloudBooks, fetches: Fetches, folder: Folder, onlyNew: Boolean, query: String, sheet: Sheet, grid: LazyGridState, refused: Boolean,
    press: (CloudFile) -> Unit, showAll: () -> Unit, above: @Composable ColumnScope.() -> Unit,
) = BoxWithConstraints(Modifier.fillMaxSize().imePadding()) {
    val density = LocalDensity.current
    // Letters that are larger need wider covers, or every title would be cut.
    val least = (if (sheet.phone) 100.dp else 136.dp) * density.fontScale.coerceIn(1f, 1.5f)
    val gap = if (sheet.phone) 14.dp else 28.dp
    val room = maxWidth - sheet.side * 2
    val columns = ((room + gap) / (least + gap)).toInt().coerceAtLeast(1)
    val wide = (room - gap * (columns - 1)) / columns
    // One height for all covers: the grid gives a pixel more to some of its columns, and rows would stand crooked.
    val high = with(density) { (wide * 1.5f).toPx().roundToInt().toDp() }
    val still = LocalLook.current.still
    LazyVerticalGrid(
        GridCells.Fixed(columns), Modifier.fillMaxSize(), grid,
        PaddingValues(start = sheet.side, end = sheet.side, top = 4.dp, bottom = 32.dp + pageFoot()),
        horizontalArrangement = Arrangement.spacedBy(gap), verticalArrangement = Arrangement.spacedBy(if (sheet.phone) 18.dp else 24.dp),
    ) {
        fun books(list: List<CloudFile>, new: Boolean) = items(list, key = { it.file.name }, contentType = { "book" }) { one ->
            FileTile(
                one, new, wide, high, looking = one.file.name !in files.peeks && one.file.name !in files.unread, fetches, able = !refused, press,
                // They come and go softly; flying past each other they would only be in the way.
                if (still) Modifier else Modifier.animateItem(answering(), null, answering())
            )
        }
        line("above") { Column(content = above) }
        if (folder.new.isNotEmpty()) {
            line("new") { NewHead(folder.new, fetches, sheet.phone, able = !refused) }
            books(folder.new, new = true)
        }
        if (folder.here.isNotEmpty() && !onlyNew) {
            line("here") { GroupHead("Уже на${NBSP}полке", folder.here.size, share = { 1f }, dot = false, top = if (folder.new.isEmpty()) 0.dp else 10.dp) }
            books(folder.here, new = false)
        }
        if (folder.new.isEmpty() && (onlyNew || folder.here.isEmpty())) line("nothing") {
            val all = "Показать все книги"
            if (query.isNotBlank()) {
                val about = if (onlyNew && folder.here.isNotEmpty()) "Среди новых такой книги нет, а${NBSP}на${NBSP}полке есть" else "Такой книги в${NBSP}папке нет"
                Told("Ничего не${NBSP}нашлось", about, all, showAll, Signs.SEARCH)
            } else Told("Новых книг нет", "Всё, что лежит в${NBSP}папке, уже на${NBSP}полке: ${counted(folder.all.toLong(), "книга", "книги", "книг")}", all, showAll, Signs.CHECK)
        }
    }
}

private fun LazyGridScope.line(key: String, content: @Composable () -> Unit) = item(key, span = { GridItemSpan(maxLineSpan) }, contentType = "line") { content() }

/** The list could not be asked for; what was seen the last time is still there. It stands above the books and does not scroll away: nobody would find it there. */
@Composable
private fun Trouble(words: String?, busy: Boolean, sheet: Sheet, again: () -> Unit) {
    val still = LocalLook.current.still
    // What it said last, for the moment of folding.
    val last = remember { arrayOf("") }
    if (words != null) last[0] = words
    AnimatedVisibility(
        words != null, enter = if (still) EnterTransition.None else expandVertically(answering()) + fadeIn(answering()),
        exit = if (still) ExitTransition.None else shrinkVertically(answering()) + fadeOut(answering()),
    ) {
        Row(
            Modifier
                .padding(horizontal = sheet.side).padding(top = 2.dp, bottom = 6.dp)
                .fillMaxWidth()
                .ground(RoundedCornerShape(16.dp)) { if (eink) room else well.copy(alpha = 0.55f) }
                .semantics { liveRegion = LiveRegionMode.Polite }
                .heightIn(min = 52.dp)
                .padding(start = 14.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Sign(Signs.CLOUD_WRONG, size = 22.dp) { wrong }
            Spacer(Modifier.width(12.dp))
            Words(last[0], sayLetters(15f, FontWeight.Medium), Modifier.weight(1f).padding(vertical = 8.dp), maxLines = 3) { wrong }
            if (busy) Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) { Turning(21.dp, "Ещё раз") }
            else PlainButton("Повторить", action = again)
        }
    }
}

/** The page has nothing to show, and says why and what helps. */
@Composable
private fun Missing(title: String, about: String, button: String?, act: () -> Unit, sign: String, busy: Boolean = false, wrong: Boolean = false) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        // The light of the moon ends inside of what scrolls, or its edge would cut it.
        Box(Modifier.verticalScroll(rememberScrollState()).padding(bottom = pageFoot())) { Told(title, about, button.takeUnless { busy }, act, sign, busy, wrong) }
    }
}

@Composable
private fun Told(title: String, about: String, button: String?, act: () -> Unit, sign: String, busy: Boolean = false, wrong: Boolean = false) =
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 460.dp).padding(horizontal = 28.dp, vertical = 48.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Moon(sign, busy)
            Words(title, titleLetters(29f), Modifier.padding(top = 26.dp).semantics { heading() }, TextAlign.Center) { this.title }
            if (about.isNotEmpty()) Words(about, sayLetters(15.5f, FontWeight.Medium, 22f), Modifier.padding(top = 10.dp), TextAlign.Center) { if (wrong) this.wrong else quiet }
            if (button != null) LampButton(button, Modifier.padding(top = 24.dp), action = act)
        }
    }

/** A sign on a small moon, for a page that has nothing else to show. While something is under way the lamp runs round it. */
@Composable
private fun Moon(sign: String, busy: Boolean) {
    val look = LocalLook.current
    val halo = rememberHalo()
    Box(
        Modifier.size(128.dp).drawBehind {
            val c = look.now
            val radius = size.width / 2
            if (!c.eink) {
                with(halo) { draw(center, radius * 0.7f, radius, c.glow.copy(alpha = if (c.dark) 0.8f else 0.36f)) }
                drawCircle(Brush.verticalGradient(listOf(c.moonTop, c.moonLow)), radius)
            }
            drawCircle(if (c.eink) c.text else c.line.copy(alpha = 0.45f), radius, style = Stroke(1.dp.toPx()))
        },
        contentAlignment = Alignment.Center
    ) {
        Sign(sign, size = 48.dp, line = 1.4f) { if (eink) text else title }
        if (busy) Turning(128.dp, "Идёт")
    }
}

// ---- The exchange with the other devices.

/** How the last exchange went, one more on demand, and the journal of them. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ExchangeLine(cloud: Cloud, oneLine: Boolean, modifier: Modifier, settings: () -> Unit, journal: () -> Unit) {
    val refused = cloud.refused
    val said = if (cloud.syncing) "Сверяемся с${NBSP}другими устройствами" else if (refused) "Dropbox просит войти заново" else cloud.status ?: "Обмена ещё не${NBSP}было"
    val good = !refused && cloud.status?.startsWith("Синхронизировано") == true
    val never = !refused && cloud.status == null
    val state: @Composable (Modifier) -> Unit = { room ->
        Row(room, verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(30.dp), contentAlignment = Alignment.CenterStart) {
                if (cloud.syncing) Turning(22.dp, "Идёт обмен")
                else Sign(if (good) Signs.SYNCED else if (never) Signs.CLOUD else Signs.CLOUD_WRONG, size = 24.dp) { if (good) soft else if (never) quiet else wrong }
            }
            Spacer(Modifier.width(8.dp))
            Words(said, sayLetters(15.5f), maxLines = 3)
        }
    }
    val again: @Composable () -> Unit = {
        if (refused) LampButton("Войти заново", high = 44.dp, large = false, action = settings)
        else SoftButton("Синхронизировать", enabled = !cloud.syncing) { cloud.syncNow() }
    }
    if (oneLine) Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        state(Modifier.weight(1f, fill = false))
        Spacer(Modifier.width(22.dp))
        again()
        PlainButton("Журнал", sign = Signs.LIST, colour = { quiet }, action = journal)
    } else Column(modifier.fillMaxWidth()) {
        state(Modifier.heightIn(min = 34.dp))
        // With large letters the second one goes below instead of being cut.
        FlowRow(Modifier.padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(2.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            again()
            PlainButton("Журнал", colour = { quiet }, action = journal)
        }
    }
}

/** What the last exchanges said, the newest first. */
@Composable
private fun Journal(lines: List<String>, close: () -> Unit) = Drawer("Журнал", close, wide = 480.dp) {
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 24.dp, bottom = 26.dp)) {
        if (lines.isEmpty()) Words("С${NBSP}запуска программы обмена не${NBSP}было", sayLetters(15.5f, FontWeight.Medium)) { quiet }
        for (line in lines) Row(Modifier.fillMaxWidth().padding(vertical = 8.dp).semantics(mergeDescendants = true) {}) {
            val (time, words) = journalLine(line)
            Words(time, figureLetters(19f), Modifier.width(62.dp), maxLines = 1, softWrap = false) { if (eink) text else soft }
            Words(words, sayLetters(15.5f, FontWeight.Medium, 21f), Modifier.weight(1f))
        }
    }
}

/** "12:40 · Позиция отправлена" as its time and its words. */
internal fun journalLine(line: String): Pair<String, String> {
    val at = line.indexOf(" · ")
    return if (at in 1..11) line.take(at) to line.substring(at + 3) else "" to line
}
