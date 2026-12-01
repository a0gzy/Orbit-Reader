package dev.orbit.reader

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ShelfSection
import dev.orbit.reader.core.ShelfView
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import dev.orbit.reader.library.BookInfoDialog
import dev.orbit.reader.library.CloudShelf
import dev.orbit.reader.library.LibraryScreen
import dev.orbit.reader.reader.ReaderScreen
import dev.orbit.reader.settings.SettingsScreen
import dev.orbit.reader.settings.StatsScreen
import dev.orbit.reader.ui.OrbitTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

class MainActivity : ComponentActivity() {
    /**
     * Set by the reader while a book is open: receives +1 for volume down and
     * -1 for volume up and tells whether it used the key.
     */
    var volumeKeys: ((Int) -> Boolean)? = null

    /** A book file another app asked us to open ("Открыть с помощью"). */
    private var incoming by mutableStateOf<Uri?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) incoming = viewed(intent)
        val app = application as OrbitApp
        setContent {
            OrbitTheme(app.settings.theme) {
                val library = app.library
                library.fold(
                    onSuccess = {
                        Orbit(it, app.settings, app.cloud, incoming) { incoming = null }
                        // New versions on GitHub, if the reader wants to hear about them.
                        androidx.compose.runtime.LaunchedEffect(Unit) { app.updates.checkSoon() }
                        dev.orbit.reader.settings.UpdateDialog(app.updates)
                    },
                    onFailure = { Broken(it.message ?: it.toString()) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        viewed(intent)?.let { incoming = it }
    }

    private fun viewed(intent: Intent?): Uri? =
        intent?.takeIf { it.action == Intent.ACTION_VIEW || it.action == Intent.ACTION_SEND }
            ?.let {
                it.data ?: it.clipData?.takeIf { clip -> clip.itemCount > 0 }?.getItemAt(0)?.uri
                    ?: androidx.core.content.IntentCompat.getParcelableExtra(it, Intent.EXTRA_STREAM, Uri::class.java)
            }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val direction = when (event.keyCode) {
            KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_PAGE_DOWN -> +1
            KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_PAGE_UP -> -1
            else -> 0
        }
        val handler = volumeKeys
        if (direction != 0 && handler != null) {
            // The key release is swallowed too, or the system shows its volume panel.
            if (event.action != KeyEvent.ACTION_DOWN) return true
            if (handler(direction)) return true
        }
        return super.dispatchKeyEvent(event)
    }
}

@Composable
private fun Broken(message: String) {
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Box(
            Modifier
                .fillMaxSize()
                .safeDrawingPadding()
                .padding(32.dp),
            contentAlignment = Alignment.Center
        ) {
            Text("Библиотека не открылась.\n$message", style = MaterialTheme.typography.bodyLarge)
        }
    }
}

private enum class Page { Shelf, Dropbox, Settings, Stats }

