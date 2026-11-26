package dev.orbit.reader.reader

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import dev.orbit.reader.MainActivity
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.ui.BackArrow
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

private const val LINE_SPACING = 1.45f

/** A page turn asked for by a tap, a key or the end of a swipe. */
private class Turn(val direction: Int)

private enum class Sheet { None, Contents, Appearance }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReaderScreen(library: OrbitLibrary, settings: Settings, bookId: String, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    val controller = remember(bookId) { ReaderController(library, bookId, scope) }
    var menu by remember { mutableStateOf(false) }
    var sheet by remember { mutableStateOf(Sheet.None) }
    val turns = remember { Channel<Turn>(Channel.UNLIMITED) }
    val slide = remember { Animatable(0f) }
    var busy by remember { mutableStateOf(false) }
    var screenWidth by remember { mutableFloatStateOf(1f) }

    val view = LocalView.current
    val activity = view.context as? Activity
    // Full screen while reading; the system bars come back with the menu.
    DisposableEffect(menu, activity) {
        val window = activity?.window
        if (window != null) {
            val bars = WindowCompat.getInsetsController(window, view)
            bars.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            if (menu) bars.show(WindowInsetsCompat.Type.systemBars())
            else bars.hide(WindowInsetsCompat.Type.systemBars())
        }
        onDispose {}
    }
    DisposableEffect(activity) {
        view.keepScreenOn = true
        val main = activity as? MainActivity
        // Volume keys turn pages while nothing covers the text.
        main?.volumeKeys = { direction ->
            if (menu || sheet != Sheet.None) {
                false
            } else {
                turns.trySend(Turn(direction))
                true
            }
        }
        onDispose {
            view.keepScreenOn = false
            main?.volumeKeys = null
            activity?.window?.let {
                WindowCompat.getInsetsController(it, view).show(WindowInsetsCompat.Type.systemBars())
            }
        }
    }

    BackHandler {
        when {
            sheet != Sheet.None -> sheet = Sheet.None
            menu -> menu = false
            else -> onClose()
        }
    }

    // Turns run one after another, so quick taps never overlap.
    LaunchedEffect(controller) {
        for (turn in turns) {
            busy = true
            val target = if (turn.direction > 0) controller.next else controller.previous
            if (target == null) {
                // The end of the book, or the next chapter is still being prepared.
                slide.animateTo(-turn.direction * screenWidth * 0.05f, tween(90))
                slide.animateTo(0f, tween(160))
            } else {
                slide.animateTo(
                    -turn.direction * screenWidth,
                    tween(220, easing = FastOutSlowInEasing)
                )
                controller.turn(turn.direction)
                slide.snapTo(0f)
            }
            busy = false
        }
    }

    val paper = MaterialTheme.colorScheme.background
    val ink = MaterialTheme.colorScheme.onBackground
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val cutout = WindowInsets.displayCutout.asPaddingValues()

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(paper)
    ) {
        val wide = maxWidth >= 840.dp && maxWidth > maxHeight
        val columns = if (wide && settings.spread) 2 else 1
        val side = if (maxWidth >= 600.dp) 44.dp else 22.dp
        val gutter = 56.dp
        val left = side + cutout.calculateStartPadding(direction)
        val right = side + cutout.calculateEndPadding(direction)
        val top = 46.dp + cutout.calculateTopPadding()
        val bottom = 42.dp + cutout.calculateBottomPadding()
        val leftPx = with(density) { left.toPx() }
        val topPx = with(density) { top.toPx() }
        val gutterPx = with(density) { gutter.toPx() }
        val contentWidth = with(density) { (maxWidth - left - right).toPx() }
        val pageWidth = ((contentWidth - gutterPx * (columns - 1)) / columns).roundToInt()
        val pageHeight = with(density) { (maxHeight - top - bottom).toPx() }.roundToInt()
        val textSize = with(density) { settings.fontSize.sp.toPx() }
        screenWidth = with(density) { maxWidth.toPx() }

        if (pageWidth > 0 && pageHeight > 0) {
            val style = PageStyle(
                pageWidth, pageHeight, textSize, LINE_SPACING, settings.justify, density.density
            )
            LaunchedEffect(style, columns) { controller.setViewport(style, columns) }
        }

        val current = controller.current
        val inkColor = ink.toArgb()
        Canvas(
            Modifier
                .fillMaxSize()
                .clipToBounds()
                .pointerInput(controller) {
                    detectTapGestures { tap ->
                        when {
                            menu -> menu = false
                            tap.x < size.width * 0.3f -> turns.trySend(Turn(-1))
                            tap.x > size.width * 0.7f -> turns.trySend(Turn(+1))
                            else -> menu = true
                        }
                    }
                }
                .pointerInput(controller) {
                    var dragging = false
                    detectHorizontalDragGestures(
                        onDragStart = { dragging = !busy && !menu },
                        onDragCancel = {
                            if (dragging) scope.launch { slide.animateTo(0f, tween(160)) }
                            dragging = false
                        },
                        onDragEnd = {
                            if (dragging) {
                                val moved = slide.value
                                val towards = if (moved < 0) +1 else -1
                                val neighbour =
                                    if (towards > 0) controller.next else controller.previous
                                scope.launch {
                                    if (abs(moved) > size.width * 0.12f && neighbour != null) {
                                        busy = true
                                        slide.animateTo(
                                            -towards * size.width.toFloat(),
                                            tween(180, easing = FastOutSlowInEasing)
                                        )
                                        controller.turn(towards)
                                        slide.snapTo(0f)
                                        busy = false
                                    } else {
                                        slide.animateTo(0f, tween(160))
                                    }
                                }
                            }
                            dragging = false
                        },
                    ) { change, amount ->
                        if (dragging) {
                            change.consume()
                            val wanted = slide.value + amount
                            val neighbour = if (wanted < 0) controller.next else controller.previous
                            // Without a page to show the finger meets resistance.
                            val step = if (neighbour == null) amount * 0.2f else amount
                            scope.launch { slide.snapTo(slide.value + step) }
                        }
                    }
                }
        ) {
            val shift = slide.value
            drawIntoCanvas { canvas ->
                val native = canvas.nativeCanvas
                fun draw(screen: Screen?, dx: Float) {
                    screen ?: return
                    for (column in 0 until screen.columns) {
                        native.save()
                        native.translate(
                            dx + leftPx + column * (screen.chapter.style.pageWidth + gutterPx), topPx
                        )
                        screen.chapter.draw(native, screen.left + column, inkColor)
                        native.restore()
                    }
                }
                draw(current, shift)
                if (shift < 0f) draw(controller.next, shift + size.width)
                if (shift > 0f) draw(controller.previous, shift - size.width)
            }
        }

        if (current == null) {
            val failure = controller.error
            if (failure == null) {
                CircularProgressIndicator(Modifier.align(Alignment.Center))
            } else {
                Column(
                    Modifier
                        .align(Alignment.Center)
                        .padding(32.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text("Книга не открылась", style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.height(8.dp))
                    Text(failure, color = muted, style = MaterialTheme.typography.bodyMedium)
                    Spacer(Modifier.height(16.dp))
                    Button(onClick = onClose) { Text("К библиотеке") }
                }
            }
        } else {
            // Quiet header and footer: where the reader is, nothing more.
            val section = controller.sectionTitle()
            val percent = percentText(controller.fraction())
            val pages = current.chapter.pageCount
            val shown = if (current.firstPage == current.lastPage) {
                "${current.firstPage + 1}"
            } else {
                "${current.firstPage + 1}–${current.lastPage + 1}"
            }
            Text(
                section,
                Modifier
                    .align(Alignment.TopStart)
                    .padding(start = left, end = right, top = top - 30.dp),
                color = muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis
            )
            Row(
                Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .padding(start = left, end = right, bottom = bottom - 30.dp),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text("$shown из $pages", color = muted, fontSize = 12.sp)
                Text(percent, color = muted, fontSize = 12.sp)
            }
        }

        // The menu: shown by a tap in the middle of the page.
        AnimatedVisibility(
            menu,
            Modifier.align(Alignment.TopCenter),
            enter = slideInVertically { -it } + fadeIn(),
            exit = slideOutVertically { -it } + fadeOut()
        ) {
            Surface(tonalElevation = 3.dp, shadowElevation = 6.dp) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .statusBarsPadding()
                        .windowInsetsPadding(WindowInsets.displayCutout)
                        .padding(horizontal = 4.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        Modifier
                            .clickable(onClick = onClose)
                            .padding(14.dp)
                    ) { BackArrow(ink) }
                    Column(Modifier.weight(1f)) {
                        Text(
                            controller.outline?.title.orEmpty(),
                            style = MaterialTheme.typography.titleMedium,
                            maxLines = 1, overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            controller.sectionTitle(),
                            style = MaterialTheme.typography.bodySmall, color = muted,
                            maxLines = 1, overflow = TextOverflow.Ellipsis
                        )
                    }
                    TextButton(onClick = { sheet = Sheet.Contents }) { Text("Оглавление") }
                    TextButton(onClick = { sheet = Sheet.Appearance }) { Text("Вид") }
                }
            }
        }
        AnimatedVisibility(
            menu && current != null,
            Modifier.align(Alignment.BottomCenter),
            enter = slideInVertically { it } + fadeIn(),
            exit = slideOutVertically { it } + fadeOut()
        ) {
            Surface(tonalElevation = 3.dp, shadowElevation = 6.dp) {
                var dragged by remember { mutableStateOf<Float?>(null) }
                Column(
                    Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .windowInsetsPadding(WindowInsets.displayCutout)
                        .padding(horizontal = 20.dp, vertical = 8.dp)
                ) {
                    Slider(
                        value = dragged ?: controller.fraction(),
                        onValueChange = { dragged = it },
                        onValueChangeFinished = {
                            dragged?.let { controller.goToFraction(it) }
                            dragged = null
                        }
                    )
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(
                            controller.sectionTitle(),
                            Modifier.weight(1f),
                            style = MaterialTheme.typography.bodySmall, color = muted,
                            maxLines = 1, overflow = TextOverflow.Ellipsis
                        )
                        Spacer(Modifier.width(16.dp))
                        Text(
                            percentText(dragged ?: controller.fraction()),
                            style = MaterialTheme.typography.bodySmall, color = muted
                        )
                    }
                }
            }
        }
    }

    if (sheet == Sheet.Contents) {
        ModalBottomSheet(onDismissRequest = { sheet = Sheet.None }) {
            Contents(controller) { chapter, offset ->
                controller.goTo(chapter, offset)
                sheet = Sheet.None
                menu = false
            }
        }
    }
    if (sheet == Sheet.Appearance) {
        ModalBottomSheet(onDismissRequest = { sheet = Sheet.None }) {
            Appearance(settings)
        }
    }
}

