package dev.orbit.reader.reader

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalContext
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.currentCompositionLocalContext
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.orbit.reader.MainActivity
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.PlaceLeft
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.TapAction
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.data.named
import dev.orbit.reader.look.Above
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.settings.NamesDialog
import dev.orbit.reader.settings.OptionsTab
import dev.orbit.reader.settings.ReaderOptionsTabs
import dev.orbit.reader.settings.ToolbarEditor
import dev.orbit.reader.settings.parseReplacements
import dev.orbit.reader.stats.BookStatsScreen
import dev.orbit.reader.stats.Span
import dev.orbit.reader.stats.loadReport
import dev.orbit.reader.data.localHour
import dev.orbit.reader.stats.bookName
import dev.orbit.reader.ui.screenLockText
import dev.orbit.reader.ui.toggleScreenLock
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * A page turn asked for by a tap or a key, or by automatic reading. The latter
 * is about the screen it was reading, `from`: when another turn was quicker,
 * the page now on the screen has not been read yet.
 */
private class Turn(val direction: Int, val from: Screen? = null)

/** The sign of a note that was pressed, where it is seen, and what was on the screen then: one page or two, or a scrolled chapter. */
private class Pressing(val sign: Pressed, val place: Rect, val on: Any?)

/** A menu beside a button that was pressed. */
private class Asked(val at: Rect, val lines: List<Line>)

@Composable
fun ReaderScreen(
    library: OrbitLibrary,
    settings: Settings,
    cloud: Cloud,
    bookId: String,
    /** The place to open instead of the saved one: a chapter chosen on the map of the book, a place on its orbit; characters of the book before it. */
    chosen: Long? = null,
    onClose: () -> Unit,
) {
    val page = pageLook(settings)
    // What belongs to the whole program, its settings and the statistics, keeps its light whatever colours the page has.
    val program = currentCompositionLocalContext
    InLightOfPage(page, own = settings.readerTheme != ReaderTheme.App && !settings.eink, black = settings.blackGround, eink = settings.eink) {
        OpenBook(library, settings, cloud, bookId, page, program, chosen, onClose)
    }
}

