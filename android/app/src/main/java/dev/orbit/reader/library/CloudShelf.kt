package dev.orbit.reader.library

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.data.Cloud
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import java.util.Locale

/**
 * The books in the Dropbox folder, with covers, titles and series read from
 * the files themselves (only the needed parts of each file are fetched).
 * A tap downloads a book onto the shelf or opens it when it is there.
 */
@Composable
fun CloudShelf(
    library: OrbitLibrary,
    cloud: Cloud,
    onOpen: (String) -> Unit,
    onSettings: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var books by remember { mutableStateOf<List<RemoteBook>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    var hideShelved by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    val peeks = remember { mutableStateMapOf<String, RemotePeek>() }
    val downloading = remember { mutableStateListOf<String>() }
    val failed = remember { mutableStateMapOf<String, String>() }
    val reading = remember { Semaphore(2) }

    fun load() {
        if (!cloud.signedIn) return
        loading = true
        error = null
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { library.remoteBooks(cloud.config(), cloud.token()) }
            }
            loading = false
            result.onSuccess { list ->
                books = list
                // What was seen before shows at once; the rest is read in the background.
                for (book in list) {
                    if (peeks.containsKey(book.name)) continue
                    val known = withContext(Dispatchers.IO) { library.remoteKnown(book) }
                    if (known != null) {
                        peeks[book.name] = known
                    } else {
                        launch {
                            reading.withPermit {
                                val peek = withContext(Dispatchers.IO) {
                                    runCatching { library.remotePeek(cloud.config(), cloud.token(), book) }.getOrNull()
                                }
                                if (peek != null) peeks[book.name] = peek
                            }
                        }
                    }
                }
            }.onFailure { error = it.message ?: it.toString() }
        }
    }

    fun download(book: RemoteBook, open: Boolean) {
        if (book.name in downloading) return
        downloading += book.name
        failed.remove(book.name)
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { library.downloadRemote(cloud.config(), cloud.token(), book) }
            }
            downloading -= book.name
            result.onSuccess { card ->
                books = books?.map { if (it.name == book.name) it.copy(bookId = card.id) else it }
                cloud.changedShelf()
                // The position from the other devices and Moon+ comes right away.
                cloud.syncNow(card.id, quiet = true)
                if (open) onOpen(card.id)
            }.onFailure { failed[book.name] = it.message ?: it.toString() }
        }
    }

    LaunchedEffect(cloud.signedIn) { load() }

    if (!cloud.signedIn) {
        Column(
            Modifier
                .fillMaxSize()
                .padding(32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Text("Dropbox не подключён", style = MaterialTheme.typography.titleLarge)
            Spacer(Modifier.height(8.dp))
            Text(
                "Подключите его в настройках: здесь появятся книги из папки Dropbox с обложками, " +
                    "а позиция будет общей с компьютером и Moon+ Reader.",
                textAlign = TextAlign.Center,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(16.dp))
            Button(onClick = onSettings) { Text("Открыть настройки") }
        }
        return
    }

    val all = books.orEmpty()
    val needle = query.trim().lowercase(Locale.ROOT)
    val shown = all.filter { book ->
        val peek = peeks[book.name]
        (!hideShelved || book.bookId == null) && (
            needle.isEmpty() || book.name.lowercase(Locale.ROOT).contains(needle) ||
                peek?.title?.lowercase(Locale.ROOT)?.contains(needle) == true ||
                peek?.author?.lowercase(Locale.ROOT)?.contains(needle) == true ||
                peek?.series?.lowercase(Locale.ROOT)?.contains(needle) == true
            )
    }
    val fresh = all.filter { it.bookId == null }
    LazyVerticalGrid(
        columns = GridCells.Adaptive(132.dp),
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(18.dp),
        verticalArrangement = Arrangement.spacedBy(22.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            // Title, then buttons and search wrapping onto new lines on a phone.
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Column {
                        Text("Книги в Dropbox", style = MaterialTheme.typography.headlineMedium)
                        Text(
                            buildString {
                                append(cloud.root)
                                if (books != null) append(" · ${all.size} книг, новых ${fresh.size}")
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                }
                @OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
                androidx.compose.foundation.layout.FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    OutlinedButton(onClick = { load() }, enabled = !loading) { Text("Обновить") }
                    Button(
                        onClick = { fresh.forEach { download(it, open = false) } },
                        enabled = fresh.isNotEmpty() && downloading.isEmpty()
                    ) { Text("Скачать новые") }
                    if (loading) CircularProgressIndicator(Modifier.size(28.dp).align(Alignment.CenterVertically))
                }
                @OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
                androidx.compose.foundation.layout.FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    OutlinedTextField(
                        query, { query = it }, Modifier.widthIn(min = 220.dp, max = 520.dp),
                        placeholder = { Text("Название, автор, серия") }, singleLine = true
                    )
                    Row(
                        Modifier.clickable { hideShelved = !hideShelved },
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(hideShelved, onCheckedChange = { hideShelved = it })
                        Text("Только новые")
                    }
                }
                error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        }
        items(shown, key = { it.name }) { book ->
            RemoteTile(
                book,
                peeks[book.name],
                downloading = book.name in downloading,
                failure = failed[book.name],
                open = {
                    val id = book.bookId
                    if (id != null) onOpen(id) else download(book, open = true)
                },
                download = { download(book, open = false) },
            )
        }
    }
}

