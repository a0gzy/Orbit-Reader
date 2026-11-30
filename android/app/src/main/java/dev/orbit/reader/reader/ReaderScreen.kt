package dev.orbit.reader.reader

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.TextButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.orbit.reader.MainActivity
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.ui.BackArrow
import dev.orbit.reader.ui.BookmarkGlyph
import dev.orbit.reader.ui.ChevronGlyph
import dev.orbit.reader.ui.DayNightGlyph
import dev.orbit.reader.ui.ListGlyph
import dev.orbit.reader.ui.PictureGlyph
import dev.orbit.reader.ui.SearchGlyph
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

private const val LINE_SPACING = 1.45f

/** A page turn asked for by a tap, a key or the end of a swipe. */
private class Turn(val direction: Int)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReaderScreen(
    library: OrbitLibrary,
    settings: Settings,
    cloud: Cloud,
    bookId: String,
    onClose: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val controller = remember(bookId) { ReaderController(library, bookId, scope) }
    var menu by remember { mutableStateOf(false) }
    var appearance by remember { mutableStateOf(false) }
    // The side panel with chapters, bookmarks and pictures; null when closed.
    var panel by remember { mutableStateOf<PanelTab?>(null) }
    // A picture shown on the whole screen, by its index in the book.
    var viewing by remember { mutableStateOf<Int?>(null) }
    val covered = menu || appearance || panel != null || viewing != null
    val turns = remember { Channel<Turn>(Channel.UNLIMITED) }
    val slide = remember { Animatable(0f) }
    var busy by remember { mutableStateOf(false) }
    var screenWidth by remember { mutableFloatStateOf(1f) }

    val view = LocalView.current
    val activity = view.context as? Activity
    // Full screen while reading; the system bars come back with the menu.
    DisposableEffect(menu, panel, activity) {
        val window = activity?.window
        if (window != null) {
            val bars = WindowCompat.getInsetsController(window, view)
            bars.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            if (menu || panel != null) bars.show(WindowInsetsCompat.Type.systemBars())
            else bars.hide(WindowInsetsCompat.Type.systemBars())
        }
        onDispose {}
    }
    DisposableEffect(activity, covered) {
        view.keepScreenOn = true
        val main = activity as? MainActivity
        // Volume keys turn pages while nothing covers the text.
        main?.volumeKeys = { direction ->
            if (covered) {
                false
            } else {
                turns.trySend(Turn(direction))
                true
            }
        }
        onDispose {
            main?.volumeKeys = null
        }
    }
    DisposableEffect(activity) {
        onDispose {
            view.keepScreenOn = false
            activity?.window?.let {
                WindowCompat.getInsetsController(it, view).show(WindowInsetsCompat.Type.systemBars())
            }
        }
    }
    // Reading time counts only while the book is on the screen.
    // The position read elsewhere comes when the book opens; a newer one
    // found later moves the reader there, with the way back offered.
    LaunchedEffect(bookId) { cloud.syncAuto(bookId) }
    LaunchedEffect(cloud.moved) {
        if (bookId in cloud.moved.second) controller.followSaved()
    }
    LifecycleResumeEffect(controller) {
        controller.resume()
        onPauseOrDispose { controller.pause() }
    }

    BackHandler {
        when {
            appearance -> appearance = false
            panel != null -> panel = null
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
                cloud.syncSoon(bookId)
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
    val clock = rememberClock()
    val battery = rememberBattery()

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
        val cornerPx = with(density) { 72.dp.toPx() }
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
                            // The top right corner sets or removes a bookmark, as in Moon+.
                            tap.x > size.width - cornerPx && tap.y < cornerPx ->
                                controller.toggleBookmark()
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
                                        cloud.syncSoon(bookId)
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
            // Header: the section being read; on the first page of a chapter,
            // whose heading is on the page anyway, the title of the book.
            val header = if (current.firstPage == 0 && current.left <= 0) {
                controller.outline?.title.orEmpty()
            } else {
                controller.sectionTitle()
            }
            val marked = controller.marksOn(current).isNotEmpty()
            Text(
                header,
                Modifier
                    .align(Alignment.TopStart)
                    .padding(start = left, end = right + if (marked) 28.dp else 0.dp, top = top - 30.dp),
                color = muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis
            )
            if (marked) {
                BookmarkGlyph(
                    MaterialTheme.colorScheme.primary, filled = true,
                    Modifier
                        .align(Alignment.TopEnd)
                        .padding(end = 12.dp)
                        .offset(y = (-2).dp),
                    size = 30.dp
                )
            }

            // Footer as in Moon+: battery and clock, time left in the chapter
            // with the page in it, time left in the book, percent of the book.
            val left2 = remember(current, controller.pace) { controller.minutesLeft(current) }
            val chapterLeft = left2?.let { minutesText(it.first) }
            val bookLeft = left2?.let { minutesText(it.second) }
            val pageCount = current.chapter.pageCount
            fun pageOf(column: Int): String? {
                val page = current.left + column
                return if (page in 0 until pageCount) "(${page + 1}/$pageCount)" else null
            }
            val percent = percentText(controller.fraction())
            val pageWidthDp = with(density) { pageWidth.toDp() }
            val footerStyle = Modifier
                .align(Alignment.BottomStart)
                .padding(bottom = bottom - 30.dp)
            if (columns == 2) {
                FooterRow(footerStyle.offset(x = left).width(pageWidthDp)) {
                    ClockPart(battery, clock, muted)
                    Spacer(Modifier.weight(1f))
                    FooterText(listOfNotNull(chapterLeft?.let { "$it осталось в главе" }, pageOf(0)), muted)
                    Spacer(Modifier.weight(1.4f))
                }
                FooterRow(footerStyle.offset(x = left + pageWidthDp + gutter).width(pageWidthDp)) {
                    Spacer(Modifier.weight(1.4f))
                    FooterText(listOfNotNull(bookLeft?.let { "$it осталось в книге" }, pageOf(1)), muted)
                    Spacer(Modifier.weight(1f))
                    FooterText(listOf(percent), muted)
                }
            } else {
                val roomy = pageWidthDp >= 560.dp
                FooterRow(footerStyle.offset(x = left).width(pageWidthDp)) {
                    ClockPart(battery, clock, muted)
                    Spacer(Modifier.weight(1f))
                    FooterText(
                        listOfNotNull(
                            chapterLeft?.let { if (roomy) "$it осталось в главе" else "глава $it" },
                            pageOf(0)
                        ),
                        muted
                    )
                    Spacer(Modifier.weight(1f))
                    if (bookLeft != null) {
                        FooterText(listOf(if (roomy) "$bookLeft осталось в книге" else "книга $bookLeft"), muted)
                        Spacer(Modifier.weight(1f))
                    }
                    FooterText(listOf(percent), muted)
                }
            }
        }

        // A position from another device or Moon+ was opened: the way back.
        val back = controller.before
        if (back != null) {
            LaunchedEffect(back) {
                kotlinx.coroutines.delay(60_000)
                controller.forgetBack()
            }
            Surface(
                Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = bottom + 8.dp, start = 16.dp, end = 16.dp),
                shape = androidx.compose.foundation.shape.RoundedCornerShape(12.dp),
                color = MaterialTheme.colorScheme.inverseSurface,
                shadowElevation = 6.dp
            ) {
                Row(
                    Modifier.padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        "Открыта позиция с другого устройства",
                        color = MaterialTheme.colorScheme.inverseOnSurface,
                        style = MaterialTheme.typography.bodyMedium
                    )
                    TextButton(onClick = { controller.goBack() }) {
                        Text("Вернуться", color = MaterialTheme.colorScheme.inversePrimary)
                    }
                    TextButton(onClick = { controller.forgetBack() }) {
                        Text("✕", color = MaterialTheme.colorScheme.inverseOnSurface)
                    }
                }
            }
        }

        // The menu: shown by a tap in the middle of the page.
        AnimatedVisibility(
            menu,
            Modifier.align(Alignment.TopCenter),
            enter = slideInVertically { -it } + fadeIn(),
            exit = slideOutVertically { -it } + fadeOut()
        ) {
            TopMenu(controller, ink, muted, onClose)
        }
        AnimatedVisibility(
            menu && current != null,
            Modifier.align(Alignment.BottomCenter),
            enter = slideInVertically { it } + fadeIn(),
            exit = slideOutVertically { it } + fadeOut()
        ) {
            val dark = paper.luminance() < 0.5f
            BottomMenu(
                controller, ink, muted,
                toggleNight = { settings.theme = if (dark) ThemeMode.Light else ThemeMode.Dark },
                openPanel = { tab -> panel = tab; menu = false },
                openAppearance = { appearance = true },
            )
        }

        // Side panel: chapters, bookmarks, pictures.
        AnimatedVisibility(
            panel != null,
            enter = fadeIn(),
            exit = fadeOut()
        ) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.45f))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null
                    ) { panel = null }
            )
        }
        val panelWidth: Dp = if (maxWidth < 600.dp) maxWidth else (maxWidth * 0.85f).coerceAtMost(980.dp)
        AnimatedVisibility(
            panel != null,
            Modifier.align(Alignment.CenterStart),
            enter = slideInHorizontally { -it },
            exit = slideOutHorizontally { -it }
        ) {
            var shown by remember { mutableStateOf(PanelTab.Chapters) }
            panel?.let { shown = it }
            Surface(
                Modifier
                    .width(panelWidth)
                    .fillMaxHeight()
                    // Taps inside the panel must not reach the scrim.
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null
                    ) {},
                shadowElevation = 12.dp
            ) {
                Box(Modifier.systemBarsPadding().windowInsetsPadding(WindowInsets.displayCutout)) {
                    BookPanel(
                        controller, shown,
                        close = { panel = null },
                        open = { chapter, offset ->
                            controller.goTo(chapter, offset)
                            panel = null
                        },
                        view = { picture -> viewing = picture }
                    )
                }
            }
        }

        val pictures = controller.images
        val picture = viewing
        if (picture != null && !pictures.isNullOrEmpty()) {
            PictureViewer(
                pictures, picture,
                close = { viewing = null },
                goTo = { image ->
                    controller.goTo(image.chapter.toInt(), image.offset.toInt())
                    viewing = null
                    panel = null
                }
            )
        }
    }

    if (appearance) {
        ModalBottomSheet(onDismissRequest = { appearance = false }) {
            Appearance(settings)
        }
    }
}

