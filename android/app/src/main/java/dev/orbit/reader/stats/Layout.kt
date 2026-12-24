package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.rememberHalo
import kotlin.math.abs
import kotlinx.coroutines.launch

// How the page of the statistics is laid out, lit and turned; what stands on it is in StatsScreen.kt.

/** How the page is laid out for its width. */
internal enum class Room { Phone, Middle, Wide }

/** What the page has at hand: how it is laid out, its margin, and the largest square for a figure of a wide screen. */
internal class Space(
    val room: Room, val side: Dp, val width: Dp,
    /** What can be used of the height, and what the system covers below it. */
    val height: Dp, val foot: Dp,
) {
    /** A phone on its side is wide too, but low: a dial must be seen as a whole. */
    val figure: Dp = (height - 150.dp).coerceIn(220.dp, 620.dp)
    /** What a column that scrolls by itself shows at once: without the first line of the page and the air above and below. */
    val column: Dp = (height - PAGE_HEAD - PAGE_TOP - PAGE_FOOT).coerceAtLeast(0.dp)
    val wide: Boolean get() = room == Room.Wide
    /** Size of the one number a page is about; on a phone on its side it leaves the height to the chart. */
    val number: Int get() = if (height < 480.dp) 72 else if (room == Room.Phone) 92 else 118
}

/** Large text takes the room of a smaller screen. */
@Composable
internal fun roomFor(width: Dp): Room {
    val room = width / LocalDensity.current.fontScale.coerceAtLeast(1f)
    return when {
        room >= 900.dp -> Room.Wide
        room >= 600.dp -> Room.Middle
        else -> Room.Phone
    }
}

/** The margin of a page. */
internal fun sideOf(room: Room): Dp = if (room == Room.Phone) 16.dp else 28.dp

/** The widest a page gets on a large screen. */
internal val PAGE_WIDTH = 1320.dp

/** Between the parts of the page; between them there are no lines, only this. */
internal val PART_GAP = 34.dp

/** The first line of a page, and the air above and below what scrolls under it. */
internal val PAGE_HEAD = 66.dp
private val PAGE_TOP = 12.dp
private val PAGE_FOOT = 16.dp

/**
 * What the system covers at the edges of the window: its bars and the camera. Not the keyboard: that belongs to a drawer over the page, and the page
 * below it stays as it is.
 */
internal val pageInsets: WindowInsets @Composable get() = WindowInsets.systemBars.union(WindowInsets.displayCutout)

/** Keeps a page clear of every edge but the lower one: what scrolls runs on under the line of the system and ends above it, see [pageFoot]. */
@Composable
internal fun Modifier.clearOfBars(): Modifier = windowInsetsPadding(pageInsets.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))

/** So much the system covers at the foot of the window: that air has to be left at the end of what scrolls. */
@Composable
internal fun pageFoot(): Dp = pageInsets.asPaddingValues().calculateBottomPadding()

/** The ground of a page: the night that is on, with a little of its light from above. */
@Composable
internal fun Modifier.skyOf(): Modifier {
    val look = LocalLook.current
    val halo = rememberHalo()
    return drawBehind {
        val c = look.now
        drawRect(Brush.verticalGradient(listOf(c.skyTop, c.skyLow)))
        if (c.eink) return@drawBehind
        val far = (size.width * 0.86f).coerceIn(340.dp.toPx(), 720.dp.toPx())
        // It comes from above the page, but what stands there, the band of the example, has no part in it.
        clipRect { with(halo) { draw(Offset(size.width * 0.28f, -30.dp.toPx()), 0f, far, c.glow.copy(alpha = if (c.dark) 0.6f else 0.3f)) } }
    }
}

/** Wider than its place by this much on both sides. */
internal fun Modifier.bleed(by: Dp): Modifier = layout { measurable, constraints ->
    val extra = by.roundToPx()
    val width = constraints.maxWidth + extra * 2
    val placed = measurable.measure(constraints.copy(minWidth = width, maxWidth = width))
    layout(constraints.maxWidth, placed.height) { placed.place(-extra, 0) }
}

/** How far the page follows the finger, and from which side the next one comes in. */
internal class Turn(val move: (Int) -> (() -> Unit)?, val still: Boolean) {
    /** In pixels; read only while drawing, so nothing is composed anew during a swipe. */
    var shift by mutableFloatStateOf(0f)
    var came = 0

