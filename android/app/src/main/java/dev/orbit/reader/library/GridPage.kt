package dev.orbit.reader.library

import android.graphics.Paint
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.Box as Stacked
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.overscroll
import androidx.compose.foundation.rememberOverscrollEffect
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.verticalScrollAxisRange
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Both
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.between
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.pulling
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

// All books at once. The ground of the sky rises over it, every book turns its cover to the front and flies from where it stands to its place in
// the grid, the open one comes down from its orbit. A press on a cover makes that book the light, a second one opens it.

/** So long the books take to change their places in the grid. */
private const val FLOW_MILLIS = 300

/** The grid of covers. Call it always, beside [Ground] and over it: `shown` opens and closes it (the setting `shelfGrid`), and it knows how to come and go. */
@Composable
fun CoverGrid(
    frame: Frame, shelf: Shelf, open: String?, hands: Hands, state: ShelfState, shown: Boolean, modifier: Modifier = Modifier,
    coming: Set<String> = emptySet(), why: Unseen = Unseen.Filters, name: ShelfName = wholeName(shelf), showAll: () -> Unit = {},
) {
    // Without any book there is nothing to lay out: then the sky says how books come here.
    val wanted = shown && !shelf.bare
    val begun = remember(state) { booleanArrayOf(false) }
    LaunchedEffect(state, wanted) {
        val quick = !begun[0] || shelf.bare
        begun[0] = true
        state.spreadOut(wanted, quick)
    }
    val there by remember(state) { derivedStateOf { state.spread > 0f } }
    if (wanted || there) Covers(frame, shelf, open, coming, hands, state, modifier, why, name, showAll)
}