@Composable
private fun FooterRow(modifier: Modifier, content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically, content = content)
}

@Composable
private fun ClockPart(battery: Int?, clock: String, color: Color) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (battery != null) {
            BatteryBadge(battery, color)
            Spacer(Modifier.width(5.dp))
        }
        Text(clock, color = color, fontSize = 12.sp, maxLines = 1)
    }
}

@Composable
private fun FooterText(parts: List<String>, color: Color) {
    if (parts.isEmpty()) return
    Text(
        parts.joinToString(" "), color = color, fontSize = 12.sp, maxLines = 1,
        overflow = TextOverflow.Ellipsis
    )
}

@Composable
private fun TopMenu(controller: ReaderController, ink: Color, muted: Color, onClose: () -> Unit) {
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
                val outline = controller.outline
                Text(
                    listOfNotNull(
                        outline?.title,
                        outline?.author?.takeIf { it.isNotBlank() }
                    ).joinToString(" - "),
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1, overflow = TextOverflow.Ellipsis
                )
                Text(
                    controller.sectionTitle(),
                    style = MaterialTheme.typography.bodySmall, color = muted,
                    maxLines = 1, overflow = TextOverflow.Ellipsis
                )
            }
            val marked = controller.current?.let { controller.marksOn(it).isNotEmpty() } == true
            Box(
                Modifier
                    .clickable { controller.toggleBookmark() }
                    .padding(14.dp)
            ) {
                BookmarkGlyph(if (marked) MaterialTheme.colorScheme.primary else ink, filled = marked)
            }
        }
    }
}

