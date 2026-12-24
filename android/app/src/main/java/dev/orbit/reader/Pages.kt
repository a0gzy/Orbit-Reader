package dev.orbit.reader

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Fetched
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Updates
import dev.orbit.reader.data.LARGEST
import dev.orbit.reader.data.isBookFile
import dev.orbit.reader.data.readAll
import dev.orbit.reader.data.tooLarge
import dev.orbit.reader.data.withEnding
import dev.orbit.reader.library.Book
import dev.orbit.reader.library.BookInfoDialog
import dev.orbit.reader.library.CloudShelf
import dev.orbit.reader.library.Fetches
import dev.orbit.reader.library.Hands
import dev.orbit.reader.library.LibraryScreen
import dev.orbit.reader.library.LibraryState
import dev.orbit.reader.library.Passage
import dev.orbit.reader.library.RemoveQuestion
import dev.orbit.reader.library.Renewal
import dev.orbit.reader.library.rememberLibraryView
import dev.orbit.reader.library.thumbnail
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.OrbitTheme
import dev.orbit.reader.look.Tints
import dev.orbit.reader.look.sky
import dev.orbit.reader.reader.ReaderScreen
import dev.orbit.reader.settings.SettingsPart
import dev.orbit.reader.settings.SettingsScreen
import dev.orbit.reader.settings.UpdateDialog
import dev.orbit.reader.stats.BookStatsScreen
import dev.orbit.reader.stats.StatsScreen
import dev.orbit.reader.stats.before
import dev.orbit.reader.ui.screenLockText
import dev.orbit.reader.ui.toggleScreenLock
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

// The pages of the app and the ways between them: library, the page of a book, statistics, settings, Dropbox.

/** What all pages share. There is one for the whole app; it outlives the window. */
@Stable
class Program(
    val state: LibraryState, val settings: Settings, val cloud: Cloud, val updates: Updates, val tints: Tints, val renewal: Renewal, scope: CoroutineScope,
) {
    /** Books on their way out of Dropbox; the place read elsewhere comes with them right away. */
    val fetches = Fetches(scope) { book -> state.fetch(book).onSuccess { cloud.syncNow(it, quiet = true) } }
}

private enum class Page { Shelf, Dropbox, Settings, Stats }

/** The light: the open page, the book one looks at, or the one in the sky. `incoming`: a file another app gave us, until it is `handled`. */
@Composable
fun Orbit(program: Program, incoming: Uri?, handled: () -> Unit) {
    val open = rememberSaveable { mutableStateOf<String?>(null) }
    val about = rememberSaveable { mutableStateOf<String?>(null) }
    val lit = open.value ?: about.value ?: program.state.sky?.book?.id
    val palette = if (lit != null && lit in program.tints.known) program.tints.of(lit).palette else program.settings.lampPalette
    CompositionLocalProvider(LocalTints provides program.tints) {
        OrbitTheme(program.settings.look, palette) {
            Pages(program, open, about, incoming, handled)
            NewVersions(program.updates)
        }
    }
}

/** New versions on GitHub, if the reader wants to hear about them, and a word after one has been installed. */
@Composable
private fun NewVersions(updates: Updates) {
    val layers = LocalLayers.current
    LaunchedEffect(updates) {
        updates.arrived()?.let { layers.say("Orbit Reader обновлён до версии $it") }
        updates.checkSoon()
    }
    LifecycleResumeEffect(updates) {
        updates.inFront = true
        onPauseOrDispose { updates.inFront = false }
    }
    // It came while its dialog was put away.
    val ready = if (updates.fetched is Fetched.Ready) updates.latest?.version else null
    var told by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(ready) {
        if (ready != null && ready != told && updates.offered == null) layers.say("Версия $ready скачана, установить её можно в настройках")
        if (ready != null) told = ready
    }
    UpdateDialog(updates)
}

