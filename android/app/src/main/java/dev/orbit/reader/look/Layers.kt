package dev.orbit.reader.look

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalContext
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.currentCompositionLocalContext
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.say.t
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

// Questions, menus, drawers and notes lie in the window of the app itself and not in windows of their own: the bars of the system stay
// hidden over a page, everything has one light and one kind of movement, and the bench can draw it.

/** One thing that lies over the page. */
@Stable
internal class Laid {
    var content by mutableStateOf<@Composable () -> Unit>({})
    var locals: CompositionLocalContext? = null
    /** It was taken away and is on its way out. */
    var leaving by mutableStateOf(false)
}

@Stable
class Layers internal constructor() {
    internal val laid = mutableStateListOf<Laid>()
    /** A question, a menu or a drawer lies over the page: whatever is done now is not meant for the page. */
    val open: Boolean get() = laid.isNotEmpty()
    /** What lies over everything, see [Above]. */
    internal var above by mutableStateOf<(@Composable () -> Unit)?>(null)
    /** The last word of the program, and when it was said: a running number. */
    internal var note by mutableStateOf<Pair<Int, String>?>(null)

    private var said = 0

    /** How high over the foot of the screen its words stand: where they cover the least of the page that is open. */
    var foot by mutableStateOf(FOOT)

    /** A few words at the foot of the screen for some seconds. */
    fun say(words: String) {
        note = ++said to words
    }

    /** What was said is out of date: it goes at once. */
    fun hush() {
        note = null
    }

    companion object {
        val FOOT = 84.dp
    }
}

val LocalLayers = staticCompositionLocalOf<Layers> { error("No layers: LayerHost is missing") }

/** The room in which everything lies: the page, and over it what was opened last. */
@Composable
fun LayerHost(content: @Composable () -> Unit) {
    val layers = remember { Layers() }
    CompositionLocalProvider(LocalLayers provides layers) {
        Box(Modifier.fillMaxSize()) {
            content()
            for (one in layers.laid.toList()) key(one) { one.locals?.let { CompositionLocalProvider(it) { Shown(one, layers) } } }
            Note(layers, Modifier.align(Alignment.BottomCenter))
            layers.above?.invoke()
        }
    }
}

/** Lays a filter of the light over everything, menus and questions too, as long as it is part of the page that calls it. It must not take touches. */
@Composable
fun Above(content: @Composable () -> Unit) {
    val layers = LocalLayers.current
    val now by rememberUpdatedState(content)
    DisposableEffect(layers) {
        val mine: @Composable () -> Unit = { now() }
        layers.above = mine
        onDispose { if (layers.above === mine) layers.above = null }
    }
}

/** How much of a layer is there: 0 on its way in or out, 1 at rest. Ask for it while drawing. */
internal val LocalPresence = staticCompositionLocalOf<() -> Float> { { 1f } }

@Composable
private fun Shown(one: Laid, layers: Layers) {
    val still = LocalLook.current.still
    val there = remember { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(one.leaving) {
        if (one.leaving) {
            if (!still) there.animateTo(0f, tween(170, easing = Out))
            layers.laid.remove(one)
        } else there.animateTo(1f, tween(260, easing = Out))
    }
    CompositionLocalProvider(LocalPresence provides { there.value }) { one.content() }
}

/** Lays `content` over the whole app for as long as it is part of the page that calls it. */
@Composable
fun Layer(content: @Composable () -> Unit) {
    val layers = LocalLayers.current
    val locals = currentCompositionLocalContext
    val one = remember { Laid() }
    SideEffect {
        one.locals = locals
        one.content = content
    }
    DisposableEffect(one) {
        layers.laid += one
        onDispose { one.leaving = true }
    }
}

/** Darkens the page behind a layer; a press on it closes the layer. */
@Composable
private fun Veil(strength: Float = 0.55f, close: () -> Unit) {
    val there = LocalPresence.current
    val look = LocalLook.current
    Box(
        Modifier
            .fillMaxSize()
            .graphicsLayer { alpha = there() }
            // On e-ink half a darkness is a grey smear: the edge of the layer is enough there.
            .background(Color.Black.copy(alpha = if (look.goal.eink) 0f else if (look.goal.dark) strength else strength * 0.6f))
            .clickable(remember { MutableInteractionSource() }, null, onClick = close)
            .semantics { contentDescription = t("app.charts.close.spoken") }
    )
}

/**
 * A question in the middle of the screen. `yes` is the lamp; without `no` there is only one answer. `more` stands before both, for a
 * third way.
 */
@Composable
fun Question(
    title: String, yes: String, act: () -> Unit, close: () -> Unit, no: String? = t("app.charts.cancel.button"), enabled: Boolean = true, wide: Dp = 460.dp,
    more: (@Composable () -> Unit)? = null, content: @Composable ColumnScope.() -> Unit,
) = Layer {
    val there = LocalPresence.current
    BackHandler(onBack = close)
    Veil(close = close)
    Box(Modifier.fillMaxSize().safeDrawingPadding().imePadding().padding(20.dp), contentAlignment = Alignment.Center) {
        Column(
            Modifier
                .graphicsLayer { alpha = there(); between(0.96f, 1f, there()).let { scaleX = it; scaleY = it } }
                .widthIn(max = wide)
                .fillMaxWidth()
                .shadow(if (LocalLook.current.goal.eink) 0.dp else 24.dp, RoundedCornerShape(24.dp))
                .sheet(RoundedCornerShape(24.dp))
                .solidBehind()
                .semantics { paneTitle = title }
                .padding(top = 22.dp, bottom = 14.dp)
        ) {
            Words(title, titleLetters(24f), Modifier.padding(horizontal = 24.dp).semantics { heading() }) { this.title }
            Spacer(Modifier.height(12.dp))
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp), content = content)
            Row(
                Modifier.fillMaxWidth().padding(start = 10.dp, end = 18.dp, top = 16.dp),
                horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically
            ) {
                more?.invoke()
                if (no != null) PlainButton(no, colour = { quiet }, action = close)
                Spacer(Modifier.width(4.dp))
                LampButton(yes, high = 46.dp, enabled = enabled, large = false, action = act)
            }
        }
    }
}