@Composable
private fun Covers(
    frame: Frame, shelf: Shelf, open: String?, coming: Set<String>, hands: Hands, state: ShelfState, modifier: Modifier, why: Unseen, name: ShelfName, showAll: () -> Unit,
) {
    val look = LocalLook.current
    val density = LocalDensity.current
    val letters = density.fontScale
    val pens = rememberSpinePens()
    val tints = LocalTints.current
    val left = frame.edges.left + if (frame.scene == Scene.Phone) frame.side else maxOf(frame.side, 24f)
    val right = frame.width - frame.edges.right - if (frame.scene == Scene.Phone) frame.side else maxOf(frame.side, 24f)
    val top = frame.bar.bottom
    val bottom = if (frame.tools.height > 0f) frame.tools.top else frame.height - frame.edges.bottom
    val air = remember(letters, pens) { cardAir(letters, pens.letters.getValue(SpineFace.Serif).width) }
    val plan = remember(frame, shelf, air, name) { coversOf(shelf.groups, name.words, right - left, bottom - top, air) }
    val grid = remember { GridState(state.gridFrom) }
    val scope = rememberCoroutineScope()
    val ime = WindowInsets.ime
    LaunchedEffect(grid, density, frame) { grid.covered = { (ime.getBottom(density) / density.density - (frame.height - bottom)).coerceAtLeast(0f) } }
    LaunchedEffect(plan, bottom - top) { grid.lay(plan, bottom - top, open, look.still, scope) }
    val places = remember(grid, left, top) {
        GridPlaces(
            seat = { id -> grid.plan.find(id)?.let { grid.seat(it, left, top) } }, at = { grid.at }, toStart = { grid.go(0f, scope, look.still) },
            toBook = { id -> grid.plan.find(id)?.let { grid.go(it.y - (bottom - top - grid.plan.card * 1.5f) / 2, scope, look.still) } },
        )
    }
    DisposableEffect(state, places) {
        state.cards = places
        onDispose {
            if (state.cards === places) state.cards = null
            // Whoever comes back from another page finds it where it stood; opened anew it begins at the open book.
            state.gridFrom = if (state.spread >= 1f) grid.at else -1f
        }
    }
    val seen by remember(grid) { derivedStateOf { grid.seen() } }
    val rests by remember(state) { derivedStateOf { state.spread >= 1f } }
    val scroll = remember(grid) { ScrollableState { grid.by(it / density.density) * density.density } }
    val over = rememberOverscrollEffect()
    // Whoever throws the page finds the next covers read already: those of one more view above and below, the nearest first.
    val wide = (plan.card * density.density).roundToInt()
    LaunchedEffect(grid, wide, bottom - top, tints.known) {
        snapshotFlow { (grid.at / ((bottom - top) / 3f)).roundToInt() to grid.plan }.collectLatest { (_, now) ->
            val middle = grid.at + (bottom - top) / 2 - now.card * 0.75f
            for (cell in now.cells.filter { abs(it.y - middle) < (bottom - top) * 1.5f }.sortedBy { abs(it.y - middle) }) cell.book.coverPath?.let { SpineCovers.cover(it, wide) }
        }
    }

    Stacked(modifier.fillMaxSize()) {
        Stacked(
            Modifier
                .offset(0.dp, top.dp)
                .size(frame.width.dp, (bottom - top).dp)
                .clipToBounds()
                .scrollable(scroll, Orientation.Vertical, over, enabled = rests)
                .overscroll(over)
                .semantics {
                    contentDescription = t("app.library.tools.covers")
                    verticalScrollAxisRange = ScrollAxisRange({ grid.at }, { grid.most })
                    scrollBy { _, y ->
                        grid.go(grid.at + y / density.density, scope, look.still)
                        true
                    }
                }
        ) {
            Arcs(grid, left, state, pens, letters)
            for (cell in seen) key(cell.key) {
                val spine = state.scene?.spines?.get(cell.book.spineKey)
                if (spine != null) CoverCard(cell, cell.book.id == open, cell.book.id in coming, state.art(cell.book, spine, tints.of(cell.book.id), pens), grid, left, top, state, hands, letters)
            }
        }
        if (shelf.known && shelf.books.isEmpty() && !shelf.bare) NothingFits(why, 0f, top, frame.width, (bottom - top) * 0.8f, showAll)
        // On their way the books are drawn over everything: they come from the ground and from the sky.
        val flies by remember(state) { derivedStateOf { state.spread > 0f && state.spread < 1f } }
        if (flies) Canvas(Modifier.fillMaxSize()) {
            val c = look.now
            clipRect(bottom = bottom * density.density) {
                // The open one comes down from the sky, before all others.
                for (cell in grid.seen().sortedBy { it.book.id == open }) {
                    val art = state.volume(cell.book.id) ?: continue
                    val from = if (cell.book.id == open) frame.inTheSky() else state.onShelf(cell.key) ?: continue
                    drawVolume(art, turned(from, grid.seat(cell, left, top), state.spread), c, shadow = 0.7f * state.spread)
                }
            }
        }
        SoftEdges(frame, state, grid, top, bottom)
    }
}

/** What the grid remembers while it is open. */
internal class GridState(private val from: Float) {
    var plan by mutableStateOf(CoverPlan.Empty)
        private set
    /** How far the page is scrolled. */
    var at by mutableFloatStateOf(from.coerceAtLeast(0f))
        private set
    private var high by mutableFloatStateOf(0f)
    /** So much of the page lies under a keyboard. */
    var covered: () -> Float by mutableStateOf({ 0f })
    val most: Float get() = (plan.high - high + covered()).coerceAtLeast(0f)
    private var before: CoverPlan? = null
    private var flow by mutableFloatStateOf(1f)
    private var job: Job? = null

