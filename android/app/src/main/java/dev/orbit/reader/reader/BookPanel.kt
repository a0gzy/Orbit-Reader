package dev.orbit.reader.reader

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed as gridItemsIndexed
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookImage
import dev.orbit.reader.ui.BackArrow
import dev.orbit.reader.ui.BookmarkGlyph
import dev.orbit.reader.ui.CrossGlyph
import dev.orbit.reader.ui.PictureGlyph
import dev.orbit.reader.ui.SortGlyph
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

enum class PanelTab { Chapters, Bookmarks, Pictures, Search }

/**
 * The side panel of the reader, as in Moon+: chapters, bookmarks and the
 * pictures of the book. Pictures come in the order the text shows them.
 */
@Composable
fun BookPanel(
    controller: ReaderController,
    initial: PanelTab,
    close: () -> Unit,
    open: (chapter: Int, offset: Int) -> Unit,
    view: (picture: Int) -> Unit = {},
) {
    var tab by rememberSaveable(initial) { mutableStateOf(initial) }
    var reversed by rememberSaveable { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    Column(Modifier.fillMaxSize().background(colors.surfaceContainer)) {
        Row(
            Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(Modifier.clickable(onClick = close).padding(10.dp)) { BackArrow(colors.onSurface) }
            Row(
                Modifier
                    .weight(1f)
                    .horizontalScroll(androidx.compose.foundation.rememberScrollState()),
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically
            ) {
                TabLabel("Главы", tab == PanelTab.Chapters) { tab = PanelTab.Chapters }
                TabLabel("Закладки", tab == PanelTab.Bookmarks) { tab = PanelTab.Bookmarks }
                TabLabel(null, tab == PanelTab.Pictures) { tab = PanelTab.Pictures }
                TabLabel(null, tab == PanelTab.Search, search = true) { tab = PanelTab.Search }
            }
            Box(
                Modifier
                    .clickable(enabled = tab == PanelTab.Chapters) { reversed = !reversed }
                    .padding(10.dp)
            ) {
                if (tab == PanelTab.Chapters) {
                    SortGlyph(if (reversed) colors.primary else colors.onSurfaceVariant, size = 22.dp)
                } else {
                    Spacer(Modifier.size(22.dp))
                }
            }
        }
        HorizontalDivider(color = colors.outlineVariant)
        Box(Modifier.weight(1f)) {
            when (tab) {
                PanelTab.Chapters -> Chapters(controller, reversed, open)
                PanelTab.Bookmarks -> Bookmarks(controller, open)
                PanelTab.Pictures -> PictureGrid(controller, view)
                PanelTab.Search -> SearchTab(controller, open)
            }
        }
        HorizontalDivider(color = colors.outlineVariant)
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp).height(40.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            when (tab) {
                PanelTab.Bookmarks -> Button(
                    onClick = { controller.toggleBookmark() },
                    Modifier.fillMaxWidth(),
                    enabled = controller.current?.let { controller.marksOn(it).isEmpty() } == true
                ) { Text("Добавить закладку") }
                PanelTab.Pictures -> Text(
                    controller.images?.let { "Картинок: ${it.size}, по порядку в книге" }.orEmpty(),
                    color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium
                )
                PanelTab.Search -> Text(
                    controller.searchHits?.let { hits ->
                        when {
                            controller.searchQuery.isBlank() -> "Регистр и «ё» не важны"
                            hits.size >= 500 -> "Найдено больше 500 мест, показаны первые"
                            else -> "Найдено мест: ${hits.size}"
                        }
                    } ?: "Ищем…",
                    color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium
                )
                PanelTab.Chapters -> {
                    val total = controller.outline?.chapters?.size ?: 0
                    Text(
                        controller.sectionTitle(),
                        Modifier.weight(1f),
                        color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                        maxLines = 1, overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        " (${controller.chapterIndex + 1}/$total)",
                        color = colors.onSurface, style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }
    }
}

@Composable
private fun TabLabel(text: String?, selected: Boolean, search: Boolean = false, select: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val color = if (selected) colors.onSurface else colors.onSurfaceVariant
    Column(
        Modifier.clickable(onClick = select).padding(horizontal = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(Modifier.height(44.dp), contentAlignment = Alignment.Center) {
            if (text != null) {
                Text(
                    text, color = color, style = MaterialTheme.typography.titleMedium,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    maxLines = 1, softWrap = false
                )
            } else if (search) {
                dev.orbit.reader.ui.SearchGlyph(color, size = 24.dp)
            } else {
                PictureGlyph(color, size = 26.dp)
            }
        }
        Box(
            Modifier
                .width(if (text != null) 64.dp else 30.dp)
                .height(3.dp)
                .background(
                    if (selected) colors.primary else colors.surfaceContainer,
                    RoundedCornerShape(2.dp)
                )
        )
    }
}

/** One decimal, as everywhere else in the app. */
private fun percent(fraction: Float): String =
    String.format(java.util.Locale.forLanguageTag("ru"), "%.1f %%", fraction.coerceIn(0f, 1f) * 100f)

@Composable
private fun Chapters(controller: ReaderController, reversed: Boolean, open: (Int, Int) -> Unit) {
    val outline = controller.outline ?: return
    val colors = MaterialTheme.colorScheme
    // Books without a table of contents still have chapters.
    val entries = remember(outline) {
        if (outline.toc.isNotEmpty()) {
            outline.toc.map { Triple(it.title, it.chapter.toInt(), it.offset.toInt()) }
        } else {
            outline.chapters.mapIndexed { index, chapter -> Triple(chapter.title, index, 0) }
        }
    }
    val chapter = controller.chapterIndex
    val offset = controller.chapterOffset
    val here = entries.indexOfLast { it.second < chapter || (it.second == chapter && it.third <= offset) }
    val shown = if (reversed) entries.asReversed() else entries
    val at = if (reversed) entries.size - 1 - here else here
    val list = rememberLazyListState(initialFirstVisibleItemIndex = (at - 3).coerceAtLeast(0))
    LaunchedEffect(reversed) { list.scrollToItem((at - 3).coerceAtLeast(0)) }
    val length = outline.length.toLong().coerceAtLeast(1)
    LazyColumn(Modifier.fillMaxSize(), state = list) {
        itemsIndexed(shown) { index, entry ->
            val position = if (reversed) entries.size - 1 - index else index
            val active = position == here
            val passed = position < here
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable { open(entry.second, entry.third) }
                    .background(if (active) colors.primaryContainer else colors.surfaceContainer)
                    .padding(horizontal = 24.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    entry.first,
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.bodyLarge,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                    color = when {
                        active -> colors.onPrimaryContainer
                        passed -> colors.onSurfaceVariant
                        else -> colors.onSurface
                    },
                    maxLines = 2, overflow = TextOverflow.Ellipsis
                )
                Spacer(Modifier.width(12.dp))
                val start = outline.chapters.getOrNull(entry.second)?.start?.toLong() ?: 0L
                Text(
                    percent(((start + entry.third).toDouble() / length).toFloat()),
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.onSurfaceVariant
                )
            }
            HorizontalDivider(color = colors.outlineVariant.copy(alpha = 0.5f))
        }
    }
}

@Composable
private fun Bookmarks(controller: ReaderController, open: (Int, Int) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val marks = controller.bookmarks
    if (marks.isEmpty()) {
        Column(
            Modifier.fillMaxSize().padding(32.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            BookmarkGlyph(colors.outline, filled = false, size = 64.dp)
            Spacer(Modifier.height(16.dp))
            Text("Нет закладок", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(8.dp))
            Text(
                "Нажмите на верхний правый угол страницы, чтобы добавить закладку во время чтения",
                color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                textAlign = TextAlign.Center
            )
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        itemsIndexed(marks) { _, mark ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable { open(mark.chapter.toInt(), mark.offset.toInt()) }
                    .padding(start = 20.dp, top = 12.dp, bottom = 12.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                BookmarkGlyph(colors.primary, filled = true, size = 20.dp)
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            mark.section, Modifier.weight(1f),
                            style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant,
                            maxLines = 1, overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            percent(mark.percent),
                            style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                    Text(
                        mark.snippet,
                        style = MaterialTheme.typography.bodyLarge, fontFamily = FontFamily.Serif,
                        maxLines = 3, overflow = TextOverflow.Ellipsis
                    )
                }
                Box(
                    Modifier.clickable { controller.removeBookmark(mark) }.padding(14.dp)
                ) { CrossGlyph(colors.onSurfaceVariant) }
            }
            HorizontalDivider(color = colors.outlineVariant.copy(alpha = 0.5f))
        }
    }
}

@Composable
private fun PictureGrid(controller: ReaderController, view: (Int) -> Unit) {
    LaunchedEffect(controller) { controller.loadImages() }
    val colors = MaterialTheme.colorScheme
    val images = controller.images
    when {
        images == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator()
        }
        images.isEmpty() -> Box(Modifier.fillMaxSize().padding(32.dp), contentAlignment = Alignment.Center) {
            Text("В книге нет картинок", color = colors.onSurfaceVariant)
        }
        else -> {
            val outline = controller.outline
            LazyVerticalGrid(
                GridCells.Adaptive(150.dp),
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                gridItemsIndexed(images, key = { _, image -> image.path }) { index, image ->
                    Column(
                        Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .clickable { view(index) }
                            .padding(4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Thumbnail(image, Modifier.fillMaxWidth().height(190.dp))
                        Spacer(Modifier.height(6.dp))
                        val chapter = outline?.chapters?.getOrNull(image.chapter.toInt())?.title.orEmpty()
                        Text(
                            "${index + 1}. $chapter",
                            style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant,
                            maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun Thumbnail(image: BookImage, modifier: Modifier) {
    val bitmap by produceState<Bitmap?>(null, image.path) {
        value = withContext(Dispatchers.IO) { Pictures.load(image.path, 320, 400) }
    }
    Box(modifier, contentAlignment = Alignment.Center) {
        val shown = bitmap
        if (shown != null) {
            Image(
                shown.asImageBitmap(), image.alt,
                Modifier.fillMaxSize(), contentScale = ContentScale.Fit
            )
        } else {
            PictureGlyph(MaterialTheme.colorScheme.outline, size = 40.dp)
        }
    }
}

@Composable
private fun SearchTab(controller: ReaderController, open: (Int, Int) -> Unit) {
    val colors = MaterialTheme.colorScheme
    var query by rememberSaveable { mutableStateOf(controller.searchQuery) }
    Column(Modifier.fillMaxSize()) {
        androidx.compose.material3.OutlinedTextField(
            query, { query = it },
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            placeholder = { Text("Слово или фраза") },
            singleLine = true,
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                imeAction = androidx.compose.ui.text.input.ImeAction.Search
            ),
            keyboardActions = androidx.compose.foundation.text.KeyboardActions(
                onSearch = { controller.search(query) }
            ),
            trailingIcon = {
                androidx.compose.material3.TextButton(onClick = { controller.search(query) }) { Text("Найти") }
            }
        )
        val hits = controller.searchHits
        when {
            hits == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            hits.isEmpty() && controller.searchQuery.isNotBlank() -> Box(
                Modifier.fillMaxSize().padding(32.dp), contentAlignment = Alignment.Center
            ) { Text("Ничего не найдено", color = colors.onSurfaceVariant) }
            else -> LazyColumn(Modifier.fillMaxSize()) {
                itemsIndexed(hits) { _, hit ->
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .clickable { open(hit.chapter.toInt(), hit.offset.toInt()) }
                            .padding(horizontal = 20.dp, vertical = 10.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                hit.section, Modifier.weight(1f),
                                style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant,
                                maxLines = 1, overflow = TextOverflow.Ellipsis
                            )
                            Text(percent(hit.percent), style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
                        }
                        Spacer(Modifier.height(4.dp))
                        val start = hit.markStart.toInt()
                        val end = start + hit.markLength.toInt()
                        val shown = androidx.compose.ui.text.buildAnnotatedString {
                            val text = hit.snippet
                            // Offsets are in characters; Kotlin strings count UTF-16 units.
                            val from = text.offsetByCodePoints(0, start.coerceAtMost(text.codePointCount(0, text.length)))
                            val to = text.offsetByCodePoints(0, end.coerceAtMost(text.codePointCount(0, text.length)))
                            append(text.substring(0, from))
                            pushStyle(
                                androidx.compose.ui.text.SpanStyle(
                                    background = colors.primaryContainer,
                                    color = colors.onPrimaryContainer,
                                    fontWeight = FontWeight.SemiBold
                                )
                            )
                            append(text.substring(from, to))
                            pop()
                            append(text.substring(to))
                        }
                        Text(
                            shown, style = MaterialTheme.typography.bodyLarge, fontFamily = FontFamily.Serif,
                            maxLines = 3, overflow = TextOverflow.Ellipsis
                        )
                    }
                    HorizontalDivider(color = colors.outlineVariant.copy(alpha = 0.5f))
                }
            }
        }
    }
}