/** One decimal, as the Windows app and the sync file show progress. */
private fun percentText(fraction: Float): String =
    String.format(Locale.forLanguageTag("ru"), "%.1f %%", fraction.coerceIn(0f, 1f) * 100f)

@Composable
private fun Contents(controller: ReaderController, open: (Int, Int) -> Unit) {
    val outline = controller.outline ?: return
    // Books without a table of contents still have chapters.
    val entries = if (outline.toc.isNotEmpty()) {
        outline.toc.map { Triple(it.title, it.chapter.toInt(), it.offset.toInt()) }
    } else {
        outline.chapters.mapIndexed { index, chapter -> Triple(chapter.title, index, 0) }
    }
    val chapter = controller.chapterIndex
    val offset = controller.chapterOffset
    val here = entries.indexOfLast { it.second < chapter || (it.second == chapter && it.third <= offset) }
    val list = rememberLazyListState(initialFirstVisibleItemIndex = (here - 3).coerceAtLeast(0))
    Text(
        "Оглавление",
        Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        style = MaterialTheme.typography.titleLarge
    )
    LazyColumn(Modifier.fillMaxWidth(), state = list) {
        itemsIndexed(entries) { index, entry ->
            val active = index == here
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable { open(entry.second, entry.third) }
                    .background(
                        if (active) MaterialTheme.colorScheme.primaryContainer
                        else MaterialTheme.colorScheme.surfaceContainerLow
                    )
                    .padding(horizontal = 24.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    entry.first,
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.bodyLarge,
                    fontFamily = FontFamily.Serif,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                    color = if (active) MaterialTheme.colorScheme.onPrimaryContainer
                    else MaterialTheme.colorScheme.onSurface,
                    maxLines = 2, overflow = TextOverflow.Ellipsis
                )
                Spacer(Modifier.width(12.dp))
                val start = outline.chapters.getOrNull(entry.second)?.start?.toLong() ?: 0L
                Text(
                    percentText(((start + entry.third).toDouble() / outline.length.toLong().coerceAtLeast(1)).toFloat()),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

@Composable
private fun Appearance(settings: Settings) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 24.dp)
            .padding(bottom = 28.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp)
    ) {
        Text("Вид", style = MaterialTheme.typography.titleLarge)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Размер текста", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
            OutlinedButton(
                onClick = { settings.fontSize -= 1f },
                enabled = settings.fontSize > Settings.MIN_FONT
            ) { Text("А−") }
            Text(
                "${settings.fontSize.roundToInt()}",
                Modifier.width(48.dp),
                style = MaterialTheme.typography.titleMedium,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center
            )
            OutlinedButton(
                onClick = { settings.fontSize += 1f },
                enabled = settings.fontSize < Settings.MAX_FONT
            ) { Text("А+") }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Тема", style = MaterialTheme.typography.bodyLarge)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((mode, label) in listOf(
                    ThemeMode.System to "Как в системе",
                    ThemeMode.Light to "Светлая",
                    ThemeMode.Dark to "Тёмная",
                )) {
                    FilterChip(
                        selected = settings.theme == mode,
                        onClick = { settings.theme = mode },
                        label = { Text(label) }
                    )
                }
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Две страницы", style = MaterialTheme.typography.bodyLarge)
                Text(
                    "На планшете в горизонтальном положении",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            Switch(checked = settings.spread, onCheckedChange = { settings.spread = it })
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Ровный правый край", style = MaterialTheme.typography.bodyLarge)
                Text(
                    "Выравнивание по ширине с переносами слов",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
            Switch(checked = settings.justify, onCheckedChange = { settings.justify = it })
        }
    }
}
