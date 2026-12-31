package dev.orbit.reader.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableFloatState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.ceil
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/**
 * What automatic reading is doing at the moment, for the circle at the edge.
 * Kept apart from the parameters: it changes with every frame, and only the
 * circle has to be drawn again.
 */
class AutoState {
    /** How full the ring is: the way to the turn of the page or to the end of the chapter. */
    var ring by mutableFloatStateOf(0f)
    /** The screen the ring counts for: just after a turn it is still full, and belongs to the page before. */
    var screen by mutableStateOf<Screen?>(null)
    /** Words on the screen as the speed counts them; 0 while unknown. */
    var words by mutableIntStateOf(0)
    /** Seconds until the next chapter opens, while scrolling waits at the end of one. */
    var hold by mutableStateOf<Int?>(null)
}

/**
 * Runs an animation that a finger or another animation may take over. Being
 * taken over is reported as a cancellation, which would silently end the whole
 * effect around it: taps and automatic reading would stop until a menu
 * restarted them. Only the end of the effect itself goes on up.
 */
internal suspend fun untilTaken(animation: suspend () -> Unit) {
    try {
        animation()
    } catch (_: CancellationException) {
        currentCoroutineContext().ensureActive()
    }
}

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
    /** The colour of the signs of footnotes. */
    signColor: Int,
    highlight: android.graphics.Paint,
    selection: TextSelection?,
    commands: Channel<Int>,
    auto: Boolean,
    autoPaused: Boolean,
    /** Speed of automatic scrolling in words per minute. */
    autoSpeed: Int,
    /** Seconds to wait at the end of a chapter; null: as long as reading the rest takes. */
    autoEndSeconds: Int?,
    autoState: AutoState,
    onAutoEnd: () -> Unit,
    /** A tap, how wide the page is, and the sign of a footnote that stands there. */
    onTap: (Offset, Float, Pressed?) -> Unit,
    onPicture: (String) -> Unit,
    onSelect: (TextSelection) -> Unit,
    /** How far the chapter is scrolled, in pixels: what lies over chosen words moves with them. */
    height: MutableFloatState = remember { mutableFloatStateOf(0f) },
    modifier: Modifier = Modifier,
    /** The colour of the lamp that goes along under the line where the eyes are; null without it. */
    lamp: Color? = null,
) {
    val scope = rememberCoroutineScope()
    var chapter by remember { mutableStateOf<ChapterPages?>(null) }
    var y by height
    // The height that is saved already. Opening a place rounds it to a line and
    // to the end of the chapter; as long as nobody scrolls, that must not be
    // saved as a new, earlier place.
    val saved = remember { floatArrayOf(0f) }
    val line = remember { ReadingLine() }
    val ending = remember { ChapterEnd() }
    // How far the finger pulled past an end of the chapter.
    var pull by remember { mutableFloatStateOf(0f) }
    // Which edge the reader was already at when the gesture began: only then
    // does pulling turn the chapter, so a fling never runs into the next one.
    var edge by remember { mutableStateOf(0) }

    // Room before the chapter and after it for the buttons to the neighbouring ones.
    val spare = with(LocalDensity.current) { 76.dp.toPx() }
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
        saved[0] = y
    }

    fun report() {
        val pages = chapter ?: return
        if (y == saved[0]) return
        if (controller.scrolledTo(pages, pages.placeAtY(y + 1f), null)) saved[0] = y
    }

    // The place and the words since the last report are not lost when the book closes.
    DisposableEffect(controller) {
        controller.settleScroll = ::report
        onDispose { controller.settleScroll = null }
    }

    /**
     * Opens the chapter after (+1) or before (-1) `pages`, at its start or its
     * end; false when it cannot, or when the reader has gone elsewhere since.
     */
    suspend fun open(direction: Int, pages: ChapterPages): Boolean {
        val other = controller.chapterPages(pages.index + direction) ?: return false
        if (chapter !== pages) return false
        chapter = other
        y = if (direction > 0) 0f else textBottom(other)
        val taken = controller.scrolledTo(other, other.placeAtY(y + 1f), if (direction > 0) pages else null)
        // Not while a question is open: told again by the next report then.
        saved[0] = if (taken) y else Float.NaN
        return true
    }

    fun step(direction: Int) {
        // From the chapter of this moment: two quick taps are one step, not two.
        val pages = chapter ?: return
        scope.launch { open(direction, pages) }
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
    LaunchedEffect(controller, heightPx) {
        for (direction in commands) {
            val pages = chapter ?: continue
            val atEnd = if (direction > 0) y >= bottom(pages) - 1f else y <= top(pages) + 1f
            if (atEnd) {
                // Waited for, so that the next tap in the queue scrolls the new chapter.
                open(direction, pages)
            } else {
                val line = pages.lineHeight.toFloat()
                untilTaken { state.animateScrollBy(-direction * (heightPx - line)) }
                report()
            }
        }
    }

    // Automatic scrolling: the text moves as fast as its words are read.
    val speed by rememberUpdatedState(autoSpeed)
    val endSeconds by rememberUpdatedState(autoEndSeconds)
    LaunchedEffect(auto, autoPaused, controller, heightPx) {
        autoState.hold = null
        if (!auto || autoPaused) {
            // The menu over the text shows where the text really is.
            report()
            return@LaunchedEffect
        }
        val pace = ScrollPace()
        var last = withFrameNanos { it }
        var unreported = 0f
        // What rounding took from the steps: far down a long text the height is no
        // longer exact to a part of a pixel, and slow scrolling would stand still.
        var rest = 0f
        while (true) {
            val now = withFrameNanos { it }
            // A stalled frame must not become a jump of the text.
            val seconds = ((now - last) / 1e9f).coerceAtMost(0.1f)
            last = now
            val pages = chapter ?: continue
            // After a turn of the screen the chapter is still laid out for the old
            // height: its end is not where it seems to be.
            if (pages.style.pageHeight.toFloat() != heightPx) continue
            // The finger leads: the text moves on by itself once it lets go. It is
            // moved here directly, not through the scroll state, which the finger
            // takes away from everybody else.
            if (state.isScrollInProgress) {
                pace.stop()
                rest = 0f
                continue
            }
            val end = bottom(pages)
            if (y < end - 0.5f) {
                ending.leave()
                autoState.hold = null
                rest += pace.advance(pages, y, heightPx, speed, seconds)
                val before = y
                y = (y + rest).coerceAtMost(end)
                rest -= y - before
                line.follow(pages, y, heightPx, pace.reading * seconds)
                autoState.ring = (y / end).coerceIn(0f, 1f)
                autoState.words = pace.words.toInt()
                unreported += seconds
                if (unreported > REPORT_SECONDS) {
                    unreported = 0f
                    report()
                }
                continue
            }
            if (pages.index + 1 >= controller.chapterCount) {
                report()
                onAutoEnd()
                return@LaunchedEffect
            }
            // The end of the chapter is on the screen, but the eyes are higher.
            line.follow(pages, y, heightPx, 0f)
            val left = ending.wait(pages, speed to endSeconds, seconds) {
                // Laid out meanwhile, the next chapter then opens at once.
                scope.launch { controller.chapterPages(pages.index + 1) }
                // At the end of a chapter the reader may want his pause, not where the maker of the book has cut one.
                endSeconds?.takeIf { !controller.goesOn(pages.index + 1) }?.toFloat() ?: ScrollPace.waitFor(pages.wordsBetweenY(line.y, pages.height.toFloat()), speed)
            }
            if (left > 0f) {
                autoState.hold = ceil(left).toInt()
                autoState.ring = ending.passed
                continue
            }
            autoState.hold = null
            ending.leave()
            unreported = 0f
            rest = 0f
            pace.stop()
            if (!open(+1, pages) && chapter === pages) {
                // The next chapter cannot be read: standing still is better than trying forever.
                onAutoEnd()
                return@LaunchedEffect
            }
        }
    }

    Box(modifier.fillMaxSize()) {
    Canvas(
        Modifier
            .fillMaxSize()
            .clipToBounds()
            .scrollable(state, Orientation.Vertical)
            .pointerInput(controller, leftPx, topPx, heightPx) {
                detectTapGestures(
                    onTap = {
                        // What lies behind the margins is not seen, and not meant.
                        val inside = it.y >= topPx && it.y <= topPx + heightPx
                        onTap(it, size.width.toFloat(), if (inside) chapter?.signAtAbsolute(it.x - leftPx, it.y - topPx + y) else null)
                    },
                    onLongPress = { point ->
                        val pages = chapter ?: return@detectTapGestures
                        val inside = point.y - topPx + y
                        val at = pages.hitAbsolute(point.x - leftPx, inside) ?: return@detectTapGestures
                        val picture = pages.pictureAt(at)
                        if (picture != null) {
                            onPicture(picture.path)
                        } else if (pages.hasWord(at)) {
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
            pages.drawSpan(native, y, y + heightPx, inkColor, signColor)
            if (selection != null && selection.page < 0 && selection.chapter === pages) {
                pages.selectionPathAbsolute(selection.start, selection.end)?.let { path ->
                    native.translate(0f, -y)
                    native.drawPath(path, highlight)
                }
            }
            native.restore()
        }
    }
    val pages = chapter
    if (pages != null && lamp != null) AutoLamp(lamp, Modifier.padding(top = with(LocalDensity.current) { topPx.toDp() }).height(with(LocalDensity.current) { heightPx.toDp() }).clipToBounds()) {
        // At the end of a chapter the text stands still, and the eyes go on to its last line.
        val read = if (autoState.hold == null) line.y else line.y + (pages.height - line.y) * autoState.ring
        val top = y
        pages.lampAt(read.coerceAtLeast(top))?.let { it.copy(left = leftPx + it.left, x = leftPx + it.x, y = it.y - top) }
    }
    if (pages != null) {
        // The text may move with every frame: where it ends and begins is asked only while placing.
        fun pulled() = -(pull.coerceIn(-heightPx, heightPx) * 0.25f).let { if (abs(it) < 1f) 0f else it }
        Neighbours(
            pages, topPx, heightPx, before = pages.index > 0, after = pages.index + 1 < controller.chapterCount,
            within = controller.goesOn(pages.index), further = controller.goesOn(pages.index + 1),
            start = { pulled() - y }, end = { pages.height - y + pulled() }, hold = { autoState.hold }, step = ::step,
        )
    }
    }
}

/**
 * The buttons to the neighbouring chapters ride with the text, just past its end and before its start, and show as soon as that edge is
 * on the screen (as in Moon+), also while scrolling. They live in the text area and are cut by its edges, so they slide in with the text
 * from the first pixel. `start` and `end` tell where the text begins and ends in that area. A chapter may lie in several files: `within`
 * says that this one goes on with the text before it, `further` that the next one goes on with it.
 */
@Composable
private fun BoxScope.Neighbours(
    pages: ChapterPages, top: Float, high: Float, before: Boolean, after: Boolean, within: Boolean, further: Boolean,
    start: () -> Float, end: () -> Float, hold: () -> Int?, step: (Int) -> Unit,
) {
    val density = LocalDensity.current
    val gap = with(density) { 12.dp.toPx() }
    val tall = with(density) { NEIGHBOUR.toPx() }
    val below by remember(pages, high, after) { derivedStateOf { after && end() + gap < high } }
    val above by remember(pages, high, before) { derivedStateOf { before && start() - gap > 0f } }
    Box(Modifier.align(Alignment.TopCenter).padding(top = with(density) { top.toDp() }).fillMaxWidth().height(with(density) { high.toDp() }).clipToBounds()) {
        if (below) NeighbourButton(
            nextTold(further, hold()), +1,
            Modifier.align(Alignment.TopCenter).offset { IntOffset(0, (end() + gap).toInt()) }, step,
        )
        if (above) NeighbourButton(if (within) t("app.reader.pages.before.button") else t("app.reader.chapter.before"), -1, Modifier.align(Alignment.TopCenter).offset { IntOffset(0, (start() - gap - tall).toInt()) }, step)
    }
}

/** What the button under the text says; `after`: so many seconds, and the text goes on by itself. */
private fun nextTold(further: Boolean, after: Int?): String = when {
    after == null -> if (further) t("app.reader.pages.next.button") else t("app.reader.chapter.next")
    further -> t("app.reader.pages.next.after.button", "time" to countdown(after))
    else -> t("app.reader.chapter.next.after.button", "time" to countdown(after))
}

private val NEIGHBOUR = 48.dp

/** It lies on the page, whatever colour that has, so it brings a ground of its own. */
@Composable
private fun NeighbourButton(words: String, way: Int, modifier: Modifier, step: (Int) -> Unit) = Row(
    modifier.height(NEIGHBOUR).floating(RoundedCornerShape(24.dp), 4.dp).clickable(role = Role.Button) { step(way) }.padding(horizontal = 20.dp),
    horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically
) {
    if (way < 0) Sign(Signs.BACK, size = 20.dp) { lamp }
    Words(words, sayLetters(15.5f), maxLines = 1, softWrap = false)
    if (way > 0) Sign(Signs.ARROW, size = 20.dp) { lamp }
}

/** Automatic scrolling reports the place this often: statistics and the clock follow it. */
private const val REPORT_SECONDS = 15f

/** "12 с", "1 мин 45 с". */
internal fun countdown(seconds: Int): String =
    if (seconds < 100) t("app.reader.after.seconds", "n" to seconds) else t("app.reader.after.minutes", "m" to seconds / 60, "s" to seconds % 60)

/**
 * Where the eyes are while the text moves by itself. A chapter is read from its
 * first line, which stands at the top; people set the speed a little below
 * their own and so drift down to the middle of the screen, where they stay. In
 * a short chapter there is no time for that: most of it is still unread when
 * its end comes into sight.
 */
internal class ReadingLine {
    private var chapter: Any? = null

    /** Height of the line in the chapter, in pixels. */
    var y = 0f
        private set

    /** `top` is the first visible height, `read` the height read since the last call at the set speed. */
    fun follow(chapter: Any, top: Float, screen: Float, read: Float) {
        val first = top.coerceAtLeast(0f)
        if (this.chapter !== chapter) {
            this.chapter = chapter
            y = first
        }
        // A finger may have moved the text: the eyes are always on the screen.
        y = (y + read * FASTER).coerceIn(first, first + screen / 2)
    }

    private companion object {
        const val FASTER = 1.1f
    }
}

/**
 * The wait at the end of a chapter until its last lines are read. A look at the
 * menu or a pause does not start it again: what was read meanwhile stays read.
 */
internal class ChapterEnd {
    private var chapter: Any? = null
    private var setting: Any? = null
    private var whole = 0f
    private var waited = 0f

    /** The part of the wait that is over, 0 to 1. */
    val passed: Float get() = if (whole <= 0f) 1f else (waited / whole).coerceIn(0f, 1f)

    /** The text has left the end again, or the chapter is over. */
    fun leave() {
        chapter = null
    }

    /**
     * Another `seconds` at the end of `chapter`; returns how long is still to wait.
     * `start` tells the whole wait, `setting` what it depends on: at another speed
     * the same part of it is over.
     */
    fun wait(chapter: Any, setting: Any, seconds: Float, start: () -> Float): Float {
        if (this.chapter !== chapter || this.setting != setting) {
            val part = if (this.chapter === chapter) passed else 0f
            whole = start()
            waited = part * whole
            this.chapter = chapter
            this.setting = setting
        }
        waited += seconds
        return whole - waited
    }
}

/**
 * Speed of automatic scrolling in pixels. Words are spread unevenly: a page of
 * dialogue holds half of what a page of description does, a picture holds
 * none. The speed follows the words on the screen, and changes smoothly.
 */
internal class ScrollPace {
    private var velocity = 0f
    private var sinceMeasured = Float.MAX_VALUE
    private var measured: ChapterPages? = null
    private var average = 0f

    /** Pixels a second at which the text is read; the text itself catches up softly. */
    var reading = 0f
        private set

    /** Words on the screen as the speed counts them. */
    var words = 0f
        private set

    /** The text stands still: it will start again softly. */
    fun stop() {
        velocity = 0f
        sinceMeasured = Float.MAX_VALUE
    }

    /** Pixels to move in `seconds`, reading `wordsPerMinute` from height `y` of the chapter. */
    fun advance(pages: ChapterPages, y: Float, screen: Float, wordsPerMinute: Int, seconds: Float): Float {
        sinceMeasured += seconds
        if (sinceMeasured > 0.5f) {
            sinceMeasured = 0f
            if (measured !== pages) {
                measured = pages
                val height = pages.height.toFloat()
                average = pages.wordsBetweenY(0f, height) * screen / maxOf(height, screen)
            }
            words = counted(pages.wordsBetweenY(y, y + screen), average)
        }
        reading = velocity(words, screen, wordsPerMinute)
        // Two thirds of the way to the new speed in a second.
        velocity += (reading - velocity) * (seconds * 1.1f).coerceAtMost(1f)
        return velocity * seconds
    }

    companion object {
        /** A screen with hardly any words (pictures) passes like one with a part of the usual number. */
        private const val SPARSE = 0.35f

        fun counted(words: Int, average: Float): Float = maxOf(words.toFloat(), average * SPARSE, 20f)

        fun velocity(words: Float, screen: Float, wordsPerMinute: Int): Float =
            screen * wordsPerMinute / (words * 60f)

        /** Seconds to read so many words; at least a moment, at most ten minutes. */
        fun waitFor(words: Int, wordsPerMinute: Int): Float =
            (words * 60f / wordsPerMinute).coerceIn(2f, 600f)
    }
}
