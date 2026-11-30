package dev.orbit.reader.library

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.core.ShelfSection
import dev.orbit.reader.core.ShelfSort
import dev.orbit.reader.data.Settings
import dev.orbit.reader.ui.SortGlyph
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.floor
import kotlin.math.roundToInt

fun groupLabel(group: ShelfGroup): String = when (group) {
    ShelfGroup.ALL -> "Все книги"
    ShelfGroup.FAVORITES -> "Избранное"
    ShelfGroup.SERIES -> "По серии"
    ShelfGroup.AUTHOR -> "По автору"
    ShelfGroup.TAG -> "По тегу"
    ShelfGroup.RATING -> "Рейтинги"
    ShelfGroup.FORMAT -> "По формату"
}

private fun sortLabel(sort: ShelfSort): String = when (sort) {
    ShelfSort.RECENT -> "Список последних"
    ShelfSort.TITLE -> "По названию книги"
    ShelfSort.AUTHOR -> "По автору"
    ShelfSort.ADDED -> "По времени добавления"
    ShelfSort.PROGRESS -> "По прочитанному"
}

/** "2" for 2.0, "2.5" otherwise, as the core writes numbers in a series. */
fun indexText(index: Float): String =
    if (index == floor(index)) index.toInt().toString() else index.toString()

@Composable
fun LibraryScreen(
    sections: List<ShelfSection>,
    continueBook: BookCard?,
    empty: Boolean,
    settings: Settings,
    query: String,
    onQuery: (String) -> Unit,
    status: String?,
    busy: Boolean,
    onOpen: (String) -> Unit,
    onAdd: () -> Unit,
    onInfo: (String) -> Unit,
    onRemove: (BookCard) -> Unit,
    onUpload: ((BookCard) -> Unit)?,
) {
    var sorting by remember { mutableStateOf(false) }
    var searching by remember { mutableStateOf(query.isNotEmpty()) }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        LazyVerticalGrid(
            columns = GridCells.Adaptive(132.dp),
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                Column {
                    val narrow = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp < 600
                    val actions: @Composable () -> Unit = {
                        TextButton(onClick = {
                            searching = !searching
                            if (!searching) onQuery("")
                        }) { Text(if (searching) "Закрыть" else "Поиск") }
                        Box(
                            Modifier
                                .clip(CircleShape)
                                .clickable { sorting = true }
                                .padding(12.dp)
                        ) { SortGlyph(MaterialTheme.colorScheme.onSurface) }
                        Spacer(Modifier.width(8.dp))
                        Button(onClick = onAdd, enabled = !busy) { Text(if (narrow) "Добавить" else "Добавить книгу") }
                    }
                    if (narrow) {
                        // A phone: the title on its own line, the buttons under it.
                        GroupMenu(settings)
                        Row(
                            Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.End,
                            verticalAlignment = Alignment.CenterVertically
                        ) { actions() }
                    } else {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(
                                    "ORBIT",
                                    style = MaterialTheme.typography.labelLarge,
                                    color = MaterialTheme.colorScheme.primary
                                )
                                GroupMenu(settings)
                            }
                            actions()
                        }
                    }
                    if (searching) {
                        Spacer(Modifier.height(12.dp))
                        OutlinedTextField(
                            query, onQuery,
                            Modifier.fillMaxWidth(),
                            placeholder = { Text("Название, автор, серия или тег") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search)
                        )
                    }
                }
            }
            if (status != null) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Text(
                        status,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
            if (continueBook != null && settings.shelfGroup == ShelfGroup.ALL && query.isEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    ContinueCard(continueBook) { onOpen(continueBook.id) }
                }
            }
            if (empty) {
                item(span = { GridItemSpan(maxLineSpan) }) { EmptyShelf(busy) }
            } else if (sections.all { it.books.isEmpty() }) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Text(
                        if (settings.shelfGroup == ShelfGroup.FAVORITES) {
                            "В избранном пока ничего нет. Отметьте книгу в «Информации»."
                        } else {
                            "Ни одна книга не подходит. Измените поиск или фильтр."
                        },
                        Modifier.padding(vertical = 32.dp),
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
            for (section in sections) {
                if (section.title.isNotEmpty()) {
                    item(span = { GridItemSpan(maxLineSpan) }, key = "section:" + section.title) {
                        SectionHeader(section)
                    }
                }
                items(section.books, key = { section.title + "/" + it.id }) { book ->
                    BookTile(
                        book,
                        showIndex = settings.shelfGroup == ShelfGroup.SERIES,
                        open = { onOpen(book.id) },
                        info = { onInfo(book.id) },
                        remove = { onRemove(book) },
                        upload = onUpload?.let { send -> { send(book) } },
                    )
                }
            }
        }
    }
    if (sorting) SortDialog(settings) { sorting = false }
}

