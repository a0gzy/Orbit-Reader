package dev.orbit.reader.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlin.math.abs

/**
 * Reading by scrolling, as the scroll mode of Moon+: the text of one chapter
 * moves smoothly up and down with the finger (with inertia). Pulling on past
 * the end of the chapter opens the next one at its start, past the start the
 * previous one at its end.
 *
 * Text area: `leftPx`, `topPx` and `heightPx` in screen pixels.
 */
@Composable
fun ScrollReader(
    controller: ReaderController,
    leftPx: Float,
    topPx: Float,
    heightPx: Float,
    inkColor: Int,
    highlight: android.graphics.Paint,
    selection: TextSelection?,
    commands: Channel<Int>,
    auto: Boolean,
    autoPaused: Boolean,
    autoMillisPerScreen: Float,
    onAutoProgress: (Float) -> Unit,
    onAutoEnd: () -> Unit,
    onTap: (Offset, Float) -> Unit,
    onPicture: (String) -> Unit,
    onSelect: (TextSelection) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var chapter by remember { mutableStateOf<ChapterPages?>(null) }
    var y by remember { mutableFloatStateOf(0f) }
    // How far the finger pulled past an end of the chapter.
    var pull by remember { mutableFloatStateOf(0f) }
    // Which edge the reader was already at when the gesture began: only then
    // does pulling turn the chapter, so a fling never runs into the next one.
    var edge by remember { mutableStateOf(0) }

    // Room before the chapter and after it for the buttons to the neighbouring ones.
    val spare = with(androidx.compose.ui.platform.LocalDensity.current) { 76.dp.toPx() }
    fun textBottom(pages: ChapterPages) = (pages.height - heightPx).coerceAtLeast(0f)
    fun bottom(pages: ChapterPages) =
        textBottom(pages) + if (pages.index + 1 < controller.chapterCount) spare else 0f
    fun top(pages: ChapterPages) = if (pages.index > 0) -spare else 0f

    // Follows the reader when it moves elsewhere (contents, bookmarks, another device).
    val current = controller.current
    LaunchedEffect(current) {
        val screen = current ?: return@LaunchedEffect
        if (screen === controller.scrolled && chapter === screen.chapter) return@LaunchedEffect
        chapter = screen.chapter
        y = screen.chapter.yOf(screen.offset).toFloat().coerceIn(0f, bottom(screen.chapter))
    }

    fun report() {
        val pages = chapter ?: return
        controller.scrolledTo(pages, pages.offsetAtY(y + 1f), null)
    }

    /** Opens the next (+1) or previous (-1) chapter, at its start or its end. */
    fun step(direction: Int) {
        val pages = chapter ?: return
        scope.launch {
            val other = controller.chapterPages(pages.index + direction) ?: return@launch
            chapter = other
            y = if (direction > 0) 0f else textBottom(other)
            controller.scrolledTo(other, other.offsetAtY(y + 1f), if (direction > 0) pages else null)
        }
    }

    val state = rememberScrollableState { delta ->
        val pages = chapter ?: return@rememberScrollableState 0f
        // Finger up (negative delta) moves further into the chapter.
        val wanted = y - delta
        val limit = bottom(pages)
        val next = wanted.coerceIn(top(pages), limit)
        val over = wanted - next
        if ((over > 0f && edge > 0) || (over < 0f && (edge < 0 || edge == 2))) pull += over
        y = next
        // All of it is consumed, the pull past an edge included: the finger
        // keeps its grip, and a fling stops at the edge.
        delta
    }

    // A pull past an end of the chapter turns it once the finger lets go.
    LaunchedEffect(state.isScrollInProgress) {
        if (state.isScrollInProgress) {
            pull = 0f
            val pages = chapter
            edge = when {
                pages == null -> 0
                bottom(pages) < 1f -> 2
                y >= bottom(pages) - 1f -> 1
                y <= top(pages) + 1f -> -1
                else -> 0
            }
            return@LaunchedEffect
        }
        val threshold = heightPx * 0.18f
        when {
            pull > threshold -> step(+1)
            pull < -threshold -> step(-1)
            else -> report()
        }
        pull = 0f
    }

    // Taps, volume keys and the menu: a screen at a time, the next chapter at the end.
    LaunchedEffect(controller) {
        for (direction in commands) {
            val pages = chapter ?: continue
            val atEnd = if (direction > 0) y >= bottom(pages) - 1f else y <= top(pages) + 1f
            if (atEnd) {
                step(direction)
            } else {
                val line = pages.lineHeight.toFloat()
                state.animateScrollBy(-direction * (heightPx - line))
                report()
            }
        }
    }

    // Automatic scrolling: one screen in the time the screen takes to read.
    LaunchedEffect(auto, autoPaused, autoMillisPerScreen) {
        if (!auto || autoPaused || autoMillisPerScreen <= 0f) return@LaunchedEffect
        var last = withFrameNanos { it }
        var travelled = 0f
        var sinceReport = 0f
        while (true) {
            val now = withFrameNanos { it }
            val seconds = (now - last) / 1e9f
            last = now
            val step = heightPx * seconds * 1000f / autoMillisPerScreen
            val pages = chapter ?: continue
            if (y >= bottom(pages) - 0.5f) {
                if (pages.index + 1 >= controller.chapterCount) {
                    onAutoEnd()
                    return@LaunchedEffect
                }
                step(+1)
                travelled = 0f
                continue
            }
            state.scrollBy(-step)
            travelled += step
            sinceReport += step
            onAutoProgress((travelled / heightPx) % 1f)
            if (sinceReport > heightPx) {
                sinceReport = 0f
                report()
            }
        }
    }

    androidx.compose.foundation.layout.Box(modifier.fillMaxSize()) {
    Canvas(
        Modifier
            .fillMaxSize()
            .clipToBounds()
            .scrollable(state, Orientation.Vertical)
            .pointerInput(controller, leftPx, topPx) {
                detectTapGestures(
                    onTap = { onTap(it, size.width.toFloat()) },
                    onLongPress = { point ->
                        val pages = chapter ?: return@detectTapGestures
                        val inside = point.y - topPx + y
                        val at = pages.hitAbsolute(point.x - leftPx, inside)
                        val picture = pages.pictureAt(at)
                        if (picture != null) {
                            onPicture(picture.path)
                        } else {
                            val (start, end) = pages.wordAt(at)
                            onSelect(TextSelection(pages, -1, 0, start, end, start, end))
                        }
                    },
                )
            }
    ) {
        val pages = chapter ?: return@Canvas
        drawIntoCanvas { canvas ->
            val native = canvas.nativeCanvas
            native.save()
            native.clipRect(0f, topPx, size.width, topPx + heightPx)
            native.translate(leftPx, topPx)
            // A little of the pull shows as a gap at the edge.
            val shift = -(pull.coerceIn(-heightPx, heightPx) * 0.25f).let { if (abs(it) < 1f) 0f else it }
            native.translate(0f, shift)
            pages.drawSpan(native, y, y + heightPx, inkColor)
            if (selection != null && selection.page < 0 && selection.chapter === pages) {
                pages.selectionPathAbsolute(selection.start, selection.end)?.let { path ->
                    native.translate(0f, -y)
                    native.drawPath(path, highlight)
                }
            }
            native.restore()
        }
    }
    // The buttons to the neighbouring chapters ride with the text, just past
    // its end and before its start, and show as soon as that edge is on the
    // screen (as in Moon+), also while scrolling.
    val pages = chapter
    if (pages != null) {
        val density = androidx.compose.ui.platform.LocalDensity.current
        val gap = with(density) { 12.dp.toPx() }
        val buttonHeight = with(density) { 48.dp.toPx() }
        // Where the end and the start of the text are on the screen.
        val textEnd = topPx + pages.height - y
        val textStart = topPx - y
        val shift = -(pull.coerceIn(-heightPx, heightPx) * 0.25f).let { if (abs(it) < 1f) 0f else it }
        val nextTop = textEnd + gap + shift
        // The buttons live in the text area and are cut by its edges, so they
        // slide in with the text from the first pixel.
        androidx.compose.foundation.layout.Box(
            Modifier
                .align(androidx.compose.ui.Alignment.TopCenter)
                .padding(top = with(density) { topPx.toDp() })
                .fillMaxWidth()
                .height(with(density) { heightPx.toDp() })
                .clipToBounds()
        ) {
        if (pages.index + 1 < controller.chapterCount && nextTop < topPx + heightPx) {
            androidx.compose.material3.FilledTonalButton(
                onClick = { step(+1) },
                modifier = Modifier
                    .align(androidx.compose.ui.Alignment.TopCenter)
                    .offset { androidx.compose.ui.unit.IntOffset(0, (nextTop - topPx).toInt()) }
            ) { androidx.compose.material3.Text("Следующая глава  →") }
        }
        val previousTop = textStart - gap - buttonHeight + shift
        if (pages.index > 0 && previousTop + buttonHeight > topPx) {
            androidx.compose.material3.FilledTonalButton(
                onClick = { step(-1) },
                modifier = Modifier
                    .align(androidx.compose.ui.Alignment.TopCenter)
                    .offset { androidx.compose.ui.unit.IntOffset(0, (previousTop - topPx).toInt()) }
            ) { androidx.compose.material3.Text("←  Предыдущая глава") }
        }
        }
    }
    }
}
