package dev.orbit.reader

import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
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
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Settings
import dev.orbit.reader.library.LibraryScreen
import dev.orbit.reader.reader.ReaderScreen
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

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val app = application as OrbitApp
        setContent {
            OrbitTheme(app.settings.theme) {
                val library = app.library
                library.fold(
                    onSuccess = { Orbit(it, app.settings) },
                    onFailure = { Broken(it.message ?: it.toString()) },
                )
            }
        }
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

@Composable
private fun Orbit(library: OrbitLibrary, settings: Settings) {
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    var books by remember { mutableStateOf<List<BookCard>>(emptyList()) }
    var lastBook by remember { mutableStateOf<String?>(null) }
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var status by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    suspend fun refresh() {
        val (list, last) = withContext(Dispatchers.IO) { library.books() to library.lastBook() }
        books = list
        lastBook = last
    }

    suspend fun add(files: List<Pair<String, () -> ByteArray>>) {
        if (files.isEmpty()) return
        busy = true
        val problems = ArrayList<String>()
        var added = 0
        for ((name, read) in files) {
            try {
                withContext(Dispatchers.IO) { library.addBook(name, read()) }
                added++
            } catch (failure: Exception) {
                problems += "$name: ${failure.message ?: failure}"
            }
        }
        refresh()
        busy = false
        status = when {
            problems.isNotEmpty() -> "Не удалось добавить: ${problems.joinToString("; ")}"
            added == 1 -> "Книга добавлена"
            else -> "Добавлено книг: $added"
        }
    }

    LaunchedEffect(library) {
        refresh()
        // Books copied over USB into the app's "import" folder are picked up
        // at start; a convenient way to load many files at once.
        val folder = context.getExternalFilesDir("import")
        val waiting = withContext(Dispatchers.IO) {
            folder?.listFiles { file -> file.isFile && supported(file.name) }?.toList().orEmpty()
        }
        add(waiting.map { file -> file.name to { file.readBytes() } })
        withContext(Dispatchers.IO) { waiting.forEach(File::delete) }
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
        ReaderScreen(library, settings, reading) {
            open = null
            scope.launch { refresh() }
        }
    } else {
        LibraryScreen(
            books = books,
            lastBook = lastBook,
            status = status,
            busy = busy,
            onOpen = { open = it },
            onAdd = { picker.launch(arrayOf("*/*")) },
        )
    }
}

private fun supported(name: String): Boolean =
    name.substringAfterLast('.', "").lowercase() in setOf("epub", "fb2", "txt", "md")

private fun displayName(context: Context, uri: Uri): String {
    val found = context.contentResolver
        .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
    return found ?: uri.lastPathSegment?.substringAfterLast('/') ?: "book"
}