@Composable
private fun RemoteTile(
    book: RemoteBook,
    peek: RemotePeek?,
    downloading: Boolean,
    failure: String?,
    open: () -> Unit,
    download: () -> Unit,
) {
    Column(
        Modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable(enabled = !downloading, onClick = open)
    ) {
        val title = peek?.title ?: book.name.substringBeforeLast('.')
        Box(
            Modifier
                .fillMaxWidth()
                .aspectRatio(2f / 3f)
                .clip(RoundedCornerShape(6.dp))
                .background(MaterialTheme.colorScheme.primaryContainer),
            contentAlignment = Alignment.Center
        ) {
            val path = peek?.coverPath
            val picture by produceState<Bitmap?>(null, path) {
                value = if (path == null) null else withContext(Dispatchers.IO) { thumbnail(path) }
            }
            val bitmap = picture
            if (bitmap != null) {
                Image(bitmap.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            } else {
                Text(
                    title, Modifier.padding(10.dp),
                    style = MaterialTheme.typography.bodyMedium, fontFamily = FontFamily.Serif,
                    color = MaterialTheme.colorScheme.onPrimaryContainer,
                    textAlign = TextAlign.Center, maxLines = 5, overflow = TextOverflow.Ellipsis
                )
            }
            if (peek == null) {
                CircularProgressIndicator(
                    Modifier
                        .align(Alignment.TopEnd)
                        .padding(8.dp)
                        .size(16.dp),
                    strokeWidth = 2.dp
                )
            }
            if (downloading) {
                Box(
                    Modifier
                        .fillMaxSize()
                        .background(MaterialTheme.colorScheme.scrim.copy(alpha = 0.45f)),
                    contentAlignment = Alignment.Center
                ) { CircularProgressIndicator() }
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(title, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium, maxLines = 2, overflow = TextOverflow.Ellipsis)
        val series = peek?.series
        val second = when {
            series != null -> series + (peek.seriesIndex?.let { " · ${indexText(it)}" } ?: "")
            peek != null && peek.author.isNotBlank() -> peek.author
            else -> "${book.name.substringAfterLast('.').uppercase(Locale.ROOT)} · ${size(book.size)}"
        }
        Text(second, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Spacer(Modifier.height(6.dp))
        when {
            book.bookId != null -> Text("✓ На полке", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
            downloading -> Text("Скачиваем…", style = MaterialTheme.typography.labelMedium)
            else -> FilledTonalButton(onClick = download, contentPadding = PaddingValues(horizontal = 12.dp, vertical = 2.dp)) {
                Text("Скачать · ${size(book.size)}", style = MaterialTheme.typography.labelMedium)
            }
        }
        failure?.let {
            Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.error, maxLines = 3)
        }
    }
}

private fun size(bytes: ULong): String {
    val mb = bytes.toDouble() / 1_000_000
    return if (mb >= 1) String.format(Locale.forLanguageTag("ru"), "%.1f МБ", mb) else "${(bytes.toLong() / 1000).coerceAtLeast(1)} КБ"
}