@Composable
private fun Pages(program: Program, open: MutableState<String?>, aboutBook: MutableState<String?>, incoming: Uri?, handled: () -> Unit) {
    val state = program.state
    val library = state.library
    val settings = program.settings
    val cloud = program.cloud
    val fetches = program.fetches
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val layers = LocalLayers.current
    val look = LocalLook.current
    val passage = remember { Passage() }
    val view = rememberLibraryView()
    var reading by open
    var about by aboutBook
    // A place chosen on the orbit or on the map of the book. For this one opening only, so it is not saved:
    // when the screen is made anew the book opens where it was left.
    // Characters of the book before it: while old books are read anew their chapters may become other ones, the text stays.
    var chosen by remember { mutableStateOf<Long?>(null) }
    // The page was left and is on its way out.
    var closing by remember { mutableStateOf(false) }
    var page by rememberSaveable { mutableStateOf(Page.Shelf) }
    // The part of the settings that something else leads to.
    var part by rememberSaveable { mutableStateOf<SettingsPart?>(null) }
    fun set(to: SettingsPart?) {
        part = to
        page = Page.Settings
    }
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<Book?>(null) }
    // What was looked for comes back with the app after the system has closed it.
    var kept by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(Unit) {
        if (state.query.isEmpty()) state.query = kept
        snapshotFlow { state.query }.collect { kept = it }
    }

    /** The cover of a book for its way between shelf and page, at least so `wide`; null when nothing has to be seen of it. */
    suspend fun coverOf(id: String, wide: Int = 360): ImageBitmap? = state.books[id]?.coverPath
        ?.let { path -> withContext(Dispatchers.IO) { runCatching { thumbnail(path, wide)?.asImageBitmap() }.getOrNull() } }
    suspend fun pictureOf(id: String): ImageBitmap? = if (look.still || page != Page.Shelf || about != null) null else view.pictureOf(id) ?: coverOf(id)
    fun placeOf(id: String) = if (page == Page.Shelf && about == null) view.placeOf(id, state.sky?.book?.id) else null
    fun glowOf(id: String) = Night.ofBook(program.tints.of(id).palette).core

    fun openAt(id: String, from: Long?) {
        if (reading == id && !closing) return
        closing = false
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            val picture = pictureOf(id)
            // From now on another book may give the light, but this one still hangs where it was pressed.
            val place = placeOf(id)
            chosen = from
            state.opened()
            reading = id
            passage.go(true, id, { place }, picture, glowOf(id), look.still) { coverOf(id, SHARP) }
        }
    }

    fun close(id: String) {
        if (closing) return
        closing = true
        cloud.syncAuto(id)
        scope.launch {
            // The sky shall hang there with the new place; when the disk is slow it comes a moment later.
            val fresh = launch { state.refresh() }
            withTimeoutOrNull(300) { fresh.join() }
            passage.go(false, id, { placeOf(id) }, pictureOf(id), glowOf(id), look.still) { coverOf(id, SHARP) }
            if (closing) {
                reading = null
                chosen = null
                closing = false
            }
        }
    }

    // The shelf follows the chosen group, order, filter and search at once, and whatever came from other devices. One round after the other:
    // covers that come out of Dropbox one by one must not break off a round again and again, or at the first start there would be no shelf for long.
    LaunchedEffect(state) {
        snapshotFlow {
            listOf(
                settings.shelfGroup, settings.shelfSort, state.query, state.onlyCloud, settings.shows(Settings.UNREAD), settings.shows(Settings.READING),
                settings.shows(Settings.FINISHED), cloud.moved, cloud.shelfVersion, cloud.signedIn, state.files.files, state.files.peeks,
            )
        }.collect { state.refresh() }
    }
    // After a round of the exchange the folder may have new books, too. It is not asked at every turn of a page.
    LaunchedEffect(cloud.shelfVersion, cloud.signedIn) {
        // Along with whatever goes on: every round of the exchange begins this effect anew, and would break off the looking into the files.
        if (cloud.signedIn && cloud.autoSync && System.currentTimeMillis() - state.files.asked > ASK_AGAIN) state.files.askAlong()
    }

    // Books that an older version has read out of their files are read once more, as long as nobody reads one himself.
    val free = reading == null
    LaunchedEffect(program, free) { if (free) program.renewal.run { state.refresh() } }

    suspend fun add(files: List<Pair<String, () -> ByteArray>>): LibraryState.Added? {
        val added = state.add(files) ?: return null
        layers.say(added.words)
        // One of them may lie in the folder in Dropbox, and would stand on the shelf twice until somebody asks.
        if (added.ids.isNotEmpty() && cloud.signedIn) state.files.askAlong()
        return added
    }

    LaunchedEffect(library) {
        // Books copied over USB into the app's "import" folder are picked up
        // at start; a convenient way to load many files at once.
        val folder = context.getExternalFilesDir("import")
        val waiting = withContext(Dispatchers.IO) {
            folder?.listFiles { file -> file.isFile && isBookFile(file.name) }?.associateWith(File::length).orEmpty()
        }
        val missed = add(waiting.map { (file, size) -> file.name to { if (size > LARGEST) tooLarge() else file.readBytes() } })?.missed.orEmpty()
        withContext(Dispatchers.IO) {
            for ((file, size) in waiting) when {
                // It has grown: it is still on its way over the cable, and the next start takes it.
                file.length() != size -> Unit
                file.name !in missed -> file.delete()
                // Kept, but under another name: under its own it would be read, and complained about, at every start.
                else -> file.renameTo(File(folder, "${file.name}.failed"))
            }
        }
    }

    // "Открыть с помощью Orbit" from a file manager, a browser or Telegram.
    LaunchedEffect(incoming) {
        val uri = incoming ?: return@LaunchedEffect
        val added = add(listOf(displayName(context, uri) to { bytesOf(context, uri) }))
        added?.ids?.firstOrNull()?.let { openAt(it, null) }
        // Cleared last: clearing it restarts this effect and would cancel the work.
        handled()
    }

    // At the start and at every return the other devices are asked for news, and
    // leaving the app sends them what was read (the reader does both itself while
    // a book is open).
    LifecycleResumeEffect(cloud) {
        if (reading == null) {
            cloud.syncAuto(null)
            // Another day may have begun, and the shelf tells what was read today.
            if (state.shelf.known) scope.launch { state.refresh() }
        }
        onPauseOrDispose { if (reading == null) cloud.syncAuto(null) }
    }
    // The statistics count what was read elsewhere too, so they ask for it as they open.
    val counting = page == Page.Stats || about != null
    LaunchedEffect(counting) { if (counting) cloud.syncAuto(null) }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        scope.launch { add(uris.map { uri -> displayName(context, uri) to { bytesOf(context, uri) } }) }
    }

    fun fetch(book: Book, show: Boolean) = fetches.fetch(book) { id ->
        if (!show) layers.say("«${book.name}» теперь на полке")
        else scope.launch {
            // The place read elsewhere shall be there when the page opens, but nobody waits long for it.
            withTimeoutOrNull(2_500) { snapshotFlow { cloud.syncing }.first { it }; snapshotFlow { cloud.syncing }.first { !it } }
            if (reading == null) openAt(id, null)
        }
    }
    // The page about Dropbox tells beside every book why it did not come; elsewhere it has to be said.
    LaunchedEffect(fetches) {
        var told = fetches.failed.keys
        snapshotFlow { fetches.failed }.collect { failed ->
            if (page != Page.Dropbox) (failed.keys - told).firstOrNull()?.let { layers.say("Не удалось скачать: ${failed[it]}") }
            told = failed.keys
        }
    }

    val configuration = LocalConfiguration.current
    val turned by rememberUpdatedState(configuration)
    val hands = remember(cloud.signedIn) {
        Hands(
            read = { book, spot ->
                val map = state.sky?.takeIf { it.book.id == book.id }?.map
                if (book.here) openAt(book.id, spot?.let { map?.before(it.chapter, it.within) }) else fetch(book, true)
            },
            lift = { scope.launch(start = CoroutineStart.UNDISPATCHED) { state.lift(it) } },
            about = { if (it.here) about = it.id else layers.say("Книга ещё в Dropbox. Скачайте её, и здесь будет всё о ней") },
            edit = { editing = it.id },
            like = { scope.launch { state.like(it)?.let(layers::say) }; cloud.syncSoon(null, 3_000) },
            remove = { if (it.here) removing = it else scope.launch { layers.say(state.putAway(it)) } },
            upload = if (cloud.signedIn) { book ->
                scope.launch {
                    layers.say("Сохраняем «${book.name}» в Dropbox…")
                    layers.say(state.upload(book))
                    cloud.syncNow(book.id, quiet = true)
                    state.files.askAlong()
                }
            } else null,
            fetch = ::fetch,
            add = { picker.launch(arrayOf("*/*")) },
            stats = { page = Page.Stats },
            settings = { set(null) },
            // Where nobody is signed in there is nothing to see yet but the way to do it.
            dropbox = { if (cloud.signedIn && !cloud.refused) page = Page.Dropbox else set(SettingsPart.Dropbox) },
            lockScreen = {
                toggleScreenLock(settings, turned)
                layers.say(screenLockText(settings.screenLock))
            },
            goal = state::aim,
        )
    }

    // Under everything: where one page gives way to another nothing foreign shines through.
    Box(Modifier.fillMaxSize().sky())
    val book = reading
    // While the cover is on its way both screens are there; otherwise the page alone.
    if (book == null || passage.going || closing) {
        Box(Modifier.fillMaxSize().graphicsLayer { alpha = if (reading == null && !passage.going) 1f else passage.library }) {
            val shown = about?.let { "about:$it" } ?: page.name
            AnimatedContent(shown, transitionSpec = {
                if (look.still) EnterTransition.None togetherWith ExitTransition.None else fadeIn(tween(220)) togetherWith fadeOut(tween(140))
            }, label = "pages") { now ->
                when {
                    now.startsWith("about:") -> BookStatsScreen(
                        library, settings, now.removePrefix("about:"), cloud.shelfVersion, cloud.exchange,
                        open = { openAt(it, null) }, openAt = ::openAt, changed = {
                            scope.launch { state.refresh() }
                            cloud.syncSoon(null, 3_000)
                        },
                    ) { about = null }
                    now == Page.Settings.name -> SettingsScreen(library, settings, cloud, program.updates, part, { id -> state.books[id]?.let(hands.lift) }) { page = Page.Shelf }
                    now == Page.Stats.name -> StatsScreen(
                        library, settings, cloud.shelfVersion, cloud.exchange, open = { openAt(it, null) }, openAt = ::openAt, changed = {
                            scope.launch { state.refresh() }
                            cloud.syncSoon(null, 3_000)
                        },
                    ) { page = Page.Shelf }
                    now == Page.Dropbox.name -> CloudShelf(state.files, cloud, fetches, open = { openAt(it, null) }, settings = { set(SettingsPart.Dropbox) }) { page = Page.Shelf }
                    else -> LibraryScreen(state, view, hands, passage, fetches.coming + fetches.waiting)
                }
            }
        }
    }
    if (book != null) {
        // Another book opened over this one from a file manager starts from
        // nothing: the text and the place of the first must not leak into it.
        key(book) {
            Box(Modifier.fillMaxSize().graphicsLayer { alpha = passage.page }) {
                ReaderScreen(library, settings, cloud, book, chosen) { close(book) }
            }
        }
    }
    if (passage.going) {
        passage.Cover(two = configuration.screenWidthDp >= 840 && configuration.screenWidthDp > configuration.screenHeightDp && settings.spread && !settings.scrollMode)
        // Nothing can be pressed while two screens change places.
        Box(Modifier.fillMaxSize().pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent().changes.forEach { it.consume() } } })
    }

    editing?.let { id ->
        BookInfoDialog(library, id, close = { editing = null }, saved = {
            editing = null
            scope.launch { state.refresh() }
            // The other devices get the new series and tags soon.
            cloud.syncSoon(null, 3_000)
        })
    }
    removing?.let { gone ->
        RemoveQuestion(gone, act = { delete ->
            removing = null
            scope.launch { layers.say(state.remove(gone, delete)) }
        }, close = { removing = null })
    }
}

/** So wide is a cover, in pixels, that lies over a whole page. */
private const val SHARP = 900

/** Ten minutes: until then the folder in Dropbox is not asked again by itself. */
private const val ASK_AGAIN = 10 * 60_000L

private fun bytesOf(context: Context, uri: Uri): ByteArray {
    // Not every app says how large its file is.
    val size = runCatching { context.contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } }.getOrNull() ?: -1L
    return context.contentResolver.openInputStream(uri)?.use { readAll(it, size) } ?: throw IllegalStateException("файл не читается")
}

private fun displayName(context: Context, uri: Uri): String {
    val found = runCatching {
        context.contentResolver
            .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
    }.getOrNull()
    val name = found ?: uri.lastPathSegment?.substringAfterLast('/') ?: "book"
    return if (isBookFile(name)) name else withEnding(name, context.contentResolver.getType(uri))
}