/** A press beside the words of a sheet does nothing, and does not go through it either. */
private fun Modifier.solidBehind(): Modifier = pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } }

/**
 * A drawer with settings or a list: from below on a phone, at the right side of a wide screen, where the page beside it stays in sight
 * and can be watched while something is changed (`veil` off).
 */
@Composable
fun Drawer(title: String?, close: () -> Unit, veil: Boolean = true, wide: Dp = 440.dp, aside: (@Composable () -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) = Layer {
    val there = LocalPresence.current
    BackHandler(onBack = close)
    Veil(if (veil) 0.5f else 0f, close)
    BoxWithConstraints(Modifier.fillMaxSize().imePadding()) {
        val side = maxWidth >= 700.dp
        val shape = if (side) RoundedCornerShape(topStart = 26.dp, bottomStart = 26.dp) else RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp)
        var pulled by remember { mutableFloatStateOf(0f) }
        var long by remember { mutableFloatStateOf(1f) }
        val scope = rememberCoroutineScope()
        val pull = rememberDraggableState { pulled = (pulled + it).coerceAtLeast(0f) }
        val follows = Modifier.draggable(pull, if (side) Orientation.Horizontal else Orientation.Vertical, onDragStopped = { speed ->
            scope.launch {
                if (pulled > long * 0.3f || speed > 1400f) {
                    close()
                    // Whoever has something to ask first keeps the drawer: then it goes back to its place.
                    delay(100)
                    if (there() < 0.9f) return@launch
                }
                Animatable(pulled).animateTo(0f, tween(200, easing = Out)) { pulled = value }
            }
        })
        Column(
            Modifier
                .align(if (side) Alignment.CenterEnd else Alignment.BottomCenter)
                .onSizeChanged { long = (if (side) it.width else it.height).toFloat().coerceAtLeast(1f) }
                .graphicsLayer {
                    val away = (1f - there()) * long + pulled
                    if (side) translationX = away else translationY = away
                }
                .then(if (side) Modifier.width(wide).fillMaxHeight() else Modifier.fillMaxWidth().heightIn(max = maxHeight * 0.9f))
                .shadow(if (LocalLook.current.goal.eink) 0.dp else 24.dp, shape)
                .sheet(shape)
                .solidBehind()
                .windowInsetsPadding(if (side) WindowInsets.safeDrawing.only(WindowInsetsSides.End + WindowInsetsSides.Vertical) else WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal))
        ) {
            Column(follows.fillMaxWidth()) {
                if (!side) Box(Modifier.fillMaxWidth().padding(top = 9.dp), contentAlignment = Alignment.Center) { Box(Modifier.size(38.dp, 4.dp).ground(RoundedCornerShape(2.dp)) { quiet.copy(alpha = if (eink) 1f else 0.45f) }) }
                if (title != null || aside != null || side) Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(start = 24.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Words(title.orEmpty(), titleLetters(22f, FontWeight.Normal), Modifier.weight(1f).semantics { heading() }, maxLines = 1) { this.title }
                    aside?.invoke()
                    RoundButton(Signs.CROSS, t("app.charts.close.spoken"), action = close)
                } else Spacer(Modifier.height(10.dp))
            }
            content()
        }
    }
}

/** A line of a menu; `on` marks the one that is chosen, `apart` draws a thin line above it. */
class Line(val words: String, val sign: String? = null, val on: Boolean = false, val apart: Boolean = false, val hint: String? = null, val wrong: Boolean = false, val action: () -> Unit)

/** Where more lies below than is seen its last lines fade. */
private fun Modifier.goesOn(scroll: ScrollState, look: Look): Modifier = drawWithContent {
    drawContent()
    if (!scroll.canScrollForward) return@drawWithContent
    val high = 34.dp.toPx()
    val ground = look.now.shelf
    drawRect(Brush.verticalGradient(listOf(ground.copy(alpha = 0f), ground), size.height - high, size.height), Offset(0f, size.height - high), Size(size.width, high))
}