    /** Back to its place, when the finger did not go far enough. */
    suspend fun settle() = animate(shift, 0f, animationSpec = changing()) { value, _ -> shift = value }
}

@Composable
internal fun rememberTurn(state: StatsState, today: Int): Turn {
    val move by rememberUpdatedState(rememberMove(state, today))
    val still = LocalInks.current.eink
    return remember(still) { Turn({ move(it) }, still) }
}

/**
 * A swipe to the side turns to the neighbour period. Charts use up their sideways movements
 * themselves (see [scrub]), so it can only begin beside them; upward movements scroll.
 */
@Composable
internal fun Modifier.swipes(turn: Turn): Modifier {
    val scope = rememberCoroutineScope()
    return pointerInput(turn) {
        var way = 0f
        var before: (() -> Unit)? = null
        var after: (() -> Unit)? = null
        val most = 96.dp.toPx()
        detectHorizontalDragGestures(
            onDragStart = {
                way = 0f
                before = turn.move(-1)
                after = turn.move(1)
            },
            onDragCancel = { scope.launch { turn.settle() } },
            onDragEnd = {
                val step = if (way > 0) before else after
                if (step != null && abs(way) > 56.dp.toPx()) {
                    turn.came = if (way > 0) -1 else 1
                    step()
                } else scope.launch { turn.settle() }
            },
        ) { change, amount ->
            change.consume()
            way += amount
            // The page leans after the finger; where there is no neighbour it hardly moves.
            val loose = if ((if (way > 0) before else after) != null) 0.4f else 0.12f
            if (!turn.still) turn.shift = (way * loose).coerceIn(-most, most)
        }
    }
}

/** A new period comes in from its side and falls into place. */
@Composable
internal fun Entering(answer: Answer, turn: Turn, modifier: Modifier, content: @Composable () -> Unit) {
    // Made anew together with the page, or its first frame would stand there at once and then vanish.
    val entered = remember(answer.span, answer.date) { Animatable(if (turn.still) 1f else 0f) }
    val from = remember(entered) {
        turn.came.also {
            turn.came = 0
            turn.shift = 0f
        }
    }
    val far = with(LocalDensity.current) { 36.dp.toPx() }
    LaunchedEffect(entered) { entered.animateTo(1f, changing()) }
    Box(
        modifier.graphicsLayer {
            translationX = turn.shift + far * from * (1f - entered.value)
            alpha = entered.value
            // Without a second picture of the whole page: an old tablet feels it.
            compositingStrategy = CompositingStrategy.ModulateAlpha
        },
        contentAlignment = Alignment.TopCenter
    ) { content() }
}

/** One column, or two that scroll by themselves: the figure stays in sight while the rest moves. */
@Composable
internal fun Columns(
    space: Space, state: StatsState, swipe: Modifier, last: String?,
    /** On a wide screen the left column, otherwise the beginning of the page. */
    first: List<@Composable () -> Unit>, second: List<@Composable () -> Unit>, share: Float = 1.25f,
) {
    val end: @Composable () -> Unit = { Exchange(last) }
    val side = space.side
    if (space.wide) {
        Row(Modifier.widthIn(max = PAGE_WIDTH).fillMaxSize().then(swipe)) {
            Pane(state.side, PaddingValues(start = side, end = 22.dp, bottom = space.foot), Modifier.weight(share), first)
            Pane(state.scroll, PaddingValues(start = 22.dp, end = side, bottom = space.foot), Modifier.weight(1f), second + end)
        }
    } else {
        Box(Modifier.fillMaxSize().then(swipe), contentAlignment = Alignment.TopCenter) {
            // A tablet held upright: the figure over the whole width, the rest side by side.
            val beside: @Composable () -> Unit = { Parts(Modifier.fillMaxWidth(), second, last = true, columns = 2) }
            val all = first + (if (space.room == Room.Phone) second else listOf(beside)) + end
            // Under the row of periods the page begins a little lower than under a mere title.
            Pane(state.scroll, PaddingValues(start = side, end = side, top = 8.dp, bottom = space.foot), Modifier.fillMaxWidth(), all)
        }
    }
}

