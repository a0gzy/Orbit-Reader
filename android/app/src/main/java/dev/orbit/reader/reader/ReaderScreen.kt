package dev.orbit.reader.reader

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.changedToUp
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
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.TapAction
import dev.orbit.reader.data.TurnStyle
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
    // Words selected by a long press, and a picture asked for by one.
    var selection by remember { mutableStateOf<TextSelection?>(null) }
    var selecting by remember { mutableStateOf(false) }
    var pendingPicture by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(pendingPicture, controller.images) {
        val path = pendingPicture ?: return@LaunchedEffect
        val images = controller.images ?: return@LaunchedEffect
        pendingPicture = null
        val index = images.indexOfFirst { it.path == path }
        if (index >= 0) viewing = index
    }
    LaunchedEffect(controller.current) { if (!selecting) selection = null }
    // Automatic page turns: on or off, paused by a tap on the circle, and how far.
    var auto by remember { mutableStateOf(false) }
    var autoPaused by remember { mutableStateOf(false) }
    val autoProgress = remember { Animatable(0f) }
    var autoMillis by remember { mutableFloatStateOf(0f) }
    val covered = menu || appearance || panel != null || viewing != null
    val turns = remember { Channel<Turn>(Channel.UNLIMITED) }
    val scrollCommands = remember { Channel<Int>(Channel.UNLIMITED) }
    var scrollProgress by remember { mutableFloatStateOf(0f) }
    val slide = remember { Animatable(0f) }
    var busy by remember { mutableStateOf(false) }
    var screenWidth by remember { mutableFloatStateOf(1f) }
    // Height of the finger during a swipe: it tilts the page curl.
    var touchY by remember { mutableFloatStateOf(Float.NaN) }
    fun duration(base: Int): Int =
        if (settings.turnStyle == TurnStyle.None) 0
        else (base * (if (settings.turnStyle == TurnStyle.Curl) 1.7f else 1f) / settings.turnSpeed).toInt()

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
    // Only rounds after the book opened: an earlier one is handled below.
    val movesAtOpen = remember(bookId) { cloud.moved.first }
    LaunchedEffect(cloud.moved) {
        if (cloud.moved.first > movesAtOpen && bookId in cloud.moved.second) {
            // The place left is here on the screen; nothing to ask on the next opening.
            cloud.takeLeft(bookId)
            if (settings.askPosition) controller.offerSaved() else controller.followSaved()
        }
    }
    // Moved while the book was closed: asked once it is on the screen.
    val opened = controller.current != null
    LaunchedEffect(opened) {
        if (opened) cloud.takeLeft(bookId)?.let { controller.offerLeft(it, settings.askPosition) }
    }
    // As in Moon+: every page is saved on the device at once; Dropbox gets the
    // position when the app leaves the screen (home, screen off) and is asked
    // for news when it comes back.
    var resumes by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(controller) {
        controller.resume()
        if (resumes++ > 0) cloud.syncAuto(bookId)
        onPauseOrDispose {
            controller.pause()
            cloud.syncAuto(bookId)
        }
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
            if (settings.scrollMode) {
                scrollCommands.trySend(turn.direction)
                continue
            }
            busy = true
            val target = if (turn.direction > 0) controller.next else controller.previous
            if (target == null) {
                // The end of the book, or the next chapter is still being prepared.
                slide.animateTo(-turn.direction * screenWidth * 0.05f, tween(90))
                slide.animateTo(0f, tween(160))
            } else {
                touchY = Float.NaN
                slide.animateTo(
                    -turn.direction * screenWidth,
                    tween(duration(220), easing = FastOutSlowInEasing)
                )
                controller.turn(turn.direction)
                slide.snapTo(0f)
            }
            busy = false
        }
    }

    val theme = settings.readerTheme
    val paper = if (theme == ReaderTheme.App) MaterialTheme.colorScheme.background else Color(theme.paper)
    val ink = if (theme == ReaderTheme.App) MaterialTheme.colorScheme.onBackground else Color(theme.ink)
    val muted = if (theme == ReaderTheme.App) MaterialTheme.colorScheme.onSurfaceVariant else Color(theme.muted)
    val turner = remember(paper) { PageTurn(paper.toArgb()) }
    val accent = MaterialTheme.colorScheme.primary
    val highlight = remember(accent) {
        android.graphics.Paint().apply { color = accent.copy(alpha = 0.32f).toArgb() }
    }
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
        val columns = if (wide && settings.spread && !settings.scrollMode) 2 else 1
        val side = (if (maxWidth >= 600.dp) 44.dp else 22.dp) * settings.margins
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
                pageWidth, pageHeight, textSize, settings.lineSpacing, settings.justify, density.density,
                dev.orbit.reader.settings.parseReplacements(settings.replacements)
            )
            LaunchedEffect(style, columns) { controller.setViewport(style, columns) }
        }

        val current = controller.current
        val inkColor = ink.toArgb()
        // Reading by scrolling: taps do what they do on pages, a screen at a time.
        fun scrollTap(point: Offset, width: Float) {
            when {
                selection != null -> selection = null
                menu -> menu = false
                point.x > width - cornerPx && point.y < cornerPx -> controller.toggleBookmark()
                point.x < width * 0.3f -> when (settings.tapLeft) {
                    TapAction.Back -> scrollCommands.trySend(-1)
                    TapAction.Forward -> scrollCommands.trySend(+1)
                    TapAction.Menu -> menu = true
                    TapAction.Off -> {}
                }
                point.x > width * 0.7f -> when (settings.tapRight) {
                    TapAction.Back -> scrollCommands.trySend(-1)
                    TapAction.Forward -> scrollCommands.trySend(+1)
                    TapAction.Menu -> menu = true
                    TapAction.Off -> {}
                }
                else -> menu = true
            }
        }
        val scrollMillis = current?.let { screen ->
            val words = screen.chapter.words(screen.firstPage, screen.firstPage)
            val speed = (controller.pace?.wordsPerMinute ?: 220).coerceAtLeast(60)
            ((words * 60_000f / speed) * settings.autoTurn).coerceIn(4_000f, 900_000f)
        } ?: 0f
        if (settings.scrollMode) ScrollReader(
            controller, leftPx, topPx, pageHeight.toFloat(), inkColor, highlight, selection,
            scrollCommands,
            auto = auto,
            autoPaused = autoPaused || covered,
            autoMillisPerScreen = scrollMillis,
            onAutoProgress = { scrollProgress = it; autoMillis = scrollMillis },
            onAutoEnd = { auto = false },
            onTap = ::scrollTap,
            onPicture = { path -> controller.loadImages(); pendingPicture = path },
            onSelect = { selection = it },
        ) else
        Canvas(
            Modifier
                .fillMaxSize()
                .clipToBounds()
                .pointerInput(controller, columns, leftPx, topPx, gutterPx) {
                    // One handler for taps and long presses, so a long press never
                    // also counts as a tap; swipes are left to the handler below.
                    fun place(x: Float, y: Float): Triple<Screen, Int, Int>? {
                        val screen = controller.current ?: return null
                        val step = screen.chapter.style.pageWidth + gutterPx
                        val column = ((x - leftPx) / step).toInt().coerceIn(0, screen.columns - 1)
                        val page = screen.left + column
                        val at = screen.chapter.hit(page, x - leftPx - column * step, y - topPx) ?: return null
                        return Triple(screen, column, at)
                    }
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        // true: a tap; false: the finger moved (a swipe); null: a long press.
                        val outcome: Boolean? = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                            var result: Boolean? = null
                            while (result == null) {
                                val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
                                result = when {
                                    change == null -> false
                                    change.changedToUp() -> true
                                    (change.position - down.position).getDistance() > viewConfiguration.touchSlop -> false
                                    else -> null
                                }
                            }
                            result
                        }
                        val tap = down.position
                        when (outcome) {
                            true -> when {
                                selection != null -> selection = null
                                menu -> menu = false
                                // The top right corner sets or removes a bookmark, as in Moon+.
                                tap.x > size.width - cornerPx && tap.y < cornerPx ->
                                    controller.toggleBookmark()
                                tap.x < size.width * 0.3f -> when (settings.tapLeft) {
                                    TapAction.Back -> turns.trySend(Turn(-1))
                                    TapAction.Forward -> turns.trySend(Turn(+1))
                                    TapAction.Menu -> menu = true
                                    TapAction.Off -> {}
                                }
                                tap.x > size.width * 0.7f -> when (settings.tapRight) {
                                    TapAction.Back -> turns.trySend(Turn(-1))
                                    TapAction.Forward -> turns.trySend(Turn(+1))
                                    TapAction.Menu -> menu = true
                                    TapAction.Off -> {}
                                }
                                else -> menu = true
                            }
                            false -> {}
                            null -> {
                                // A long press: a picture opens on the whole screen,
                                // a word gets selected and the finger extends it.
                                val found = if (menu || busy) null else place(tap.x, tap.y)
                                if (found != null) {
                                    val (screen, column, at) = found
                                    val picture = screen.chapter.pictureAt(at)
                                    if (picture != null) {
                                        controller.loadImages()
                                        pendingPicture = picture.path
                                    } else {
                                        val (start, end) = screen.chapter.wordAt(at)
                                        selection = TextSelection(
                                            screen.chapter, screen.left + column, column, start, end, start, end
                                        )
                                        selecting = true
                                        while (true) {
                                            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                                            // Checked before consuming: a consumed change never reads as "up".
                                            val lifted = !change.pressed
                                            change.consume()
                                            if (lifted) break
                                            val there = place(change.position.x, change.position.y) ?: continue
                                            val now = selection ?: break
                                            if (there.first.chapter !== now.chapter || there.second != now.column) continue
                                            val (wordStart, wordEnd) = there.first.chapter.wordAt(there.third)
                                            selection = now.copy(
                                                start = minOf(now.anchorStart, wordStart),
                                                end = maxOf(now.anchorEnd, wordEnd),
                                            )
                                        }
                                        selecting = false
                                    }
                                }
                            }
                        }
                    }
                }
                .pointerInput(controller) {
                    var dragging = false
                    detectHorizontalDragGestures(
                        onDragStart = { dragging = !busy && !menu && !selecting && selection == null },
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
                                            tween(duration(180), easing = FastOutSlowInEasing)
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
                            touchY = change.position.y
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
                turner.draw(
                    native, settings.turnStyle, shift, size.width, size.height,
                    if (touchY.isNaN()) size.height * 0.8f else touchY,
                    current, controller.next, controller.previous,
                ) { target, screen ->
                    for (column in 0 until screen.columns) {
                        target.save()
                        target.translate(leftPx + column * (screen.chapter.style.pageWidth + gutterPx), topPx)
                        screen.chapter.draw(target, screen.left + column, inkColor)
                        target.restore()
                    }
                }
                val chosen = selection
                if (chosen != null && chosen.page >= 0 && shift == 0f) {
                    chosen.chapter.selectionPath(chosen.page, chosen.start, chosen.end)?.let { path ->
                        native.save()
                        native.translate(leftPx + chosen.column * (chosen.chapter.style.pageWidth + gutterPx), topPx)
                        native.drawPath(path, highlight)
                        native.restore()
                    }
                }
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
                // A phone in portrait: clock, pages with the time left in the chapter,
                // percent; the time left in the book would not fit.
                val tight = pageWidthDp < 440.dp
                FooterRow(footerStyle.offset(x = left).width(pageWidthDp)) {
                    ClockPart(battery, clock, muted)
                    Spacer(Modifier.weight(1f))
                    FooterText(
                        listOfNotNull(
                            chapterLeft?.let {
                                when {
                                    roomy -> "$it осталось в главе"
                                    tight -> "$it ·"
                                    else -> "глава $it"
                                }
                            },
                            pageOf(0)
                        ),
                        muted
                    )
                    Spacer(Modifier.weight(1f))
                    if (bookLeft != null && !tight) {
                        FooterText(listOf(if (roomy) "$bookLeft осталось в книге" else "книга $bookLeft"), muted)
                        Spacer(Modifier.weight(1f))
                    }
                    FooterText(listOf(percent), muted)
                }
            }
        }

        // Automatic turns: the time of a screen is its words at the reading speed.
        LaunchedEffect(current) { autoProgress.snapTo(0f) }
        LaunchedEffect(auto, autoPaused, covered, current, settings.autoTurn, controller.pace) {
            val screen = current
            if (!auto || autoPaused || covered || screen == null || settings.scrollMode) return@LaunchedEffect
            val words = screen.chapter.words(screen.firstPage, screen.lastPage)
            val speed = (controller.pace?.wordsPerMinute ?: 220).coerceAtLeast(60)
            // Pages of pictures get a few seconds of their own.
            val millis = ((words * 60_000f / speed) * settings.autoTurn).coerceIn(4_000f, 900_000f)
            autoMillis = millis
            val left = ((1f - autoProgress.value) * millis).toInt().coerceAtLeast(1)
            autoProgress.animateTo(1f, tween(left, easing = LinearEasing))
            if (controller.next == null) {
                auto = false
            } else {
                turns.trySend(Turn(+1))
            }
        }
        if (auto && current != null) {
            AutoCircle(
                progress = if (settings.scrollMode) scrollProgress else autoProgress.value,
                secondsLeft = ((1f - (if (settings.scrollMode) scrollProgress else autoProgress.value)) * autoMillis / 1000f).roundToInt(),
                secondsPerScreen = (autoMillis / 1000f).roundToInt(),
                paused = autoPaused,
                color = ink,
                modifier = Modifier
                    .align(Alignment.CenterEnd)
                    .padding(end = 4.dp),
                toggle = { autoPaused = !autoPaused },
                faster = { settings.autoTurn = settings.autoTurn / 1.15f },
                slower = { settings.autoTurn = settings.autoTurn * 1.15f },
                stop = { auto = false; autoPaused = false },
            )
        }

        // What can be done with selected words.
        val chosen = selection
        if (chosen != null && !selecting) {
            val context = androidx.compose.ui.platform.LocalContext.current
            val words = remember(chosen) { chosen.chapter.selectedText(chosen.start, chosen.end) }
            Surface(
                Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 10.dp, start = 16.dp, end = 16.dp),
                shape = androidx.compose.foundation.shape.RoundedCornerShape(14.dp),
                tonalElevation = 6.dp,
                shadowElevation = 8.dp
            ) {
                Row(Modifier.padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = {
                        controller.addBookmarkAt(chosen.chapter.index, chosen.chapter.charsAt(chosen.start))
                        selection = null
                    }) { Text("В закладки") }
                    TextButton(onClick = {
                        val clip = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE)
                            as android.content.ClipboardManager
                        clip.setPrimaryClip(android.content.ClipData.newPlainText("Orbit", words))
                        selection = null
                    }) { Text("Копировать") }
                    TextButton(onClick = {
                        controller.search(words)
                        selection = null
                        panel = PanelTab.Search
                    }) { Text("Найти") }
                    TextButton(onClick = {
                        val send = android.content.Intent(android.content.Intent.ACTION_SEND)
                            .setType("text/plain")
                            .putExtra(android.content.Intent.EXTRA_TEXT, words)
                        context.startActivity(android.content.Intent.createChooser(send, null))
                        selection = null
                    }) { Text("Поделиться") }
                    TextButton(onClick = { selection = null }) { Text("✕") }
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
                        "Позиция с другого устройства",
                        Modifier.weight(1f, fill = false),
                        color = MaterialTheme.colorScheme.inverseOnSurface,
                        style = MaterialTheme.typography.bodyMedium,
                        maxLines = 2
                    )
                    TextButton(onClick = { controller.goBack() }) {
                        Text("Вернуться", color = MaterialTheme.colorScheme.inversePrimary, maxLines = 1, softWrap = false)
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
            // Menus keep the colours of the app, whatever the page looks like.
            TopMenu(controller, MaterialTheme.colorScheme.onSurface, MaterialTheme.colorScheme.onSurfaceVariant, onClose)
        }
        AnimatedVisibility(
            menu && current != null,
            Modifier.align(Alignment.BottomCenter),
            enter = slideInVertically { it } + fadeIn(),
            exit = slideOutVertically { it } + fadeOut()
        ) {
            val dark = paper.luminance() < 0.5f
            BottomMenu(
                controller, MaterialTheme.colorScheme.onSurface, MaterialTheme.colorScheme.onSurfaceVariant,
                toggleNight = {
                    if (settings.readerTheme == ReaderTheme.App) {
                        settings.theme = if (dark) ThemeMode.Light else ThemeMode.Dark
                    } else {
                        settings.readerTheme = if (settings.readerTheme.dark) ReaderTheme.Paper else ReaderTheme.Night
                    }
                },
                openPanel = { tab -> panel = tab; menu = false },
                openAppearance = { appearance = true },
                auto = auto,
                toggleAuto = { auto = !auto; autoPaused = false; menu = false },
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

    // A newer position from another device: go there or stay, as in Moon+.
    controller.offered?.let { saved ->
        val place = controller.sectionAt(saved.chapter.toInt(), saved.offset.toInt())
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { controller.declineOffered() },
            title = { Text("Новая позиция") },
            text = {
                Text(
                    // A position taken from Moon+ is recorded as this device's own.
                    "${if (saved.own) "В Moon+ Reader" else deviceName(saved.device)}: ${percentText(saved.percent)}" +
                        (if (place.isNotBlank()) ", «$place»" else "") +
                        ".\nНа этом устройстве: ${percentText(controller.offeredFrom ?: controller.fraction())}. Перейти на новую?"
                )
            },
            confirmButton = { TextButton(onClick = { controller.acceptOffered() }) { Text("Да") } },
            dismissButton = { TextButton(onClick = { controller.declineOffered() }) { Text("Нет") } }
        )
    }
}