@Composable
private fun Orbit(
    library: OrbitLibrary,
    settings: Settings,
    cloud: Cloud,
    incoming: Uri?,
    handled: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var books by remember { mutableStateOf<List<BookCard>>(emptyList()) }
    var lastBook by remember { mutableStateOf<String?>(null) }
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var page by rememberSaveable { mutableStateOf(Page.Shelf) }
    var status by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var sections by remember { mutableStateOf<List<ShelfSection>>(emptyList()) }
    var query by rememberSaveable { mutableStateOf("") }
    var info by rememberSaveable { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<BookCard?>(null) }

    suspend fun refresh() {
        val view = ShelfView(
            settings.shelfGroup, settings.shelfSort,
            settings.shows(Settings.UNREAD), settings.shows(Settings.READING),
            settings.shows(Settings.FINISHED), query
        )
        val (list, last) = withContext(Dispatchers.IO) { library.books() to library.lastBook() }
        sections = withContext(Dispatchers.IO) { library.arrangeShelf(view) }
        books = list
        lastBook = last
    }

    // The shelf follows the chosen group, order, filter and search at once,
    // and whatever came from other devices.
    LaunchedEffect(
        settings.shelfGroup, settings.shelfSort, query,
        settings.shows(Settings.UNREAD), settings.shows(Settings.READING), settings.shows(Settings.FINISHED),
        cloud.moved, cloud.shelfVersion,
    ) { refresh() }

    /** Adds book files; returns the ids of the books added. */
    suspend fun add(files: List<Pair<String, () -> ByteArray>>): List<String> {
        if (files.isEmpty()) return emptyList()
        busy = true
        val problems = ArrayList<String>()
        val added = ArrayList<String>()
        try {
            for ((name, read) in files) {
                try {
                    added += withContext(Dispatchers.IO) { library.addBook(name, read()) }.id
                } catch (failure: kotlinx.coroutines.CancellationException) {
                    throw failure
                } catch (failure: Exception) {
                    problems += "$name: ${failure.message ?: failure}"
                }
            }
            refresh()
        } finally {
            busy = false
        }
        status = when {
            problems.isNotEmpty() -> "Не удалось добавить: ${problems.joinToString("; ")}"
            added.size == 1 -> "Книга добавлена"
            else -> "Добавлено книг: ${added.size}"
        }
        return added
    }

    LaunchedEffect(library) {
        refresh()
        // Positions read elsewhere since the app was last open.
        cloud.syncAuto(null)
        // Books copied over USB into the app's "import" folder are picked up
        // at start; a convenient way to load many files at once.
        val folder = context.getExternalFilesDir("import")
        val waiting = withContext(Dispatchers.IO) {
            folder?.listFiles { file -> file.isFile && supported(file.name) }?.toList().orEmpty()
        }
        add(waiting.map { file -> file.name to { file.readBytes() } })
        withContext(Dispatchers.IO) { waiting.forEach(File::delete) }
    }

    // "Открыть с помощью Orbit" from a file manager, a browser or Telegram.
    LaunchedEffect(incoming) {
        val uri = incoming ?: return@LaunchedEffect
        val name = displayName(context, uri)
        val ids = add(listOf(name to {
            context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: throw IllegalStateException("файл не читается")
        }))
        ids.firstOrNull()?.let { open = it }
        // Cleared last: clearing it restarts this effect and would cancel the work.
        handled()
    }

    // Leaving the app sends what was read to the other devices (the reader
    // does it itself while a book is open).
    LifecycleResumeEffect(cloud) {
        onPauseOrDispose { if (open == null) cloud.syncAuto(null) }
    }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        scope.launch {
            add(uris.map { uri ->
                displayName(context, uri) to {
                    context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: throw IllegalStateException("файл не читается")
                }
            })
        }
    }

    val reading = open
    if (reading != null) {
        ReaderScreen(library, settings, cloud, reading) {
            open = null
            cloud.syncAuto(reading)
            scope.launch { refresh() }
        }
        return
    }
    if (page == Page.Settings) {
        SettingsScreen(library, settings, cloud) { page = Page.Shelf }
        return
    }
    if (page == Page.Stats) {
        StatsScreen(library, open = { open = it }) { page = Page.Shelf }
        return
    }
    if (page == Page.Dropbox) {
        BackHandler { page = Page.Shelf }
    }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize().safeDrawingPadding()) {
            val narrow = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp < 600
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                PrimaryTabRow(
                    selectedTabIndex = if (page == Page.Dropbox) 1 else 0,
                    modifier = Modifier.weight(1f),
                    containerColor = MaterialTheme.colorScheme.background,
                ) {
                    Tab(page == Page.Shelf, onClick = { page = Page.Shelf }, text = { Text("Моя полка") })
                    Tab(page == Page.Dropbox, onClick = { page = Page.Dropbox }, text = { Text("Dropbox") })
                }
                if (cloud.syncing) {
                    CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(8.dp))
                }
                if (narrow) {
                    // A phone: the two pages go into a menu so the tabs keep their room.
                    var more by remember { mutableStateOf(false) }
                    Box {
                        TextButton(onClick = { more = true }) { Text("⋮", style = MaterialTheme.typography.titleLarge) }
                        androidx.compose.material3.DropdownMenu(more, onDismissRequest = { more = false }) {
                            androidx.compose.material3.DropdownMenuItem(
                                text = { Text("Статистика") }, onClick = { more = false; page = Page.Stats }
                            )
                            androidx.compose.material3.DropdownMenuItem(
                                text = { Text("Настройки") }, onClick = { more = false; page = Page.Settings }
                            )
                        }
                    }
                } else {
                    TextButton(onClick = { page = Page.Stats }) { Text("Статистика") }
                    TextButton(onClick = { page = Page.Settings }) { Text("Настройки") }
                }
            }
            if (page == Page.Dropbox) {
                CloudShelf(library, cloud, onOpen = { open = it }, onSettings = { page = Page.Settings })
            } else {
                LibraryScreen(
                    sections = sections,
                    continueBook = books.firstOrNull { it.id == lastBook && it.started },
                    empty = books.isEmpty(),
                    settings = settings,
                    query = query,
                    onQuery = { query = it },
                    status = status,
                    busy = busy,
                    onOpen = { open = it },
                    onAdd = { picker.launch(arrayOf("*/*")) },
                    onInfo = { info = it },
                    onRemove = { removing = it },
                    onUpload = if (cloud.signedIn) { book ->
                        scope.launch {
                            status = "Сохраняем «${book.title}» в Dropbox…"
                            status = withContext(Dispatchers.IO) {
                                runCatching { library.uploadToDropbox(cloud.config(), cloud.token(), book.id) }
                            }.fold(
                                { name -> "«$name» сохранена в Dropbox" },
                                { error -> "Не удалось сохранить в Dropbox: ${error.message ?: error}" }
                            )
                            cloud.syncNow(book.id, quiet = true)
                        }
                    } else null,
                )
            }
        }
    }
    info?.let { id ->
        BookInfoDialog(library, id, close = { info = null }, saved = {
            info = null
            scope.launch { refresh() }
            // The other devices get the new series and tags soon.
            cloud.syncSoon(null, 3_000)
        })
    }
    removing?.let { book ->
        var wipe by remember(book.id) { mutableStateOf(false) }
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text("Убрать книгу с полки?") },
            text = {
                Column {
                    Text(
                        if (wipe) {
                            "«${book.title}» будет удалена с устройства вместе с картинками. " +
                                "Позиция и закладки сохранятся: если добавить или скачать книгу снова, " +
                                "чтение продолжится с того же места."
                        } else {
                            "«${book.title}» пропадёт с полки, но останется на устройстве: " +
                                "добавить или скачать её снова можно мгновенно, без интернета."
                        }
                    )
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clickable { wipe = !wipe }
                            .padding(top = 12.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        androidx.compose.material3.Checkbox(wipe, onCheckedChange = { wipe = it })
                        Text("Удалить с устройства (${size(book.size)})")
                    }
                    Text(
                        "Файл в Dropbox не трогается.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    removing = null
                    val delete = wipe
                    scope.launch {
                        status = try {
                            withContext(Dispatchers.IO) {
                                if (delete) library.removeBook(book.id) else library.hideBook(book.id)
                            }
                            if (delete) "Книга удалена с устройства" else "Книга убрана с полки"
                        } catch (error: Exception) {
                            "Не удалось убрать книгу: ${error.message ?: error}"
                        }
                        refresh()
                    }
                }) { Text(if (wipe) "Удалить" else "Убрать") }
            },
            dismissButton = { TextButton(onClick = { removing = null }) { Text("Отмена") } }
        )
    }
}

private fun size(bytes: ULong): String =
    String.format(java.util.Locale.forLanguageTag("ru"), "%.1f МБ", bytes.toDouble() / 1_000_000)

private fun supported(name: String): Boolean =
    name.substringAfterLast('.', "").lowercase() in setOf("epub", "fb2", "txt", "md")

private fun displayName(context: Context, uri: Uri): String {
    val found = runCatching {
        context.contentResolver
            .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
    }.getOrNull()
    val name = found ?: uri.lastPathSegment?.substringAfterLast('/') ?: "book"
    // Some apps hand over files without an extension; guess it from the type.
    if (supported(name)) return name
    return when (context.contentResolver.getType(uri)) {
        "application/epub+zip" -> "$name.epub"
        "application/x-fictionbook+xml", "application/x-fictionbook", "text/fb2+xml" -> "$name.fb2"
        "text/plain" -> "$name.txt"
        else -> name
    }
}
