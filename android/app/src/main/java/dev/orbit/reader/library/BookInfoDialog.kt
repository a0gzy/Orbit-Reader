package dev.orbit.reader.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.PopupProperties
import dev.orbit.reader.core.BookEdit
import dev.orbit.reader.core.BookInfo
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ShelfNames
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.text.DateFormat
import java.util.Date
import java.util.Locale

/**
 * The information of a book, as in Moon+: title, author, series with its
 * number, tags, favourites with a category and a rating. Saved values only
 * override the file where they differ from it.
 */
@Composable
fun BookInfoDialog(library: OrbitLibrary, id: String, close: () -> Unit, saved: () -> Unit) {
    val scope = rememberCoroutineScope()
    var info by remember { mutableStateOf<BookInfo?>(null) }
    var names by remember { mutableStateOf<ShelfNames?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(id) {
        try {
            val (loaded, used) = withContext(Dispatchers.IO) { library.bookInfo(id) to library.shelfNames() }
            info = loaded
            names = used
        } catch (error: Exception) {
            failure = error.message ?: error.toString()
        }
    }
    val book = info
    if (book == null) {
        if (failure != null) {
            AlertDialog(
                onDismissRequest = close,
                confirmButton = { TextButton(onClick = close) { Text("Закрыть") } },
                text = { Text(failure.orEmpty()) }
            )
        }
        return
    }
    val card = book.card
    var title by remember(book) { mutableStateOf(card.title) }
    var author by remember(book) { mutableStateOf(card.author) }
    var series by remember(book) { mutableStateOf(card.series.orEmpty()) }
    var number by remember(book) { mutableStateOf(card.seriesIndex?.let(::indexText).orEmpty()) }
    var tags by remember(book) { mutableStateOf(card.tags.joinToString(", ")) }
    var favorite by remember(book) { mutableStateOf(card.favorite) }
    var category by remember(book) { mutableStateOf(card.category) }
    var rating by remember(book) { mutableStateOf(card.rating.toInt()) }

    AlertDialog(
        onDismissRequest = close,
        properties = DialogProperties(usePlatformDefaultWidth = false),
        modifier = Modifier
            .widthIn(max = 640.dp)
            .padding(24.dp),
        title = { Text("Информация") },
        confirmButton = {
            TextButton(onClick = {
                val edit = BookEdit(
                    title, author, series, number, tags, favorite, category, rating.toUByte()
                )
                scope.launch {
                    try {
                        withContext(Dispatchers.IO) { library.editBook(id, edit) }
                        saved()
                    } catch (error: Exception) {
                        failure = error.message ?: error.toString()
                    }
                }
            }) { Text("Сохранить") }
        },
        dismissButton = { TextButton(onClick = close) { Text("Отмена") } },
        text = {
            Column(
                Modifier
                    .heightIn(max = 560.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedTextField(
                    title, { title = it }, Modifier.fillMaxWidth(),
                    label = { Text("Название") }, singleLine = true,
                    supportingText = hint(title, book.fileTitle)
                )
                Suggested(
                    author, { author = it }, "Автор", names?.authors.orEmpty(),
                    hint(author, book.fileAuthor)
                )
                Row(verticalAlignment = Alignment.Top) {
                    Box(Modifier.weight(1f)) {
                        Suggested(series, { series = it }, "Серия", names?.series.orEmpty(), null)
                    }
                    Spacer(Modifier.width(10.dp))
                    OutlinedTextField(
                        number, { number = it }, Modifier.width(96.dp),
                        label = { Text("№") }, singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal)
                    )
                }
                Suggested(
                    tags, { tags = it }, "Теги через запятую", names?.tags.orEmpty(), null,
                    append = true
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Row(
                        Modifier.clickable { favorite = !favorite },
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(favorite, onCheckedChange = { favorite = it })
                        Text("Избранное")
                    }
                    Spacer(Modifier.width(12.dp))
                    Box(Modifier.weight(1f)) {
                        Suggested(
                            category, { category = it; if (it.isNotBlank()) favorite = true },
                            "Категория", names?.categories.orEmpty(), null
                        )
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Рейтинг", Modifier.width(90.dp))
                    for (star in 1..5) {
                        Text(
                            if (star <= rating) "★" else "☆",
                            Modifier
                                .clickable { rating = if (rating == star) 0 else star }
                                .padding(horizontal = 4.dp),
                            fontSize = 28.sp,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                }
                failure?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                HorizontalDivider()
                if (card.description.isNotBlank()) {
                    Text("Описание", style = MaterialTheme.typography.titleSmall)
                    Text(card.description, style = MaterialTheme.typography.bodyMedium)
                }
                val facts = buildList {
                    if (book.filename.isNotEmpty()) add(book.filename)
                    add("${card.format} · глав: ${card.chapters} · ${String.format(Locale.ROOT, "%.1f", card.size.toDouble() / 1_000_000)} МБ")
                    if (book.addedAt > 0uL) {
                        add("Добавлена: " + DateFormat.getDateInstance(DateFormat.LONG).format(Date(book.addedAt.toLong() * 1000)))
                    }
                    val hours = book.readingSeconds / 3600
                    add(String.format(Locale.forLanguageTag("ru"), "Часов чтения: %.2f · прочитано слов: %d", hours, book.wordsRead.toLong()))
                    add("Прочитано: ${(card.percent * 100).toInt()} %")
                }
                for (fact in facts) {
                    Text(fact, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    )
}

/** "В файле: …" under a field the reader changed. */
private fun hint(value: String, file: String): (@Composable () -> Unit)? =
    if (value.trim() != file && file.isNotBlank()) {
        { Text("В файле: $file") }
    } else {
        null
    }

/**
 * A text field that offers names already used on the shelf. With `append`
 * the chosen name is added after a comma instead of replacing the text.
 */
@Composable
private fun Suggested(
    value: String,
    change: (String) -> Unit,
    label: String,
    options: List<String>,
    supporting: (@Composable () -> Unit)?,
    append: Boolean = false,
) {
    var open by remember { mutableStateOf(false) }
    val typed = if (append) value.substringAfterLast(',').trim() else value.trim()
    val matching = options.filter {
        it.contains(typed, ignoreCase = true) && !it.equals(typed, ignoreCase = true) &&
            !(append && value.split(',').any { part -> part.trim().equals(it, ignoreCase = true) })
    }.take(8)
    Box {
        OutlinedTextField(
            value,
            {
                change(it)
                open = true
            },
            Modifier.fillMaxWidth(),
            label = { Text(label) },
            singleLine = true,
            supportingText = supporting,
            trailingIcon = if (options.isNotEmpty()) {
                { Text("▾", Modifier.clickable { open = !open }.padding(12.dp)) }
            } else null
        )
        DropdownMenu(
            open && matching.isNotEmpty(),
            onDismissRequest = { open = false },
            // Typing goes on while the suggestions are shown.
            properties = PopupProperties(focusable = false)
        ) {
            for (option in matching) {
                DropdownMenuItem(text = { Text(option) }, onClick = {
                    change(
                        if (append) {
                            val kept = value.split(',').map { it.trim() }.dropLast(1).filter { it.isNotEmpty() }
                            (kept + option).joinToString(", ")
                        } else {
                            option
                        }
                    )
                    open = false
                })
            }
        }
    }
}
