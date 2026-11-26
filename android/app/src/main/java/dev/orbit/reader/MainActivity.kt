package dev.orbit.reader

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookSummary
import dev.orbit.reader.core.parseBook
import dev.orbit.reader.core.parserVersion
import dev.orbit.reader.core.sampleBook
import dev.orbit.reader.ui.OrbitTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            OrbitTheme {
                CoreCheckScreen()
            }
        }
    }
}

private sealed interface Parsed {
    data object Working : Parsed
    data class Done(val book: BookSummary, val parser: UInt) : Parsed
    data class Failed(val message: String) : Parsed
}

/** Stage 2 check: the sample book is parsed by the Rust core and listed here. */
@Composable
private fun CoreCheckScreen() {
    val state by produceState<Parsed>(Parsed.Working) {
        value = withContext(Dispatchers.Default) {
            try {
                Parsed.Done(parseBook("sample.epub", sampleBook()), parserVersion())
            } catch (error: Throwable) {
                Parsed.Failed(error.message ?: error.toString())
            }
        }
    }
    Column(
        Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .safeDrawingPadding()
            .padding(horizontal = 24.dp, vertical = 16.dp)
    ) {
        Text(
            "ORBIT",
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.primary
        )
        Spacer(Modifier.height(8.dp))
        when (val parsed = state) {
            Parsed.Working -> Text("Разбираем книгу…", style = MaterialTheme.typography.bodyLarge)
            is Parsed.Failed -> Text(
                "Ядро не ответило: ${parsed.message}",
                color = MaterialTheme.colorScheme.error
            )
            is Parsed.Done -> BookOutline(parsed.book, parsed.parser)
        }
    }
}

@Composable
private fun BookOutline(book: BookSummary, parser: UInt) {
    Text(book.title, style = MaterialTheme.typography.headlineMedium, fontFamily = FontFamily.Serif)
    Text(
        "${book.author} · ${book.format}",
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant
    )
    Spacer(Modifier.height(4.dp))
    Text(
        "Разбор текста v$parser · ${book.textRevision.takeLast(12)}",
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant
    )
    Spacer(Modifier.height(16.dp))
    Text("Главы", style = MaterialTheme.typography.titleMedium)
    Spacer(Modifier.height(4.dp))
    LazyColumn(Modifier.fillMaxSize()) {
        itemsIndexed(book.chapters) { index, chapter ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(vertical = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(16.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    "${index + 1}",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.primary
                )
                Text(
                    chapter.title,
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.bodyLarge,
                    fontFamily = FontFamily.Serif,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    "${chapter.length} зн.",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }
    }
}