    fun lay(new: CoverPlan, high: Float, open: String?, still: Boolean, scope: CoroutineScope) {
        val first = plan.cells.isEmpty()
        val old = plan
        val moved = old.cells.size != new.cells.size || old.card != new.card || old.cells.indices.any { old.cells[it].key != new.cells[it].key }
        this.high = high
        plan = new
        if (first) {
            // The open book shall be seen.
            val cell = open?.let(new::find)
            if (from < 0f && cell != null && cell.y + new.card * 1.5f + 40f > high) at = cell.y - (high - new.card * 1.5f) / 2
        } else if (moved && !still) {
            before = old
            flow = 0f
            job?.cancel()
            job = scope.launch { animate(0f, 1f, animationSpec = tween(FLOW_MILLIS, easing = Both)) { value, _ -> flow = value } }
        }
        at = at.coerceIn(0f, most)
    }

    fun by(way: Float): Float {
        val next = (at - way).coerceIn(0f, most)
        return (at - next).also { at = next }
    }

    fun go(to: Float, scope: CoroutineScope, still: Boolean) {
        val goal = to.coerceIn(0f, most)
        if (still) at = goal else scope.launch { animate(at, goal, animationSpec = pulling()) { value, _ -> at = value.coerceIn(0f, most) } }
    }

    /** 1 when every cover lies where it belongs. */
    val settled: Float get() = flow

    /** Where a cover lies now, from the upper left corner of the view, and how much of it is there. */
    fun place(cell: CoverCell): Triple<Float, Float, Float> {
        val y = cell.y - at
        if (flow >= 1f) return Triple(cell.x, y, 1f)
        val old = before?.find(cell.key) ?: return Triple(cell.x, y, flow)
        return Triple(between(old.x, cell.x, flow), between(old.y - at, y, flow), 1f)
    }

    fun seat(cell: CoverCell, left: Float, top: Float): Seat {
        val (x, y) = place(cell)
        return Seat(left + x + plan.card / 2, top + y + plan.card * 0.75f, plan.card * 1.5f, 0f, plan.card)
    }

    fun seen(): List<CoverCell> {
        val from = at - plan.row - 30f
        val to = at + high + 60f
        return plan.cells.filter { cell -> cell.y > from && cell.y < to || flow < 1f && before?.find(cell.key)?.let { it.y > from && it.y < to } == true }
    }
}

/** What scrolls goes under the bars softly: a little of the ground lies over its edges. */
@Composable
private fun SoftEdges(frame: Frame, state: ShelfState, grid: GridState, top: Float, bottom: Float) {
    val look = LocalLook.current
    Canvas(Modifier.fillMaxSize()) {
        val c = look.now
        val there = ((state.spread - 0.6f) / 0.4f).coerceIn(0f, 1f)
        if (c.eink || there == 0f) return@Canvas
        // The ground of the sky has risen until its edge is out of sight, and it grows lighter from there down to the foot of the screen.
        val edge = if (frame.scene == Scene.Low) 0f else frame.horizon.rise + 30f
        fun ground(y: Float) = mix(c.landTop, c.landLow, (y + edge) / (frame.height + edge))
        val soft = 14f
        inDp {
            // Only where something goes on.
            val above = ground(top).copy(alpha = (grid.at / soft).coerceIn(0f, 1f) * there)
            if (above.alpha > 0f) drawRect(Brush.verticalGradient(listOf(above, above.copy(alpha = 0f)), top, top + soft), Offset(0f, top), Size(frame.width, soft))
            val below = ground(bottom).copy(alpha = ((grid.most - grid.at) / soft).coerceIn(0f, 1f) * there)
            val from = bottom - soft * 1.6f
            if (below.alpha > 0f) drawRect(Brush.verticalGradient(listOf(below.copy(alpha = 0f), below), from, bottom), Offset(0f, from), Size(frame.width, bottom - from + 1f))
        }
    }
}

/** A piece of a very flat arc from `from` to `to` that lies on `low` at both ends and `rise` higher in the middle: the height of it at a place. */
internal fun bowAt(x: Float, from: Float, to: Float, low: Float, rise: Float): Float {
    val half = (to - from) / 2
    if (half <= 0f) return low
    val away = (x - (from + to) / 2) / half
    return low - rise * (1f - away * away)
}