/** Who read to a position, in words. */
private fun deviceName(device: String): String = when {
    device.startsWith("desktop") -> "На компьютере"
    device.startsWith("android") -> "На другом Android-устройстве"
    device.all { it.isDigit() } || device.isBlank() -> "В Moon+ Reader"
    else -> "На устройстве $device"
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
    auto: Boolean,
    toggleAuto: () -> Unit,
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
                MenuButton("Ночь", toggleNight) { DayNightGlyph(ink) }
                MenuButton("Главы", { openPanel(PanelTab.Chapters) }) { ListGlyph(ink) }
                MenuButton("Поиск", { openPanel(PanelTab.Search) }) { SearchGlyph(ink) }
                MenuButton(if (auto) "Стоп" else "Авто", toggleAuto) {
                    Text(if (auto) "■" else "▶", color = ink, fontSize = 18.sp, lineHeight = 18.sp)
                }
                MenuButton("Вид", openAppearance) {
                    Text("Aa", color = ink, fontSize = 18.sp, lineHeight = 18.sp)
                }
            }
        }
    }
}

@Composable
private fun RowScope.MenuButton(label: String, onClick: () -> Unit, icon: @Composable () -> Unit) {
    // Equal shares of the width: seven buttons fit a phone in portrait.
    Column(
        Modifier
            .weight(1f)
            .clickable(onClick = onClick)
            .padding(horizontal = 2.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(Modifier.height(26.dp), contentAlignment = Alignment.Center) { icon() }
        Text(
            label, style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp, letterSpacing = 0.sp),
            color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1,
            overflow = TextOverflow.Ellipsis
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
            .verticalScroll(androidx.compose.foundation.rememberScrollState())
            .padding(horizontal = 24.dp)
            .padding(bottom = 28.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Text("Вид", style = MaterialTheme.typography.titleLarge)
        dev.orbit.reader.settings.ReaderOptions(settings)
    }
}
