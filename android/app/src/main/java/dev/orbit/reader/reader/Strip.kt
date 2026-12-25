package dev.orbit.reader.reader

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsIgnoringVisibility
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookmarkInfo
import dev.orbit.reader.core.Outline
import dev.orbit.reader.core.SearchHit
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.soft
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.Finger
import dev.orbit.reader.stats.pieces
import dev.orbit.reader.stats.rememberTicks
import dev.orbit.reader.stats.scrub
import kotlin.math.abs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// The lower half of the menu while reading: the whole book on the horizon under the page, a chapter beside the other, with the lamp where
// the reader is; on the ground below it the bar with his buttons, and the minutes to the end of the chapter and of the book.

/** What can be done from the strip. The reader does it: here nobody knows how. */
@Immutable
internal class StripHands(
    /** A button of the bar. */
    val press: (ToolButton) -> Unit,
    /** The last button of the bar, and where it stands. */
    val more: (Rect) -> Unit,
    /** To a place somebody pointed at: a chapter and characters in it. */
    val leap: (chapter: Int, offset: Int) -> Unit,
    val goBack: () -> Unit,
    /** To the chapter before or after this one. */
    val step: (Int) -> Unit,
    val contents: () -> Unit,
    val statistics: () -> Unit,
    /** Somebody pushes the ground back under the edge. */
    val sink: () -> Unit,
)

/** What the system covers, whether its bars are seen or not: they come and go with the menu, and nothing here may jump by their height. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun rememberCovered(): Covered {
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val bars = WindowInsets.systemBarsIgnoringVisibility.union(WindowInsets.displayCutout)
    return with(density) {
        Covered(bars.getLeft(this, direction).toDp().value, bars.getTop(this).toDp().value, bars.getRight(this, direction).toDp().value, bars.getBottom(this).toDp().value)
    }
}

/** The chapters of the book for the strip. Made beside the page: names are taken apart there, and there may be hundreds. */
@Composable
internal fun rememberStripBook(outline: Outline?, words: List<UInt>?): StripBook? {
    var book by remember { mutableStateOf<StripBook?>(null) }
    LaunchedEffect(outline, words) { book = if (outline == null) null else withContext(Dispatchers.Default) { stripBook(outline, words) } }
    return book
}

/** The bookmarks as flags on the chapters; none before the chapters are known. */
internal fun flagsOf(marks: List<BookmarkInfo>, book: StripBook?): Flags =
    if (book == null) Flags(FloatArray(0), emptyList(), emptyList())
    else marks.map { it.chapter.toInt() to it.offset.toInt() }.let { all -> Flags(FloatArray(all.size) { book.place(all[it].first, all[it].second) }, marks.map { it.snippet }, all) }

/** The found places, in the order of the book. */
internal fun sparksOf(hits: List<SearchHit>?, book: StripBook?): FloatArray =
    if (book == null || hits == null) FloatArray(0) else FloatArray(hits.size) { book.place(hits[it].chapter.toInt(), hits[it].offset.toInt()) }.apply { sort() }

/** Where everything stands in a window of this size with these buttons. */
@Composable
internal fun rememberStripFrame(width: Float, height: Float, covered: Covered, sizes: BarSizes): StripFrame {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(4)
    return remember(width, height, covered, sizes, density) {
        val corner = with(density) {
            val words = measurer.measure(t("ui.to.chapter"), sayLetters(13.5f, FontWeight.Medium), softWrap = false).size.width
            val figures = measurer.measure(longestTime(), figureLetters(24f), softWrap = false).size.width
            maxOf(words, figures).toDp().value + TOUCH.value + 4f
        }
        stripFrame(width, height, covered, StripWants(sizes.wideBar, sizes.narrowBar, corner, density.fontScale))
    }
}

/**
 * The strip. It is composed only while something of it is seen. `book` may still be missing in the first moments, then there is only the
 * ground. `speed` are the words a minute of the reader, `left` the minutes the page itself counts to the end of the chapter and the book.
 */
@Composable
internal fun BoxScope.ReadingStrip(
    state: StripState,
    /** False while it goes: then it is still seen, but not pressed. */
    open: Boolean, frame: StripFrame, page: PageGround, book: StripBook?, flags: Flags, sparks: FloatArray, back: Float?, left: Pair<Int, Int>?, speed: Int,
    buttons: List<ToolButton>, sizes: BarSizes, tools: ToolState, hands: StripHands,
) {
    val ranks = remember(book, frame) { book?.takeIf { it.count > 0 }?.let { Ranks(it.widths, frame.line.width, frame.measures) } }
    val offer = rememberOffer(state, book, frame, back)
    val scene = remember(ranks, page, flags, sparks, back) {
        if (ranks == null || book == null) null else StripScene(state, frame, page, book, ranks, flags, sparks, back, offer.takeIf { frame.roomy })
    }

    // The ground with the book on it, from where the dusk begins down to the foot of the window.
    Box(
        Modifier
            .offset(y = frame.mist.dp).fillMaxWidth().height((frame.height - frame.mist).dp)
            .graphicsLayer {
                translationY = (1f - state.arc.at) * frame.sinks.dp.toPx()
                alpha = soft(state.arc.at, 0f, 0.6f)
            }
    ) {
        Land(frame, page, scene, hands.sink)
        if (scene != null) {
            if (open) Chapters(scene, hands, Modifier.fillMaxSize())
            if (frame.roomy) WayBack(scene, offer, hands.goBack)
        }
        if (!open) Box(Modifier.fillMaxSize().clip(remember(frame) { under(frame, 0f) }).deaf())
    }
    // The bar on it, with the minutes.
    val top = minOf(frame.wordsTop, frame.barTop) - 24f
    Box(
        Modifier
            .offset(y = top.dp).fillMaxWidth().height((frame.height - top).dp)
            .graphicsLayer {
                translationY = (1f - state.bar.at) * frame.barSinks.dp.toPx()
                alpha = soft(state.bar.at, 0f, 0.6f)
            }
    ) {
        Minutes(scene, state, frame, left, speed, top, sizes.across(frame), offer, hands)
        Box(Modifier.offset(frame.barLeft.dp, (frame.barTop - top).dp).size((frame.barRight - frame.barLeft).dp, frame.barHigh.dp), contentAlignment = Alignment.Center) {
            StripBar(frame, buttons, sizes, tools, hands.press, hands.more)
        }
        if (!open) Box(Modifier.fillMaxSize().deaf())
    }
    if (scene != null) Plate(scene, speed)
}