@Composable
private fun Pane(scroll: ScrollState, padding: PaddingValues, modifier: Modifier, parts: List<@Composable () -> Unit>) {
    Column(modifier.fillMaxHeight().verticalScroll(scroll).padding(padding).padding(top = PAGE_TOP, bottom = PAGE_FOOT)) {
        Parts(Modifier.fillMaxWidth(), parts, last = true)
    }
}

/**
 * Parts one under the other with the same air after each, or by turns in two `columns`; empty ones leave no gap and take
 * no turn. `last`: they are a part themselves, and the air after them is given there.
 */
@Composable
internal fun Parts(modifier: Modifier, parts: List<@Composable () -> Unit>, last: Boolean = false, columns: Int = 1) {
    Layout(content = { for (part in parts) Box { part() } }, modifier) { measurables, constraints ->
        val gap = PART_GAP.roundToPx()
        val aside = 36.dp.roundToPx()
        val width = if (columns == 1) constraints.maxWidth else (constraints.maxWidth - aside * (columns - 1)) / columns
        // Measured rather than asked: only the part itself knows whether it has something to say.
        val placed = measurables.map { it.measure(constraints.copy(minWidth = minOf(constraints.minWidth, width), maxWidth = width, minHeight = 0)) }
        val shown = placed.filter { it.height > 0 }.withIndex().groupBy({ it.index % columns }, { it.value })
        val height = shown.values.maxOfOrNull { column -> column.sumOf { it.height + gap } } ?: 0
        val wide = if (columns == 1) placed.maxOfOrNull { it.width } ?: constraints.minWidth else constraints.maxWidth
        layout(wide, height - if (last && height > 0) gap else 0) {
            for ((column, parts) in shown) parts.fold(0) { y, part ->
                part.place(column * (width + aside), y)
                y + part.height + gap
            }
        }
    }
}

@Composable
internal fun Parts(modifier: Modifier, vararg parts: @Composable () -> Unit, last: Boolean = false) = Parts(modifier, parts.toList(), last)

/** What shares a screen with the columns of the days: see [OnOneScreen]. */
internal class DaysParts(
    val figure: @Composable () -> Unit,
    /** The columns with the open day, not higher than the given room where they can help it. */
    val columns: @Composable (day: Int?, within: Dp) -> Unit,
    val ribbon: @Composable (day: Int?) -> Unit, val ribbonHigh: Dp,
    val panel: @Composable (day: Int?) -> Unit,
    /** As high as the panel when a day is open. */
    val panelRoom: @Composable () -> Unit,
    val sums: @Composable () -> Unit,
)

/**
 * The days on a lying tablet: the figure, the columns, the open day under them and the sums, all of it in this `room`. Everything but the columns is
 * as high as it is, and they take what is left. The room of an open day is kept for it, so they do not jump when it closes. `first` is the day that
 * opens by itself; where the columns would be lower than `least`, given for a width, none does: a panel that is cut by the edge of the screen looks
 * broken.
 */
@Composable
internal fun OnOneScreen(room: Dp, day: Int?, first: Int?, least: (Dp) -> Dp, parts: DaysParts) = SubcomposeLayout(Modifier.fillMaxWidth()) { constraints ->
    val wide = Constraints.fixedWidth(constraints.maxWidth)
    fun put(place: Int, content: @Composable () -> Unit): Placeable = subcompose(place) { Column { content() } }.first().measure(wide)
    val figure = put(0, parts.figure)
    val sums = put(1, parts.sums)
    val open = put(2, parts.panelRoom).height
    val left = room - parts.ribbonHigh - (figure.height + sums.height + open).toDp()
    val fits = left >= least(constraints.maxWidth.toDp())
    val shown = day ?: first.takeIf { fits }
    val all = listOf(figure, put(3) { parts.columns(shown, if (fits) left else left + open.toDp()) }, put(4) { parts.ribbon(shown) }, put(5) { parts.panel(shown) }, sums)
    layout(constraints.maxWidth, all.sumOf { it.height }) { all.fold(0) { y, part -> part.place(0, y); y + part.height } }
}

/** Two parts that belong to each other, closer than the others. */
@Composable
internal fun Together(first: @Composable () -> Unit, second: @Composable () -> Unit, gap: Dp = 20.dp) {
    Column {
        first()
        Spacer(Modifier.height(gap))
        second()
    }
}