/** The title of the shelf is the menu of groups, as "Все книги ▾" in Moon+. */
@Composable
private fun GroupMenu(settings: Settings) {
    var open by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable { open = true }
                .padding(end = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(groupLabel(settings.shelfGroup), style = MaterialTheme.typography.headlineMedium)
            Text(" ▾", style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        DropdownMenu(open, onDismissRequest = { open = false }) {
            for (group in ShelfGroup.entries) {
                DropdownMenuItem(
                    text = {
                        Text(
                            groupLabel(group),
                            fontWeight = if (group == settings.shelfGroup) FontWeight.SemiBold else FontWeight.Normal
                        )
                    },
                    onClick = {
                        settings.shelfGroup = group
                        open = false
                    }
                )
            }
        }
    }
}

@Composable
private fun SortDialog(settings: Settings, close: () -> Unit) {
    AlertDialog(
        onDismissRequest = close,
        confirmButton = { TextButton(onClick = close) { Text("Готово") } },
        title = { Text("Полка") },
        text = {
            // One under the other: fits a phone as well as a tablet.
            Column(
                Modifier.verticalScroll(androidx.compose.foundation.rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                Column {
                    Text("Сортировать", style = MaterialTheme.typography.titleSmall)
                    for (sort in ShelfSort.entries) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clickable { settings.shelfSort = sort },
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            RadioButton(settings.shelfSort == sort, onClick = { settings.shelfSort = sort })
                            Text(sortLabel(sort), style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    if (settings.shelfGroup == ShelfGroup.SERIES) {
                        Text(
                            "Внутри серии книги идут по номеру.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
                Column {
                    Text("Фильтр", style = MaterialTheme.typography.titleSmall)
                    for ((kind, label) in listOf(
                        Settings.UNREAD to "Непрочитанные",
                        Settings.READING to "Читаемые",
                        Settings.FINISHED to "Прочитанные",
                    )) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clickable { settings.setShows(kind, !settings.shows(kind)) },
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Checkbox(settings.shows(kind), onCheckedChange = { settings.setShows(kind, it) })
                            Text(label, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            }
        }
    )
}

@Composable
private fun SectionHeader(section: ShelfSection) {
    Column(Modifier.padding(top = 8.dp)) {
        Row(verticalAlignment = Alignment.Bottom) {
            Text(
                section.title,
                Modifier.weight(1f, fill = false),
                style = MaterialTheme.typography.titleLarge,
                fontFamily = FontFamily.Serif,
                maxLines = 1, overflow = TextOverflow.Ellipsis
            )
            Spacer(Modifier.width(10.dp))
            Text(
                "${section.books.size}",
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        Spacer(Modifier.height(6.dp))
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    }
}

@Composable
private fun EmptyShelf(busy: Boolean) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 56.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Text(
            if (busy) "Добавляем книгу…" else "Здесь пока нет книг",
            style = MaterialTheme.typography.titleMedium
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "Нажмите «Добавить книгу» и выберите файл EPUB или FB2.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center
        )
    }
}

@Composable
private fun ContinueCard(book: BookCard, open: () -> Unit) {
    Surface(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .clickable(onClick = open),
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = RoundedCornerShape(16.dp)
    ) {
        Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Cover(book, Modifier.width(72.dp), badge = false)
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    "ПРОДОЛЖИТЬ ЧТЕНИЕ",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.primary
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    book.title,
                    style = MaterialTheme.typography.titleLarge,
                    fontFamily = FontFamily.Serif,
                    maxLines = 2, overflow = TextOverflow.Ellipsis
                )
                Text(
                    book.author,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1, overflow = TextOverflow.Ellipsis
                )
                Spacer(Modifier.height(10.dp))
                Progress(book)
            }
        }
    }
}

@Composable
private fun Progress(book: BookCard) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        LinearProgressIndicator(
            progress = { book.percent.coerceIn(0f, 1f) },
            modifier = Modifier
                .weight(1f)
                .height(4.dp)
                .clip(RoundedCornerShape(2.dp)),
            trackColor = MaterialTheme.colorScheme.surfaceContainerHighest,
            drawStopIndicator = {},
            gapSize = 0.dp,
        )
        Spacer(Modifier.width(10.dp))
        Text(
            "${(book.percent * 100).roundToInt()} %",
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun BookTile(
    book: BookCard,
    showIndex: Boolean,
    open: () -> Unit,
    info: () -> Unit,
    remove: () -> Unit,
    upload: (() -> Unit)?,
) {
    var menu by remember { mutableStateOf(false) }
    Column(
        Modifier
            .clip(RoundedCornerShape(10.dp))
            .combinedClickable(onClick = open, onLongClick = { menu = true })
    ) {
        Box {
            Cover(book, Modifier.fillMaxWidth(), badge = true)
            // The "⋮" of Moon+ in the corner of the cover.
            Box(
                Modifier
                    .align(Alignment.BottomStart)
                    .padding(4.dp)
                    .clip(CircleShape)
                    .clickable { menu = true }
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            ) {
                Text("⋮", color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.Bold)
            }
            DropdownMenu(menu, onDismissRequest = { menu = false }) {
                DropdownMenuItem(text = { Text("Открыть") }, onClick = { menu = false; open() })
                DropdownMenuItem(text = { Text("Информация") }, onClick = { menu = false; info() })
                if (upload != null) {
                    DropdownMenuItem(text = { Text("Сохранить в Dropbox") }, onClick = { menu = false; upload() })
                }
                DropdownMenuItem(text = { Text("Убрать с полки") }, onClick = { menu = false; remove() })
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            book.title,
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.Medium,
            maxLines = 2, overflow = TextOverflow.Ellipsis
        )
        val series = book.series
        val second = when {
            series != null && showIndex -> book.seriesIndex?.let { "№ ${indexText(it)} · ${book.author}" } ?: book.author
            series != null -> series + (book.seriesIndex?.let { " · ${indexText(it)}" } ?: "")
            else -> book.author
        }
        Text(
            second,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1, overflow = TextOverflow.Ellipsis
        )
        if (book.rating > 0u || book.favorite) {
            Text(
                (if (book.favorite) "♥ " else "") + "★".repeat(book.rating.toInt()),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary
            )
        }
    }
}

/** The cover of a book, or its title on a plain card when it has none. */
@Composable
private fun Cover(book: BookCard, modifier: Modifier = Modifier, badge: Boolean) {
    val picture by produceState<Bitmap?>(null, book.coverPath) {
        val path = book.coverPath
        value = if (path == null) null else withContext(Dispatchers.IO) { thumbnail(path) }
    }
    Box(
        modifier
            .aspectRatio(2f / 3f)
            .clip(RoundedCornerShape(6.dp))
            .background(MaterialTheme.colorScheme.primaryContainer),
        contentAlignment = Alignment.Center
    ) {
        val bitmap = picture
        if (bitmap != null) {
            Image(
                bitmap.asImageBitmap(),
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop
            )
        } else {
            Text(
                book.title,
                Modifier.padding(10.dp),
                style = MaterialTheme.typography.bodyMedium,
                fontFamily = FontFamily.Serif,
                color = MaterialTheme.colorScheme.onPrimaryContainer,
                textAlign = TextAlign.Center,
                maxLines = 5, overflow = TextOverflow.Ellipsis
            )
        }
        // Moon+ shows how much is read in a circle on the cover of opened books.
        if (badge && (book.started || book.updatedAt > 0uL)) {
            Box(
                Modifier
                    .align(Alignment.BottomEnd)
                    .padding(6.dp)
                    .size(38.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.5f))
                    .border(1.dp, Color.White.copy(alpha = 0.7f), CircleShape),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    badgePercent(book.percent),
                    color = Color.White,
                    fontSize = if (book.percent >= 0.9995f) 10.sp else 12.sp,
                    maxLines = 1
                )
            }
        }
    }
}

/** Whole percent; 100 only at the very end, as on the Windows shelf. */
private fun badgePercent(fraction: Float): String {
    val p = fraction.coerceIn(0f, 1f) * 100f
    return if (p >= 99.95f) "100%" else "${floor(p).toInt().coerceAtMost(99)}%"
}

internal fun thumbnail(path: String): Bitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path, bounds)
    if (bounds.outWidth <= 0) return null
    var sample = 1
    while (bounds.outWidth / (sample * 2) >= 360) sample *= 2
    return try {
        BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
    } catch (_: OutOfMemoryError) {
        null
    }
}