/** Everything that is only seen; and nothing of the page behind it can be pressed through the ground. */
@Composable
private fun Land(frame: StripFrame, page: PageGround, scene: StripScene?, sink: () -> Unit) {
    val look = LocalLook.current
    val painter = rememberStripPainter()
    Box(Modifier.fillMaxSize().drawBehind {
        scale(density, Offset.Zero) {
            translate(0f, -frame.mist) { with(painter) { if (scene == null) paintLand(frame, look.now, page.low, null) else paint(scene, look.now, page.low) } }
        }
    })
    val push by rememberUpdatedState(sink)
    Box(Modifier.fillMaxSize().clip(remember(frame) { under(frame, 0f) }).pointerInput(Unit) {
        // It came from below, and goes there again when a finger pushes it down.
        awaitEachGesture {
            val down = awaitFirstDown()
            while (true) {
                val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                val way = change.position - down.position
                if (way.y > 28.dp.toPx() && way.y > 1.5f * abs(way.x)) {
                    push()
                    break
                }
                if (!change.pressed) break
            }
        }
    })
}

/** A press here does nothing, and does not go through to what lies behind it. */
internal fun Modifier.deaf(): Modifier = pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } }

/** The part of the window under a line that runs `over` the horizon, in the box that begins where the dusk does. */
private fun under(frame: StripFrame, over: Float, below: Float = 4000f) = GenericShape { size, _ ->
    val dp = size.width / frame.width
    fun x(step: Int) = frame.width * step / 24f
    fun y(step: Int) = frame.line.y(x(step) - frame.line.left) - frame.mist
    moveTo(0f, (y(0) - over) * dp)
    for (step in 1..24) lineTo(x(step) * dp, (y(step) - over) * dp)
    for (step in 24 downTo 0) lineTo(x(step) * dp, minOf((y(step) + below) * dp, size.height))
    close()
}

/** How far over the line and under it a finger still means the book. */
private const val OVER = 48f
private const val BELOW = 28f

/** The finger on the book. All that begins here belongs to it and neither turns nor scrolls the page. */
@Composable
private fun Chapters(scene: StripScene, hands: StripHands, modifier: Modifier) {
    val state = scene.state
    val frame = scene.frame
    val ticks = rememberTicks()
    val now by rememberUpdatedState(scene)
    val doing by rememberUpdatedState(hands)
    LaunchedEffect(state) {
        // One step of the finger, one tick. Inside of a chapter it goes on without one.
        var last: Triple<What, Int, Int>? = null
        snapshotFlow { now.aim()?.let { Triple(it.what, it.place.toInt(), it.mark) } }.collect { aim ->
            val before = last
            last = aim
            if (aim == null || before == null) return@collect
            val over = aim.first == What.Place || aim.first == What.Chapter
            val was = before.first == What.Place || before.first == What.Chapter
            if (over && was) { if (aim.second != before.second) ticks.light() } else if (aim != before) if (over) ticks.light() else ticks.firm()
        }
    }
    fun PointerInputScope.s(place: Offset) = place.x / density - now.frame.line.left
    fun PointerInputScope.up(place: Offset) = now.frame.let { it.line.y(s(place)) - it.mist - place.y / density }
    val shape = remember(frame) { under(frame, OVER, BELOW) }
    val chapter = scene.book.chapter(state.rest)
    Box(
        modifier
            .clip(shape)
            // At the edges the system would take the finger for the way back.
            .systemGestureExclusion { it: LayoutCoordinates ->
                val dp = it.size.width / frame.width
                Rect(0f, (frame.crest - frame.mist - 36f) * dp, it.size.width.toFloat(), (frame.line.low - frame.mist + BELOW) * dp)
            }
            .scrub(Finger(
                tap = {}, holds = { true },
                begin = { state.press(s(it), up(it), now.ranks) },
                move = { place, _ -> now.let { state.slide(s(place), up(place), it.ranks, it.back, it.flags.places) } },
                end = { lifted, _ ->
                    val aim = now.aim()
                    if (lifted && aim != null) {
                        ticks.firm()
                        when (aim.what) {
                            What.Here -> {}
                            What.Back -> doing.goBack()
                            // A flag leads exactly to its mark; the share of a long chapter is a little inexact.
                            else -> (now.flags.marks.getOrNull(aim.mark) ?: now.book.spot(aim.place)).let { (file, offset) -> doing.leap(file, offset) }
                        }
                        state.lift()
                    } else state.leave()
                },
            ))
            .semantics {
                contentDescription = t("app.reader.strip.spoken")
                stateDescription = listed(scene.book.title(chapter), t("ui.percent", "n" to wholePercent(scene.book.share(state.rest))))
                pieces(scene.book.count, chapter) { hands.leap(scene.book.spot(it.toFloat()).first, 0) }
            }
    )
}