@Composable
private fun BottomMenu(
    controller: ReaderController,
    ink: Color,
    muted: Color,
    toggleNight: () -> Unit,
    openPanel: (PanelTab) -> Unit,
    openAppearance: () -> Unit,
) {
    Surface(tonalElevation = 3.dp, shadowElevation = 6.dp) {
        var dragged by remember { mutableStateOf<Float?>(null) }
        Column(
            Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .windowInsetsPadding(WindowInsets.displayCutout)
        ) {
            Row(
                Modifier.padding(horizontal = 4.dp, vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    Modifier
                        .clickable { controller.chapterStep(-1) }
                        .padding(12.dp)
                ) { ChevronGlyph(muted, -1) }
                Slider(
                    value = dragged ?: controller.fraction(),
                    onValueChange = { dragged = it },
                    onValueChangeFinished = {
                        dragged?.let { controller.goToFraction(it) }
                        dragged = null
                    },
                    modifier = Modifier.weight(1f)
                )
                Text(
                    percentText(dragged ?: controller.fraction()),
                    Modifier
                        .padding(start = 12.dp)
                        .width(58.dp),
                    style = MaterialTheme.typography.bodyMedium, color = ink,
                    textAlign = TextAlign.End, maxLines = 1
                )
                Box(
                    Modifier
                        .clickable { controller.chapterStep(+1) }
                        .padding(12.dp)
                ) { ChevronGlyph(muted, +1) }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceEvenly
            ) {
                MenuButton("День/Ночь", toggleNight) { DayNightGlyph(ink) }
                MenuButton("Главы", { openPanel(PanelTab.Chapters) }) { ListGlyph(ink) }
                MenuButton("Закладки", { openPanel(PanelTab.Bookmarks) }) {
                    BookmarkGlyph(ink, filled = false)
                }
                MenuButton("Картинки", { openPanel(PanelTab.Pictures) }) { PictureGlyph(ink) }
                MenuButton("Поиск", { openPanel(PanelTab.Search) }) { SearchGlyph(ink) }
                MenuButton("Вид", openAppearance) {
                    Text("Aa", color = ink, fontSize = 18.sp, lineHeight = 18.sp)
                }
            }
        }
    }
}

@Composable
private fun MenuButton(label: String, onClick: () -> Unit, icon: @Composable () -> Unit) {
    Column(
        Modifier
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(Modifier.height(26.dp), contentAlignment = Alignment.Center) { icon() }
        Text(
            label, style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1
        )
    }
}

/** One decimal, as the Windows app and the sync file show progress. */
private fun percentText(fraction: Float): String =
    String.format(Locale.forLanguageTag("ru"), "%.1f %%", fraction.coerceIn(0f, 1f) * 100f)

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
                textAlign = TextAlign.Center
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