/** Over every group its name and an arc, on which the way through each of its books is lit. */
@Composable
private fun Arcs(grid: GridState, left: Float, state: ShelfState, pens: SpinePens, letters: Float) {
    val look = LocalLook.current
    val path = remember { Path() }
    Canvas(
        Modifier.fillMaxSize().graphicsLayer {
            // While books change their places the arcs are away, they come when everybody lies where he belongs.
            alpha = ((state.spread - 0.72f) / 0.28f).coerceIn(0f, 1f) * ((grid.settled * 4f) - 3f).coerceIn(0f, 1f)
        }
    ) {
        val c = look.now
        val plan = grid.plan
        val dp = density
        val narrow = pens.letters.getValue(SpineFace.Narrow)
        val scale = letters.coerceAtMost(1.2f)
        inDp {
            // Where the last name in a row ends.
            var row = -1f
            var ended = 0f
            for (run in plan.runs) {
                val first = plan.cells[run.first]
                val last = plan.cells[run.last]
                val top = first.y - grid.at
                if (top < 0f || top - 60f > size.height / dp) continue
                val from = left + first.x
                val to = left + last.x + plan.card
                val low = top - 9f
                val rise = if (run.first == run.last) 4f else minOf(9f, (to - from) * 0.03f)
                fun arc(a: Float, b: Float, colour: Color, line: Float) {
                    path.rewind()
                    path.moveTo(a, bowAt(a, from, to, low, rise))
                    var x = a
                    while (x < b) {
                        x = minOf(x + 6f, b)
                        path.lineTo(x, bowAt(x, from, to, low, rise))
                    }
                    drawPath(path, colour, style = Stroke(line, cap = StrokeCap.Round))
                }
                arc(from, to, c.faint(0.36f), 1.1f)
                for (at in run.first..run.last) {
                    val book = plan.cells[at].book
                    val a = left + plan.cells[at].x
                    if (book.way == Way.Finished) arc(a, a + plan.card, if (c.eink) c.text else c.soft.copy(alpha = 0.85f), 2.2f)
                    if (book.way == Way.Reading) {
                        val b = a + plan.card * book.percent.coerceIn(0.01f, 1f)
                        arc(a, b, c.lamp, 2.8f)
                        drawCircle(c.lamp, 3.8f, Offset(b, bowAt(b, from, to, low, rise)))
                    }
                }
                if (run.told) {
                    // Two short groups side by side: the name may go as far as the next one begins.
                    val next = plan.cells.getOrNull(run.last + 1)?.takeIf { it.y == first.y }
                    val most = if (next != null) left + next.x - 14f else size.width / dp - 12f
                    // One that begins at the right side may begin a little further left, after the name before it.
                    val long = pens.nameWidth(run.name, NAME_LETTERS * scale)
                    val begins = minOf(from, maxOf(most - long - 0.5f, if (row == first.y) ended + 14f else left)).coerceAtLeast(minOf(from, left))
                    val room = most - begins
                    val base = top - 26f
                    val name = if (starsIn(run.name) > 0) run.name else cutOff(run.name, room / (NAME_LETTERS * scale), narrow.width)
                    drawName(name, begins, base, NAME_LETTERS * scale, if (c.dark && !c.eink) c.name else c.text, pens)
                    val end = begins + pens.nameWidth(name, NAME_LETTERS * scale) + 10f
                    row = first.y
                    ended = end - 10f
                    val note = pens.smallLetters.width(run.note) * NOTE_LETTERS * scale
                    if (run.note.isNotEmpty() && end + note <= begins + room) {
                        drawUpright(run.note, end, base - 0.5f, NOTE_LETTERS * scale, c.quiet, pens.small, Paint.Align.LEFT)
                        ended = end + note
                    }
                }
            }
        }
    }
}