/** The open book with everything that comes over its page, in the light of that page. */
@Composable
private fun OpenBook(
    library: OrbitLibrary, settings: Settings, cloud: Cloud, bookId: String, look: PageLook, program: CompositionLocalContext, chosen: Long?, onClose: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val controller = remember(bookId) { ReaderController(library, bookId, scope, chosen) }
    DisposableEffect(controller) { onDispose { Pictures.releasePdf() } }
    var menu by remember { mutableStateOf(false) }
    val strip = rememberStripState(bookId)
    val still = LocalLook.current.still
    SideEffect { strip.still = still }
    // A menu beside one of its buttons; null when closed.
    var asked by remember { mutableStateOf<Asked?>(null) }
    // Counts the jumps: with each one the way back is offered for a whole minute again.
    var leaps by remember { mutableIntStateOf(0) }
    // The drawer with the settings, open at one of its tabs; null when closed.
    var sheet by remember { mutableStateOf<OptionsTab?>(null) }
    var editingButtons by remember { mutableStateOf(false) }
    var editingNames by remember { mutableStateOf(false) }
    // The drawer with chapters, bookmarks, pictures and the search; null when closed.
    var panel by remember { mutableStateOf<PanelTab?>(null) }
    // The statistics of this book over the text.
    var counting by remember { mutableStateOf(false) }
    // A picture shown on the whole screen, by its index in the book.
    var viewing by remember { mutableStateOf<Int?>(null) }
    // The words of a footnote beside its sign, and signs that were pressed.
    var noted by remember { mutableStateOf<Noted?>(null) }
    val pressed = remember { Channel<Pressing>(Channel.CONFLATED) }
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
    // A new page takes the selection away. Scrolling keeps it: it moves with the text.
    LaunchedEffect(if (settings.scrollMode) controller.current?.chapter else controller.current) {
        if (!selecting) selection = null
        noted = null
    }
    // Automatic page turns: on or off, paused by a tap on the circle, and how far.
    var auto by remember { mutableStateOf(false) }
    var autoPaused by remember { mutableStateOf(false) }
    val autoState = remember { AutoState() }
    // Questions, too, about a newer place or a newer version: the volume keys would turn the page behind them.
    val layers = LocalLayers.current
    val covered = menu || sheet != null || editingButtons || editingNames || panel != null || viewing != null || counting || layers.open
    val turns = remember { Channel<Turn>(Channel.UNLIMITED) }
    val scrollCommands = remember { Channel<Int>(Channel.UNLIMITED) }
    val slide = remember { Animatable(0f) }
    var busy by remember { mutableStateOf(false) }
    // A finger moves the page now: automatic turns wait for it.
    var dragging by remember { mutableStateOf(false) }
    var screenWidth by remember { mutableFloatStateOf(1f) }
    // Height of the finger during a swipe: it tilts the page curl.
    var touchY by remember { mutableFloatStateOf(Float.NaN) }
    fun duration(base: Int): Int =
        if (settings.effectiveTurn == TurnStyle.None) 0
        else (base * (if (settings.effectiveTurn == TurnStyle.Curl) 1.7f else 1f) / settings.turnSpeed).toInt()

    // Page turns run one at a time and to their end, whoever asked for them: a
    // turn cut short would leave the reader deaf to swipes.
    val moving = remember { Mutex() }
    suspend fun move(direction: Int, millis: Int, width: Float, from: Screen? = null) = moving.withLock {
        if (from != null && controller.current !== from) return@withLock
        busy = true
        try {
            untilTaken { slide.animateTo(-direction * width, tween(duration(millis), easing = FastOutSlowInEasing)) }
            controller.turn(direction)
            untilTaken { slide.snapTo(0f) }
        } finally {
            busy = false
        }
    }
    // The last page counts too: its time is written before the book closes.
    val leave = {
        controller.pause()
        onClose()
    }

    val view = LocalView.current
    val activity = view.context as? Activity
    // Full screen while reading; the system bars come back with the menu.
    DisposableEffect(menu, panel, counting, activity) {
        val window = activity?.window
        if (window != null) {
            val bars = WindowCompat.getInsetsController(window, view)
            bars.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            if (menu || panel != null || counting) bars.show(WindowInsetsCompat.Type.systemBars())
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
    val heed = { left: PlaceLeft? -> if (settings.askPosition) controller.offerSaved(left) else controller.followSaved(left) }
    // A page turned here may find the newer place before the round that brought it is over.
    SideEffect { controller.news = { heed(null) } }
    // The page of this device before that. While a question is open it is kept beside it, and goes with the answer.
    fun left(): PlaceLeft? = if (controller.offered == null) cloud.takeLeft(bookId) else null
    LaunchedEffect(cloud.moved) {
        // A book that is not read from the disk yet is told below, when it is on the screen.
        if (cloud.moved.first > movesAtOpen && bookId in cloud.moved.second && controller.position != null) heed(left())
    }
    // Bookmarks set or taken away on the other devices, without a move of the place.
    LaunchedEffect(cloud.shelfVersion) { if (controller.current != null) controller.refreshBookmarks() }
    // Moved while the book was closed: asked once it is on the screen.
    val opened = controller.current != null
    LaunchedEffect(opened) {
        if (opened) left()?.let { controller.offerLeft(it, settings.askPosition) }
    }
    // While the question is open only this screen knows the page here. Should Android close the app now, it is asked again at the next opening.
    LaunchedEffect(controller) {
        var open = false
        snapshotFlow { controller.offered != null }.collect { now ->
            if (now) cloud.leave(controller.offeredPage) else if (open) cloud.answered(bookId)
            open = now
        }
    }
    // As in Moon+: every page is saved on the device at once; the clouds get the
    // position when the app leaves the screen (home, screen off) and is asked
    // for news when it comes back.
    var resumes by remember { mutableIntStateOf(0) }
    // Automatic turns wait while the app is away, or a page would turn at the return.
    var away by remember { mutableStateOf(false) }
    // The book opens, or the reader is back in the app: another device may have read on
    // meanwhile. Until that is known the text does not move by itself, and pages turned
    // by hand give way to what was read elsewhere.
    var asking by remember { mutableStateOf(false) }
    // Every question has its own number: a wait that ends while the app is away would
    // otherwise leave the next one without anybody to end it.
    var questions by remember { mutableIntStateOf(0) }
    val ask = {
        asking = true
        controller.asks(true)
    }
    LaunchedEffect(questions) {
        if (questions == 0) return@LaunchedEffect
        ask()
        val over = kotlinx.coroutines.withTimeoutOrNull(10_000) {
            kotlinx.coroutines.withTimeoutOrNull(1_500) { snapshotFlow { cloud.syncing }.first { it } }
            snapshotFlow { cloud.syncing }.first { !it }
        } != null
        asking = false
        controller.asks(false, here = !away && !counting, answered = over && cloud.heard)
    }
    // Time under the menu, a drawer, a picture or the statistics is no reading: the clock stands until the page is free again. The words of the
    // page are not lost, the time before counts for them.
    val hidden by rememberUpdatedState(covered)
    LaunchedEffect(controller, covered) { if (covered) controller.pause() else if (!away) controller.resume() }
    LifecycleResumeEffect(controller) {
        if (!hidden) controller.resume()
        away = false
        if (cloud.signedIn && cloud.autoSync) {
            questions++
            ask()
        }
        if (resumes++ > 0) cloud.syncAuto(bookId)
        onPauseOrDispose {
            away = true
            controller.pause()
            cloud.syncAuto(bookId, leaving = true)
        }
    }

    // Drawers, questions and menus lie above the page and hear the way back before it.
    BackHandler {
        when {
            sheet != null -> sheet = null
            panel != null -> panel = null
            menu -> menu = false
            selection != null -> selection = null
            noted != null -> noted = null
            else -> leave()
        }
    }

    // Turns run one after another, so quick taps never overlap.
    LaunchedEffect(controller) {
        for (turn in turns) {
            if (settings.scrollMode) {
                scrollCommands.trySend(turn.direction)
                continue
            }
            val target = if (turn.direction > 0) controller.next else controller.previous
            if (target == null) {
                // The end of the book, or the next chapter is still being prepared.
                untilTaken {
                    slide.animateTo(-turn.direction * screenWidth * 0.05f, tween(90))
                    slide.animateTo(0f, tween(160))
                }
            } else {
                touchY = Float.NaN
                move(turn.direction, 220, screenWidth, turn.from)
            }
        }
    }

    val paper = look.paper
    val ink = look.ink
    val muted = look.muted
    // The page colour with its surface (cloth, paper), shared by the turn and the background.
    val fill = remember(look.texture, paper) { Textures.paint(look.texture, paper.toArgb()) }
    val turner = remember(fill) { PageTurn(fill) }
    val light = LocalLook.current.goal
    val ground = remember(fill, light) { groundOf(fill, settings.readerTheme != ReaderTheme.App, light) }
    val accent = light.lamp
    // Signs of footnotes have the colour of the lamp: they can be pressed. Ink on paper has only one.
    val signColor = (if (light.eink) ink else accent).toArgb()
    val highlight = remember(accent) {
        android.graphics.Paint().apply { color = accent.copy(alpha = 0.32f).toArgb() }
    }
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val cutout = WindowInsets.displayCutout.asPaddingValues()
    val clock = rememberClock()
    val battery = if (settings.pageBattery) rememberBattery() else null
    val hour = localHour()
    val minute = remember(clock) { java.util.Calendar.getInstance().get(java.util.Calendar.MINUTE) }
    var readingDay by remember(bookId, hour / 100u) { mutableStateOf(ReadingDay()) }
    // The menu pauses the page above. The report waits for its last counters to reach storage.
    LaunchedEffect(menu, hour, cloud.syncing, controller) {
        if (menu) {
            val date = (hour / 100u).toInt()
            val report = loadReport(library, Span.Day, date, date)
            readingDay = ReadingDay(report.wordsPerMinute, report.bars.map { it.seconds > 0 })
        }
    }
    WindowBrightness(activity, settings.brightnessOwn, settings.brightness)
    // Shown while the brightness changes, and a little after.
    var adjusting by remember { mutableStateOf(false) }
    var adjusted by remember { mutableIntStateOf(0) }
    LaunchedEffect(adjusted) {
        if (adjusted > 0) {
            kotlinx.coroutines.delay(900)
            adjusting = false
        }
    }

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .drawBehind { drawIntoCanvas { it.nativeCanvas.drawRect(0f, 0f, size.width, size.height, fill) } }
            .brightnessEdge(
                enabled = { !menu && panel == null && viewing == null && !counting && selection == null && !selecting },
                current = { if (settings.brightnessOwn) settings.brightness else systemBrightness(activity) },
                change = {
                    settings.brightnessOwn = true
                    settings.brightness = it
                    adjusting = true
                },
                finished = { adjusted++ },
            )
    ) {
        val wide = maxWidth >= 840.dp && maxWidth > maxHeight
        val fixed = controller.outline?.fixedPages == true
        val columns = if (wide && settings.spread && !settings.scrollMode && !fixed) 2 else 1
        val side = (if (maxWidth >= 600.dp) 44.dp else 22.dp) * settings.margins
        val gutter = 56.dp * settings.gutter
        val left = side + cutout.calculateStartPadding(direction)
        val right = side + cutout.calculateEndPadding(direction)
        val top = 46.dp * settings.topBottom + cutout.calculateTopPadding()
        val bottom = 42.dp * settings.topBottom + cutout.calculateBottomPadding()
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
                parseReplacements(settings.replacements),
                settings.font, settings.paragraphSpacing, settings.indent,
            )
            LaunchedEffect(style, columns) { controller.setViewport(style, columns) }
        }

        val current = controller.current
        val inkColor = ink.toArgb()
        // Reading by scrolling: taps do what they do on pages, a screen at a time.
        fun scrollTap(point: Offset, width: Float, sign: Pressed?) {
            when {
                selection != null -> selection = null
                noted != null -> noted = null
                menu -> menu = false
                point.x > width - cornerPx && point.y < cornerPx -> controller.toggleBookmark()
                sign != null -> pressed.trySend(Pressing(sign, seenAt(sign, 0, 0f, leftPx, topPx), controller.current?.chapter))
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
        LaunchedEffect(controller.pace) { controller.pace?.let { settings.adoptOldAutoTurn(it.wordsPerMinute) } }
        val scrolledBy = remember { mutableFloatStateOf(0f) }
        val autoSpeed = settings.autoSpeed(controller.pace?.wordsPerMinute ?: 220)
        if (settings.scrollMode) ScrollReader(
            controller, leftPx, topPx, pageHeight.toFloat(), inkColor, signColor, highlight, selection,
            scrollCommands,
            auto = auto,
            // Selected words stand still while something is done with them, and so does the sign of a note that is read.
            autoPaused = autoPaused || covered || away || asking || controller.offered != null || selection != null || noted != null,
            autoSpeed = autoSpeed,
            autoEndSeconds = if (settings.autoEndByPace) null else settings.autoEndSeconds,
            autoState = autoState,
            onAutoEnd = { auto = false },
            onTap = ::scrollTap,
            onPicture = { path -> controller.loadImages(); pendingPicture = path },
            onSelect = {
                noted = null
                selection = it
            },
            height = scrolledBy,
            lamp = Color(signColor).takeIf { auto && settings.autoLamp && !settings.eink },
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
                    fun signAt(x: Float, y: Float): Pressing? {
                        val screen = controller.current ?: return null
                        val step = screen.chapter.style.pageWidth + gutterPx
                        val column = ((x - leftPx) / step).toInt().coerceIn(0, screen.columns - 1)
                        val sign = screen.chapter.signAt(screen.left + column, x - leftPx - column * step, y - topPx) ?: return null
                        return Pressing(sign, seenAt(sign, column, step, leftPx, topPx), screen)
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
                                noted != null -> noted = null
                                menu -> menu = false
                                // The top right corner sets or removes a bookmark, as in Moon+.
                                tap.x > size.width - cornerPx && tap.y < cornerPx ->
                                    controller.toggleBookmark()
                                !busy && signAt(tap.x, tap.y)?.let(pressed::trySend) != null -> {}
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
                                noted = null
                                if (found != null) {
                                    val (screen, column, at) = found
                                    val picture = screen.chapter.pictureAt(at)
                                    if (picture != null) {
                                        controller.loadImages()
                                        pendingPicture = picture.path
                                    } else if (screen.chapter.hasWord(at)) {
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
                    // Swipes turn pages only when they go sideways, as in Moon+:
                    // an up or down move does nothing (the left edge sets the
                    // brightness, handled above). A short quick flick is enough.
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        if (busy || menu || selecting || selection != null) return@awaitEachGesture
                        val slop = viewConfiguration.touchSlop
                        var horizontal = false
                        // A flick can end before a single move after the slop arrives.
                        var lifted = false
                        val tracker = VelocityTracker()
                        tracker.addPosition(down.uptimeMillis, down.position)
                        var lastTime = down.uptimeMillis
                        var crossed = down.position
                        while (!horizontal) {
                            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
                                ?: return@awaitEachGesture
                            if (change.isConsumed || selecting || selection != null) return@awaitEachGesture
                            // A finger held still that long is a long press: it selects words,
                            // and moving it afterwards extends the selection, never turns.
                            if (change.uptimeMillis - down.uptimeMillis >= viewConfiguration.longPressTimeoutMillis) return@awaitEachGesture
                            tracker.addPosition(change.uptimeMillis, change.position)
                            lastTime = change.uptimeMillis
                            val moved = change.position - down.position
                            if (moved.getDistance() > slop) {
                                // Steeper than about 35 degrees: not a page turn.
                                if (abs(moved.x) < abs(moved.y) * 1.4f) return@awaitEachGesture
                                horizontal = true
                                crossed = change.position
                                lifted = !change.pressed
                                change.consume()
                            } else if (!change.pressed) {
                                return@awaitEachGesture
                            }
                        }
                        var lastX = down.position.x
                        // Followed here: the animation catches up a frame later.
                        var position = slide.value
                        if (lifted) {
                            position += crossed.x - down.position.x
                            lastX = crossed.x
                        }
                        dragging = true
                        try {
                            while (!lifted) {
                                val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                                tracker.addPosition(change.uptimeMillis, change.position)
                                lastTime = change.uptimeMillis
                                change.consume()
                                touchY = change.position.y
                                val amount = change.position.x - lastX
                                lastX = change.position.x
                                val neighbour = if (position + amount < 0) controller.next else controller.previous
                                // Without a page to show the finger meets resistance.
                                position += if (neighbour == null) amount * 0.2f else amount
                                val target = position
                                scope.launch { slide.snapTo(target) }
                                if (!change.pressed) break
                            }
                        } finally {
                            dragging = false
                        }
                        // Few samples (a very short flick) give no speed: the average then.
                        val elapsed = (lastTime - down.uptimeMillis).coerceAtLeast(1L)
                        val speed = tracker.calculateVelocity().x.takeIf { it != 0f }
                            ?: ((lastX - down.position.x) * 1000f / elapsed)
                        val moved = position
                        val towards = if (moved < 0) +1 else -1
                        // A quick flick turns at once; a slow drag needs only a
                        // small part of the width. Moving back cancels the turn.
                        val flick = abs(speed) > 350.dp.toPx() && (speed < 0) == (towards > 0) && abs(moved) > 8.dp.toPx()
                        val back = (speed < 0) != (towards > 0) && abs(speed) > 150.dp.toPx()
                        val far = abs(moved) > minOf(32.dp.toPx(), size.width * 0.05f) && !back
                        val neighbour = if (towards > 0) controller.next else controller.previous
                        scope.launch {
                            if ((flick || far) && abs(moved) > 2f && neighbour != null) {
                                move(towards, 170, size.width.toFloat())
                            } else {
                                slide.animateTo(0f, tween(150))
                            }
                        }
                    }
                }
        ) {
            val shift = slide.value
            drawIntoCanvas { canvas ->
                val native = canvas.nativeCanvas
                turner.draw(
                    native, settings.effectiveTurn, shift, size.width, size.height,
                    if (touchY.isNaN()) size.height * 0.8f else touchY,
                    current, controller.next, controller.previous,
                ) { target, screen ->
                    for (column in 0 until screen.columns) {
                        target.save()
                        target.translate(leftPx + column * (screen.chapter.style.pageWidth + gutterPx), topPx)
                        screen.chapter.draw(target, screen.left + column, inkColor, signColor)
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

        // Paper of electronic ink would be drawn anew without an end for it.
        val glow = Color(signColor).takeIf { auto && settings.autoLamp && !settings.eink }
        if (glow != null && current != null && !settings.scrollMode) {
            val way = remember(current) { LampWay(List(current.columns) { current.chapter.lampLines(current.left + it) }) }
            AutoLamp(glow) {
                // While the page turns there is no line to go along.
                way.at(autoState.ring).takeIf { slide.value == 0f && autoState.screen === current }?.let { spot ->
                    val left = leftPx + spot.column * (current.chapter.style.pageWidth + gutterPx)
                    spot.copy(left = left + spot.left, x = left + spot.x, y = topPx + spot.y)
                }
            }
        }

        if (current == null) {
            val failure = controller.error
            if (failure == null) {
                Waiting(Modifier.align(Alignment.Center), muted, accent)
            } else {
                Column(
                    Modifier.align(Alignment.Center).padding(24.dp).widthIn(max = 460.dp).floating(RoundedCornerShape(24.dp)).padding(horizontal = 28.dp, vertical = 24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Words(t("app.reader.failed"), titleLetters(24f)) { title }
                    Spacer(Modifier.height(8.dp))
                    Words(failure, sayLetters(15f)) { quiet }
                    Spacer(Modifier.height(22.dp))
                    LampButton(t("app.reader.failed.leave.button"), high = 48.dp, large = false, action = leave)
                }
            }
        } else {
            // Header: the section being read; on the first page of a chapter,
            // whose heading is on the page anyway, the title of the book. FB2 has no headings in the text.
            val header = if (current.firstPage == 0 && current.left <= 0 && (current.chapter.headed || controller.isFront)) {
                controller.outline?.title.orEmpty()
            } else {
                controller.sectionTitle()
            }
            val marked = controller.marksOn(current).isNotEmpty()
            HeadLine(
                header, muted,
                Modifier
                    .align(Alignment.TopStart)
                    .padding(start = left, end = right + if (marked) 28.dp else 0.dp, top = (top - 30.dp).coerceAtLeast(2.dp))
            )
            if (marked) {
                Sign(
                    Signs.FLAG,
                    Modifier
                        .align(Alignment.TopEnd)
                        .padding(end = 12.dp)
                        .offset(y = (-3).dp),
                    size = 32.dp, filled = true
                ) { lamp }
            }

            // The foot as in Moon+: battery and clock, time left in the chapter with the page in it, time left in the book, percent of the book.
            // Automatic reading goes at its own speed, whatever the usual one is.
            val at = if (auto) autoSpeed else null
            val left2 = if (settings.timeLeft) remember(current, controller.pace, at) { controller.minutesLeft(current, at) } else null
            val pageCount = if (fixed) controller.outline!!.chapters.size else current.chapter.pageCount
            fun pageOf(column: Int): Int? = if (fixed) current.chapter.index + 1 else (current.left + column).takeIf { it in 0 until pageCount }?.plus(1)
            val room = (bottom - cutout.calculateBottomPadding() - 30.dp).coerceAtLeast(2.dp)
            // The way back stands there for a while: then nothing looks out from under it.
            val footSeen = animateFloatAsState(if (controller.before != null && !menu) 0f else 1f, if (settings.eink) snap() else tween(220), label = "foot")
            FootLine(
                Foot(battery, if (settings.pageClock) clock else "", left2?.first, left2?.second, pageOf(0), if (columns == 2) pageOf(1) else null, pageCount, exactPercent(controller.fraction())),
                muted, with(density) { pageWidth.toDp() }, gutter.takeIf { columns == 2 },
                Modifier.align(Alignment.BottomStart).padding(start = left, bottom = room + cutout.calculateBottomPadding()).graphicsLayer { alpha = footSeen.value }
            )
            // Under it lies the way through the book, where the margin leaves it the room.
            if (settings.bookLine && room >= 10.dp) {
                val open = controller.chapters.span(current.chapter.index)
                BookLine(
                    controller.fraction(), open.start, open.endInclusive, paper, muted,
                    Modifier.align(Alignment.BottomStart).padding(start = left, end = right, bottom = cutout.calculateBottomPadding() + 2.dp).fillMaxWidth().graphicsLayer { alpha = footSeen.value }
                )
            }
        }

        // Automatic turns: the time of a screen is its words at the reading speed.
        LaunchedEffect(settings.scrollMode) { if (!settings.scrollMode) controller.returnToPages() }
        LaunchedEffect(current, settings.scrollMode) {
            if (settings.scrollMode) return@LaunchedEffect
            autoState.ring = 0f
            autoState.screen = current
        }
        val held = autoPaused || covered || dragging || away || asking || controller.offered != null ||
            selecting || selection != null || noted != null
        LaunchedEffect(auto, held, current, autoSpeed, settings.scrollMode) {
            val screen = current
            if (!auto || held || screen == null || settings.scrollMode) return@LaunchedEffect
            val words = screen.chapter.words(screen.firstPage, screen.lastPage)
            autoState.words = words
            // Pages of pictures get a few seconds of their own.
            val millis = (words * 60_000f / autoSpeed).coerceIn(4_000f, 900_000f)
            // Counted by the clock and not by an animation: where the system is told to
            // remove animations they end at once, and the book would leaf itself through.
            var last = withFrameNanos { it }
            while (autoState.ring < 1f) {
                val now = withFrameNanos { it }
                autoState.ring = (autoState.ring + (now - last) / 1e6f / millis).coerceAtMost(1f)
                last = now
            }
            if (screen.chapter.index + 1 >= controller.chapterCount && controller.next == null) {
                auto = false
                return@LaunchedEffect
            }
            // The next chapter may still be laid out: a long one takes a moment.
            val ready = kotlinx.coroutines.withTimeoutOrNull(20_000) {
                snapshotFlow { controller.next }.first { it != null }
            }
            if (ready == null) auto = false else turns.trySend(Turn(+1, screen))
        }
        if (auto && current != null) {
            AutoCircle(
                state = autoState,
                settings = settings,
                pace = controller.pace?.wordsPerMinute ?: 220,
                scrolling = settings.scrollMode,
                chapterLeft = if (!settings.timeLeft) null else remember(current, controller.pace, autoSpeed) {
                    controller.minutesLeft(current, autoSpeed)?.first?.let(::minutesShort)
                },
                paused = autoPaused,
                asking = asking,
                color = ink,
                modifier = Modifier.align(Alignment.CenterEnd),
                toggle = { autoPaused = !autoPaused },
                stop = { auto = false; autoPaused = false },
            )
        }

        // A few words about what a button has just done.
        var said by remember { mutableStateOf<Pair<Int, String>?>(null) }
        fun say(words: String) {
            said = (said?.first ?: 0) + 1 to words
        }

        // What can be done with selected words.
        Passing(selection.takeIf { !selecting }, Modifier.fillMaxSize()) { chosen ->
            val context = androidx.compose.ui.platform.LocalContext.current
            val words = remember(chosen) { chosen.chapter.selectedText(chosen.start, chosen.end) }
            val place = remember(chosen, leftPx, topPx, gutterPx) { placeOf(chosen, leftPx, topPx, gutterPx) }
            // The bar is still seen for a moment while it goes: a second press must not do it again.
            fun once(act: () -> Unit) = {
                if (selection != null) {
                    act()
                    selection = null
                }
            }
            WordBar(
                Modifier.beside { if (chosen.page < 0) place.translate(0f, -scrolledBy.floatValue) else place },
                mark = once { controller.addBookmarkAt(chosen.chapter.index, chosen.chapter.charsAt(chosen.start)) },
                copy = once {
                    val clip = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE)
                        as android.content.ClipboardManager
                    clip.setPrimaryClip(android.content.ClipData.newPlainText("Orbit", words))
                    // Newer systems say it themselves.
                    if (android.os.Build.VERSION.SDK_INT < 33) say(t("app.reader.selection.copied"))
                },
                find = once {
                    controller.search(words)
                    panel = PanelTab.Search
                },
                share = once {
                    val send = android.content.Intent(android.content.Intent.ACTION_SEND)
                        .setType("text/plain")
                        .putExtra(android.content.Intent.EXTRA_TEXT, words)
                    context.startActivity(android.content.Intent.createChooser(send, null))
                },
                close = once { },
            )
        }

        // The book on the horizon: its chapters, and the place in it.
        val chapters = rememberStripBook(controller.outline, controller.pace?.chapterWords)
        LaunchedEffect(strip, chapters) {
            val book = chapters ?: return@LaunchedEffect
            strip.chapters = book.count
            // What was not seen does not have to run.
            var first = true
            snapshotFlow { book.place(controller.chapterIndex, controller.chapterOffset) }.collect { place ->
                strip.follow(place, atOnce = first || !strip.shown)
                first = false
            }
        }
        LaunchedEffect(strip, menu) { strip.show(menu) }

        // A jump, a chosen chapter or a position from another device or Moon+: the way back. With the menu it stands on the horizon.
        val back = controller.before
        if (back != null) {
            LaunchedEffect(back, leaps) {
                // That to a page which gave way to another device waits for the reader, however long he does not look.
                if (!back.chosen) return@LaunchedEffect
                kotlinx.coroutines.delay(60_000)
                controller.forgetBack()
            }
        }
        val foot = Modifier.align(Alignment.BottomCenter).padding(bottom = 3.dp + cutout.calculateBottomPadding(), start = 12.dp, end = 12.dp)
        Passing(back.takeIf { !menu && strip.bare }, foot) { left ->
            BackPill(
                chapters?.let { wayBackWords(it.share(it.place(left.chapter, left.offset)), controller.fraction()) } ?: t("app.reader.back.button"),
                if (left.chosen) null else t("app.reader.back.other.device"),
                go = { controller.goBack() }, forget = { controller.forgetBack() },
            )
        }

        // What the buttons of the reading menu do.
        val configuration = androidx.compose.ui.platform.LocalConfiguration.current
        fun press(button: ToolButton) {
            when (button) {
                ToolButton.DayNight -> {
                    settings.eink = false
                    val theme = settings.readerTheme
                    if (theme == ReaderTheme.App) {
                        settings.theme = if (look.dark) ThemeMode.Light else ThemeMode.Dark
                    } else {
                        settings.readerTheme = if (look.dark) settings.dayTheme else settings.nightTheme
                    }
                }
                ToolButton.Chapters -> { panel = PanelTab.Chapters; menu = false }
                ToolButton.Bookmarks -> { panel = PanelTab.Bookmarks; menu = false }
                ToolButton.Search -> { panel = PanelTab.Search; menu = false }
                ToolButton.Pictures -> { controller.loadImages(); panel = PanelTab.Pictures; menu = false }
                ToolButton.Auto -> { auto = !auto; autoPaused = false; menu = false }
                // The page is the living picture of its settings: nothing else stands on it meanwhile.
                ToolButton.Look -> { sheet = OptionsTab.Text; menu = false }
                ToolButton.Themes -> { sheet = OptionsTab.Theme; menu = false }
                ToolButton.Control -> { sheet = OptionsTab.Control; menu = false }
                ToolButton.Filter -> settings.nightFilter = !settings.nightFilter
                ToolButton.Eink -> settings.eink = !settings.eink
                ToolButton.Scroll -> settings.scrollMode = !settings.scrollMode
                ToolButton.Rotation -> {
                    toggleScreenLock(settings, configuration)
                    say(screenLockText(settings.screenLock))
                }
                ToolButton.Sync -> cloud.syncNow(bookId)
            }
        }
        val tools = ToolState(
            auto = auto, warm = settings.nightFilter, eink = settings.eink, scroll = settings.scrollMode, dark = look.dark,
            lock = settings.screenLock, syncing = cloud.syncing, marks = controller.bookmarks.size, found = controller.searchHits?.size ?: 0,
        )
        val count = {
            // The page on the screen counts too: its time is written first.
            controller.pause()
            cloud.syncAuto(null)
            counting = true
            menu = false
        }
        val leap = { chapter: Int, offset: Int ->
            // A question about a newer place may come up under the finger: until it is answered nobody goes anywhere.
            if (controller.offered == null) {
                controller.leap(chapter, offset)
                leaps++
            }
            // The lamp must not run back before the text of the new place is laid out.
            chapters?.let { strip.follow(it.place(controller.chapterIndex, controller.chapterOffset), atOnce = !strip.shown) }
            Unit
        }
        // The words of a footnote come beside its sign; where nothing can be read behind it, the sign leads to its place.
        val leaping by rememberUpdatedState(leap)
        LaunchedEffect(controller) {
            for (one in pressed) {
                val link = one.sign.link
                val note = controller.footnote(one.sign.chapter, link.from.toInt())
                // The shelf may have been busy: meanwhile the page was turned, or a menu lies over it.
                val here = if (settings.scrollMode) controller.current?.chapter else controller.current
                if (hidden || here !== one.on) continue
                if (note != null) noted = Noted(note, one.place, settings.scrollMode) else leaping(link.chapter.toInt(), link.offset.toInt())
            }
        }
        // The menu, a drawer or a question comes over the page: the note goes.
        LaunchedEffect(covered) { if (covered) noted = null }
        // When its line has left the page it belongs to nothing any more.
        LaunchedEffect(noted, topPx, pageHeight) {
            val now = noted?.takeIf { it.scrolled } ?: return@LaunchedEffect
            snapshotFlow { now.sign.bottom - scrolledBy.floatValue > topPx && now.sign.top - scrolledBy.floatValue < topPx + pageHeight }.first { !it }
            noted = null
        }
        Passing(noted, Modifier.fillMaxSize()) { now ->
            NoteCard(now.note, Modifier.beside { if (now.scrolled) now.sign.translate(0f, -scrolledBy.floatValue) else now.sign }) {
                // It is still seen for a moment while it goes.
                if (noted != null) leaping(now.note.chapter.toInt(), now.note.offset.toInt())
                noted = null
            }
        }

        // In a menu a switch has its name, and a tick while it is on; everything else says what it does.
        fun lineOf(button: ToolButton, apart: Boolean): Line {
            val switch = isSwitch(button)
            val sign = toolSign(button, if (switch) ToolState() else tools)
            return Line(toolSentence(button, tools), sign, on = switch && isOn(button, tools), apart = apart) { press(button) }
        }

        // The menu: shown by a tap in the middle of the page. While it goes it is still seen, but not pressed.
        var crest by remember { mutableFloatStateOf(0f) }
        if (menu || !strip.bare) {
            val shown = settings.toolbar
            val covers = rememberCovered()
            val sizes = rememberBarSizes(shown, tools)
            val frame = rememberStripFrame(maxWidth.value, maxHeight.value, covers, sizes)
            SideEffect { crest = maxHeight.value - frame.crest }
            val roomy = maxWidth.value - covers.left - covers.right >= ROOMY
            val upper = upperFrame(frame, covers, density.fontScale, settings.todaySpeed)
            if (current != null) {
                val scrolls = settings.scrollMode
                val columns = remember(current, leftPx, topPx, gutterPx, screenWidth, scrolls) {
                    columnsOf(current, leftPx, topPx, gutterPx, screenWidth, if (scrolls) ({ scrolledBy.floatValue }) else null)
                }
                PageVeil(strip, frame, upper.height, ground, columns, scrolls)
            }
            if (current != null) ReadingStrip(
                strip, menu, frame, ground, chapters,
                flags = remember(controller.bookmarks, chapters) { flagsOf(controller.bookmarks, chapters) },
                sparks = remember(controller.searchHits, chapters) { sparksOf(controller.searchHits, chapters) },
                back = back?.let { chapters?.place(it.chapter, it.offset) },
                left = if (!settings.timeLeft) null else remember(current, controller.pace, auto, autoSpeed, controller.chapterOffset) { controller.minutesLeft(current, if (auto) autoSpeed else null) },
                speed = if (!settings.timeLeft || fixed) 0 else if (auto) autoSpeed else controller.pace?.wordsPerMinute ?: 0,
                buttons = shown, sizes = sizes, tools = tools,
                hands = StripHands(
                    press = ::press,
                    more = { at ->
                        val others = ToolButton.entries.filter { it !in shown }
                        // With all of them in the bar there is nothing more but their order.
                        if (others.isEmpty()) editingButtons = true
                        else asked = Asked(at, others.map { lineOf(it, false) } + Line(t("app.reader.menu.buttons.arrange"), Signs.PEN, apart = true) { editingButtons = true })
                    },
                    leap = leap,
                    goBack = { controller.goBack() },
                    step = { way ->
                        controller.chapterStep(way)
                        leaps++
                    },
                    contents = { press(ToolButton.Chapters) },
                    statistics = count,
                    sink = { menu = false },
                ),
            )
            val outline = controller.outline
            UpperLine(
                strip, menu, covers, frame, upper, readingDay, (hour % 100u).toInt() + minute / 60f, outline?.let { bookName(it.title, "", "").title }.orEmpty(), controller.sectionTitle(), kept(cloud),
                marked = current?.let { controller.marksOn(it).isNotEmpty() } == true, lock = settings.screenLock,
                hands = UpperHands(
                    close = leave, contents = { press(ToolButton.Chapters) },
                    exchange = {
                        when {
                            !cloud.signedIn -> say(t("app.reader.kept.here.message"))
                            cloud.refused -> say(t("app.reader.kept.sign.in.message", *named(cloud.connected.first().kind)))
                            else -> {
                                // On a phone the sign stands alone: only this tells what it means.
                                if (!roomy) say(kept(cloud).words)
                                cloud.syncNow(bookId)
                            }
                        }
                    },
                    mark = { controller.toggleBookmark() },
                    lock = { press(ToolButton.Rotation) },
                    more = { at ->
                        val others = ToolButton.entries.filter { it !in shown && it != ToolButton.Look && it != ToolButton.Themes && it != ToolButton.Control }
                        asked = Asked(at, listOf(
                            Line(t("app.reader.statistics"), Signs.STATS) { count() },
                            Line(t("app.reader.menu.text"), ReaderSigns.LETTERS) { press(ToolButton.Look) },
                            Line(t("app.reader.menu.themes"), Signs.COLOURS) { press(ToolButton.Themes) },
                            Line(ToolButton.Control.label, Signs.TOUCH) { press(ToolButton.Control) },
                            Line(t("app.reader.menu.options"), Signs.TUNE) { sheet = OptionsTab.Other; menu = false },
                            Line(t("app.reader.menu.buttons"), ReaderSigns.BAR) { editingButtons = true },
                            Line(t("app.reader.menu.names"), Signs.SWAP) { editingNames = true },
                        ) + others.mapIndexed { at, button -> lineOf(button, at == 0) })
                    },
                ),
            )
        }
        asked?.let { ReaderMenu(it.at, { asked = null }, it.lines) }

        // Chapters, bookmarks, pictures, the search.
        panel?.let { tab ->
            BookPanel(
                controller, tab,
                close = { panel = null },
                open = { chapter, offset ->
                    leap(chapter, offset)
                    panel = null
                },
                view = { picture -> viewing = picture }
            )
        }

        // A newer position from another device: go there or stay, as in Moon+.
        controller.offered?.let { saved ->
            val (chapter, offset) = controller.offeredHere
            Question(t("app.reader.there.ask"), t("app.reader.there.go.button"), act = { controller.acceptOffered() }, close = { controller.declineOffered() }, no = t("app.reader.there.stay.button")) {
                if (chapters != null) TwoPlaces(chapters, chapters.place(chapter, offset), chapters.place(saved.chapter.toInt(), saved.offset.toInt()), Modifier.fillMaxWidth())
                // A position taken from Moon+ is recorded as this device's own.
                PlaceLine(if (saved.own) t("app.reader.there.moon") else deviceName(saved.device), saved.percent, controller.sectionAt(saved.chapter.toInt(), saved.offset.toInt()), far = true)
                Spacer(Modifier.height(12.dp))
                PlaceLine(t("app.reader.there.this"), controller.offeredFrom ?: controller.fraction(), controller.sectionAt(chapter, offset), far = false)
            }
        }

        // The settings stand beside the page on a wide screen and below it on a phone: what is changed is seen at once.
        sheet?.let { tab ->
            val aside = maxWidth >= 700.dp
            val half = maxHeight * 0.5f
            CompositionLocalProvider(program) {
                Drawer(if (aside) t("app.reader.options") else null, { sheet = null }, veil = false) {
                    Box(if (aside) Modifier else Modifier.heightIn(max = half)) { ReaderOptionsTabs(settings, tab, cloud, library) }
                }
            }
        }

        if (counting) {
            val back = {
                counting = false
                controller.resume()
            }
            val openAt = { _: String, from: Long ->
                back()
                controller.choose(from)
            }
            CompositionLocalProvider(program) {
                // Between its words and before it is loaded a press would go through to the page.
                Box(Modifier.fillMaxSize().deaf()) {
                    BookStatsScreen(library, settings, bookId, cloud.shelfVersion, cloud.exchange, open = { back() }, openAt, changed = { cloud.syncSoon(bookId, 3_000) }, close = back)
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
                    leap(image.chapter.toInt(), image.offset.toInt())
                    viewing = null
                    panel = null
                }
            )
        }

        // Darkening below the lowest brightness and the warm light lie over everything.
        Above { ScreenFilters(settings) }
        Passing(settings.brightness.takeIf { adjusting }, Modifier.align(Alignment.CenterStart).padding(start = 56.dp)) { BrightnessBadge(it) }
        // Where the position went, for a moment, as in Moon+.
        val notice = cloud.notice
        var shownNotice by remember { mutableIntStateOf(notice?.first ?: 0) }
        var noticeText by remember { mutableStateOf<String?>(null) }
        LaunchedEffect(notice) {
            if (notice != null && notice.first > shownNotice) {
                shownNotice = notice.first
                noticeText = notice.second
                kotlinx.coroutines.delay(2600)
                noticeText = null
            }
        }
        LaunchedEffect(said) {
            val (_, text) = said ?: return@LaunchedEffect
            noticeText = text
            kotlinx.coroutines.delay(2000)
            noticeText = null
        }
        // Over the strip when it is there.
        Passing(noticeText, Modifier.align(Alignment.BottomCenter).padding(bottom = if (menu) crest.dp + 62.dp else bottom + 12.dp, start = 24.dp, end = 24.dp)) { ReaderNotice(it) }
    }

    CompositionLocalProvider(program) {
        if (editingButtons) ToolbarEditor(settings) { editingButtons = false }
        if (editingNames) NamesDialog(settings) { editingNames = false }
    }
}

/** Who read to a position, in words. */
private fun deviceName(device: String): String = when {
    device.startsWith("desktop") -> t("app.reader.there.computer")
    device.startsWith("android") -> t("app.reader.there.android")
    device.all { it.isDigit() } || device.isBlank() -> t("app.reader.there.moon")
    else -> t("app.reader.there.device", "device" to device)
}