/** A menu beside what was pressed: `at` is its place in the window. Every line closes the menu before it does its work. */
@Composable
fun Menu(at: Rect, close: () -> Unit, lines: List<Line>, head: (@Composable () -> Unit)? = null) = Layer {
    val there = LocalPresence.current
    BackHandler(onBack = close)
    // The menu keeps clear of what the system covers, so its own room begins further in than the window.
    val covered = WindowInsets.safeDrawing
    val direction = LocalLayoutDirection.current
    val scroll = rememberScrollState()
    val look = LocalLook.current
    Box(Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = close))
    Layout(
        content = {
            Column(
                Modifier
                    .graphicsLayer { alpha = there(); between(0.94f, 1f, there()).let { scaleX = it; scaleY = it } }
                    .widthIn(min = 200.dp, max = 320.dp)
                    .shadow(if (LocalLook.current.goal.eink) 0.dp else 16.dp, RoundedCornerShape(18.dp))
                    .sheet(RoundedCornerShape(18.dp))
                    .solidBehind()
                    .goesOn(scroll, look)
                    .verticalScroll(scroll)
                    .padding(vertical = 6.dp)
            ) {
                head?.invoke()
                for (line in lines) {
                    if (line.apart) Spacer(Modifier.padding(horizontal = 18.dp, vertical = 5.dp).fillMaxWidth().height(1.dp).ground(RoundedCornerShape(0.dp)) { quiet.copy(alpha = if (eink) 1f else 0.2f) })
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = TOUCH).clickable(role = Role.Button) { close(); line.action() }.padding(horizontal = 18.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (line.sign != null) {
                            Sign(line.sign, size = 21.dp) { if (line.wrong) wrong else if (line.on) lamp else quiet }
                            Spacer(Modifier.width(14.dp))
                        }
                        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
                            Words(line.words, sayLetters(16f)) { if (line.wrong) wrong else text }
                            if (line.hint != null) Words(line.hint, sayLetters(13f, FontWeight.Medium)) { quiet }
                        }
                        if (line.on) Sign(Signs.CHECK, Modifier.padding(start = 12.dp), size = 19.dp, line = 2.6f) { lamp }
                    }
                }
            }
        },
        Modifier.fillMaxSize().safeDrawingPadding()
    ) { measurables, constraints ->
        val gap = 6.dp.roundToPx()
        val edge = 10.dp.roundToPx()
        val pressed = at.translate(-covered.getLeft(this, direction).toFloat(), -covered.getTop(this).toFloat())
        val below = constraints.maxHeight - pressed.bottom.roundToInt() - gap - edge
        val above = pressed.top.roundToInt() - gap - edge
        val one = measurables.single().measure(constraints.copy(minWidth = 0, minHeight = 0, maxHeight = (constraints.maxHeight - edge * 2).coerceAtLeast(0)))
        // Below what was pressed, or above it; on a low screen, where it has room in neither place, beside it.
        val beside = one.height > below && one.height > above
        val y = when {
            one.height <= below -> pressed.bottom.roundToInt() + gap
            one.height <= above -> pressed.top.roundToInt() - gap - one.height
            else -> (constraints.maxHeight - one.height) / 2
        }
        val right = pressed.right.roundToInt() + gap
        val left = pressed.left.roundToInt() - gap - one.width
        val x = (if (beside && right + one.width <= constraints.maxWidth - edge) right else if (beside && left >= edge) left
        else if (pressed.center.x > constraints.maxWidth / 2f) pressed.right.roundToInt() - one.width else pressed.left.roundToInt())
            .coerceIn(edge, (constraints.maxWidth - one.width - edge).coerceAtLeast(edge))
        layout(constraints.maxWidth, constraints.maxHeight) { one.place(x, y.coerceIn(edge, (constraints.maxHeight - one.height - edge).coerceAtLeast(edge))) }
    }
}

/** The last word of the program. It goes by itself. */
@Composable
private fun Note(layers: Layers, modifier: Modifier) {
    val note = layers.note
    val still = LocalLook.current.still
    val there = remember { Animatable(0f) }
    // They are seen until they have faded.
    var words by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(note) {
        if (note != null) {
            words = note.second
            if (still) there.snapTo(1f) else there.animateTo(1f, answering())
            delay(1800L + note.second.length * 45L)
            layers.note = null
        } else {
            if (still) there.snapTo(0f) else there.animateTo(0f, answering())
            words = null
        }
    }
    val shown = words ?: return
    Box(
        modifier
            .safeDrawingPadding()
            .padding(horizontal = 24.dp).padding(bottom = layers.foot)
            .graphicsLayer { alpha = there.value; translationY = (1f - there.value) * 12.dp.toPx() }
            .shadow(if (LocalLook.current.goal.eink) 0.dp else 12.dp, RoundedCornerShape(24.dp))
            .sheet(RoundedCornerShape(24.dp)) { well }
            .padding(horizontal = 20.dp, vertical = 12.dp)
    ) { Words(shown, sayLetters(15.5f), maxLines = 4) }
}
