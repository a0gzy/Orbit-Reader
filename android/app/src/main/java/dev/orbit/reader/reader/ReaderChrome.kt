package dev.orbit.reader.reader

import android.app.Activity
import android.view.WindowManager
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.Footnote
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sheet
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.settings.brightnessText
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

/**
 * Brightness by a finger moving up or down along the left edge, as in
 * Moon+. The gesture is taken before the page sees it, so the page neither
 * turns nor scrolls; anything else passes through untouched.
 */
fun Modifier.brightnessEdge(
    enabled: () -> Boolean,
    current: () -> Float,
    change: (Float) -> Unit,
    finished: () -> Unit,
): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val edge = (size.width * 0.1f).coerceIn(36.dp.toPx(), 120.dp.toPx())
        if (!enabled() || down.position.x > edge) return@awaitEachGesture
        var active = false
        var start = 0f
        while (true) {
            val change1 = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
            if (!change1.pressed) {
                if (active) change1.consume()
                break
            }
            val moved = change1.position - down.position
            if (!active && moved.getDistance() > viewConfiguration.touchSlop) {
                if (abs(moved.y) < abs(moved.x) * 1.2f) return@awaitEachGesture
                active = true
                start = current()
            }
            if (active) {
                change1.consume()
                // The whole range over two thirds of the height; up is brighter.
                val span = 1f - Settings.MIN_BRIGHTNESS
                val value = start - moved.y / (size.height * 0.66f) * span
                change(value.coerceIn(Settings.MIN_BRIGHTNESS, 1f))
            }
        }
        if (active) finished()
    }
}

/** Puts the own brightness on the window while the reader is open. */
@Composable
fun WindowBrightness(activity: Activity?, own: Boolean, value: Float) {
    DisposableEffect(activity, own, value) {
        val window = activity?.window
        if (window != null) {
            val attributes = window.attributes
            attributes.screenBrightness = if (own) value.coerceIn(0.01f, 1f)
            else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
            window.attributes = attributes
        }
        onDispose {
            val left = activity?.window ?: return@onDispose
            val attributes = left.attributes
            attributes.screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
            left.attributes = attributes
        }
    }
}

/** The brightness the system has now, from 0 to 1, as the start of the own one. */
fun systemBrightness(activity: Activity?): Float {
    val resolver = activity?.contentResolver ?: return 0.5f
    return try {
        android.provider.Settings.System.getInt(resolver, android.provider.Settings.System.SCREEN_BRIGHTNESS) / 255f
    } catch (_: Exception) {
        0.5f
    }.coerceIn(0f, 1f)
}

/**
 * Layers over the whole reader that let touches through: darkening below
 * the lowest brightness, and the warm light without blue.
 */
@Composable
fun ScreenFilters(settings: Settings) {
    if (settings.brightnessOwn && settings.brightness < 0f) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = (-settings.brightness * 0.9f).coerceIn(0f, 0.6f)))
        )
    }
    if (settings.nightFilter) {
        // Amber takes the blue out; a little dimming keeps whites from glaring.
        val strength = settings.warmth
        Box(
            Modifier
                .fillMaxSize()
                .background(Color(0xFFFF8A00).copy(alpha = 0.12f + 0.33f * strength))
        )
        Box(
            Modifier
                .fillMaxSize()
                .background(Color(0xFF3A1A00).copy(alpha = 0.12f * strength))
        )
    }
}

/** Comes softly and goes softly; what was shown last stays while it goes. */
@Composable
internal fun <T : Any> Passing(value: T?, modifier: Modifier = Modifier, content: @Composable (T) -> Unit) {
    val still = LocalLook.current.still
    val there = remember { Animatable(0f) }
    var kept by remember { mutableStateOf(value) }
    SideEffect { if (value != null) kept = value }
    LaunchedEffect(value != null) {
        if (value != null) if (still) there.snapTo(1f) else there.animateTo(1f, tween(170, easing = Out))
        else {
            if (!still) there.animateTo(0f, tween(150, easing = Out)) else there.snapTo(0f)
            kept = null
        }
    }
    val shown = value ?: kept ?: return
    Box(modifier.graphicsLayer { alpha = there.value }) { content(shown) }
}

/** Something small that lies on the page for a moment. */
@Composable
internal fun Modifier.floating(shape: Shape, high: Dp = 10.dp): Modifier = this.shadow(if (LocalLook.current.goal.eink) 0.dp else high, shape).sheet(shape)

/** The brightness while it is being changed: a sun in its orbit, and a lamp that runs round it as far as it is bright. */
@Composable
fun BrightnessBadge(value: Float, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    Column(modifier.floating(RoundedCornerShape(24.dp)).padding(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Spacer(
            Modifier.size(84.dp).drawBehind {
                val c = look.now
                val r = size.width / 2 - 8.dp.toPx()
                val box = Offset(center.x - r, center.y - r)
                // Below nothing the page itself is darkened: the orbit goes on, to the other side.
                val share = value.coerceIn(Settings.MIN_BRIGHTNESS, 1f)
                drawCircle(c.faint(0.4f), r, style = Stroke(1.3f.dp.toPx()))
                drawArc(c.lamp, -90f, 360f * share, false, box, Size(r * 2, r * 2), style = Stroke(3.dp.toPx(), cap = StrokeCap.Round))
                val angle = 2 * PI * share
                val at = Offset(center.x + r * sin(angle).toFloat(), center.y - r * cos(angle).toFloat())
                if (!c.eink) drawCircle(c.lamp.copy(alpha = 0.25f), 9.dp.toPx(), at)
                drawCircle(c.lamp, 5.dp.toPx(), at)
                drawSign(if (share < 0f) Signs.MOON else Signs.SUN, c.title, center, 34.dp.toPx())
            }
        )
        Spacer(Modifier.height(6.dp))
        Words(brightnessText(value), figureLetters(24f), maxLines = 1, softWrap = false) { title }
        Words(if (value < 0f) t("app.reader.brightness.darker.under.number") else t("app.reader.brightness.under.number"), sayLetters(13f, FontWeight.Medium), maxLines = 1, softWrap = false) { quiet }
    }
}

/** A short message over the page, such as "Позиция сохранена". */
@Composable
fun ReaderNotice(text: String, modifier: Modifier = Modifier) = Box(
    modifier.widthIn(max = 520.dp).floating(RoundedCornerShape(22.dp)).padding(horizontal = 20.dp, vertical = 11.dp)
) { Words(text, sayLetters(15f, FontWeight.Medium), maxLines = 3) }

/**
 * The way back on the page itself, while the menu is not there: after a jump, and when a place from another device was opened. It lies
 * over the foot of the page and not over its text.
 */
@Composable
internal fun BackPill(words: String, why: String?, modifier: Modifier = Modifier, go: () -> Unit, forget: () -> Unit) {
    val shape = RoundedCornerShape(20.dp)
    Row(modifier.heightIn(min = 40.dp).floating(shape, 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.heightIn(min = 40.dp).clickable(role = Role.Button, onClick = go).padding(start = 15.dp, end = 8.dp, top = 5.dp, bottom = 5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Sign(Signs.RETURN, size = 19.dp) { lamp }
            Spacer(Modifier.width(9.dp))
            Column {
                if (why != null) Words(why, sayLetters(12.5f, FontWeight.Medium), maxLines = 1) { quiet }
                Words(words, sayLetters(15f), maxLines = 1, softWrap = false)
            }
        }
        Box(
            Modifier.size(44.dp, 40.dp).clip(CircleShape).clickable(role = Role.Button, onClick = forget).semantics { contentDescription = t("app.reader.back.stay.spoken") },
            contentAlignment = Alignment.Center
        ) { Sign(Signs.CROSS, size = 18.dp) }
    }
}

/** How the tools for chosen words stand: the air beside each word, the least width of one, and whether the cross is there. */
@Immutable
internal data class WordRow(val air: Float, val least: Float, val cross: Boolean) {
    fun wide(words: List<Float>): Float = words.fold(12f) { sum, word -> sum + maxOf(word + 2 * air, least) } + if (cross) 42f else 0f
}

private val WORD_ROWS = listOf(WordRow(9f, 64f, true), WordRow(6f, 52f, true), WordRow(7f, 48f, false), WordRow(3f, 48f, false))

/** Large letters on a small phone: the tools stand closer, and the cross goes first, because a press beside the words does the same. */
internal fun wordRow(words: List<Float>, room: Float): WordRow = WORD_ROWS.firstOrNull { it.wide(words) <= room } ?: WORD_ROWS.last()

/** What can be done with chosen words. */
@Composable
internal fun WordBar(modifier: Modifier = Modifier, mark: () -> Unit, copy: () -> Unit, find: () -> Unit, share: () -> Unit, close: () -> Unit) = BoxWithConstraints(modifier) {
    val shape = RoundedCornerShape(20.dp)
    val measurer = rememberTextMeasurer(4)
    val density = LocalDensity.current
    val names = listOf(t("app.reader.selection.mark.short"), t("app.reader.selection.copy.short"), t("app.reader.selection.find.short"), t("app.reader.selection.share.short"))
    val row = remember(maxWidth, density, measurer) {
        wordRow(names.map { with(density) { measurer.measure(it, sayLetters(12f), softWrap = false).size.width.toDp().value } }, maxWidth.value)
    }
    Row(Modifier.floating(shape, 14.dp).horizontalScroll(rememberScrollState()).padding(horizontal = 6.dp, vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
        WordTool(Signs.FLAG, names[0], row, action = mark)
        WordTool(Signs.COPY, names[1], row, action = copy)
        WordTool(Signs.SEARCH, names[2], row, action = find)
        WordTool(Signs.SEND, names[3], row, action = share)
        if (row.cross) Box(
            Modifier.size(42.dp, TOUCH).clip(RoundedCornerShape(16.dp)).clickable(role = Role.Button, onClick = close).semantics { contentDescription = t("app.reader.selection.close.spoken") },
            contentAlignment = Alignment.Center
        ) { Sign(Signs.CROSS, size = 19.dp) }
    }
}

@Composable
private fun WordTool(sign: String, word: String, row: WordRow, action: () -> Unit) = Column(
    Modifier.height(52.dp).widthIn(min = row.least.dp).clip(RoundedCornerShape(16.dp)).clickable(role = Role.Button, onClick = action).padding(horizontal = row.air.dp),
    verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally
) {
    Sign(sign, size = 21.dp) { soft }
    Spacer(Modifier.height(3.dp))
    Words(word, sayLetters(12f), maxLines = 1, softWrap = false)
}

/** A note beside its sign, and where that is seen in the window, in pixels; `scrolled`: as if its chapter began at the upper edge. */
internal class Noted(val note: Footnote, val sign: Rect, val scrolled: Boolean)

/** The words of a footnote: nobody has to leave the page for them. A long one is moved by a finger; `open` leads to its place in the book. */
@Composable
internal fun NoteCard(note: Footnote, modifier: Modifier = Modifier, open: () -> Unit) = BoxWithConstraints(modifier) {
    val scroll = rememberScrollState()
    val high = maxHeight
    Column(Modifier.widthIn(max = 440.dp).floating(RoundedCornerShape(20.dp), 14.dp).deaf()) {
        Column(Modifier.heightIn(max = high * 0.42f).softEnds(scroll).verticalScroll(scroll).padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 4.dp)) {
            for ((at, line) in note.words.split('\n').withIndex()) Words(line, titleLetters(17f).copy(lineBreak = LineBreak.Simple), Modifier.padding(top = if (at == 0) 0.dp else 7.dp))
        }
        PlainButton(t("app.reader.note.open.button"), Modifier.padding(start = 6.dp, bottom = 4.dp), action = open)
    }
}

/** Where a sign is seen in the window, in pixels; one that is scrolled as if its chapter began at the upper edge. */
internal fun seenAt(sign: Pressed, column: Int, wide: Float, left: Float, top: Float): Rect =
    Rect(sign.place.left + left + column * wide, sign.place.top + top, sign.place.right + left + column * wide, sign.place.bottom + top)

/** Where chosen words are seen in the window, in pixels; scrolled ones as if their chapter began at the upper edge. */
internal fun placeOf(chosen: TextSelection, left: Float, top: Float, gutter: Float): Rect {
    val bounds = android.graphics.RectF()
    val path = if (chosen.page < 0) chosen.chapter.selectionPathAbsolute(chosen.start, chosen.end) else chosen.chapter.selectionPath(chosen.page, chosen.start, chosen.end)
    path?.computeBounds(bounds, true)
    val x = left + chosen.column * (chosen.chapter.style.pageWidth + gutter)
    return Rect(bounds.left + x, bounds.top + top, bounds.right + x, bounds.bottom + top)
}

/** Lies over the chosen words, or under them where there is no room above: never on them, as long as they do not fill the page. */
internal fun Modifier.beside(words: () -> Rect): Modifier = layout { measurable, constraints ->
    val edge = 8.dp.roundToPx()
    val it = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0, maxWidth = constraints.maxWidth - edge * 2))
    layout(constraints.maxWidth, constraints.maxHeight) { it.place(besideWords(words(), it.width, it.height, constraints.maxWidth, constraints.maxHeight, 14.dp.roundToPx(), edge)) }
}

internal fun besideWords(words: Rect, wide: Int, high: Int, width: Int, height: Int, gap: Int, edge: Int): IntOffset {
    val x = (words.center.x - wide / 2f).toInt().coerceIn(edge, (width - wide - edge).coerceAtLeast(edge))
    val above = words.top.toInt() - gap - high
    val below = words.bottom.toInt() + gap
    val y = if (above >= edge) above else if (below + high <= height - edge) below else edge
    return IntOffset(x, y.coerceIn(edge, (height - high - edge).coerceAtLeast(edge)))
}

/** The text is on its way: a planet goes round. It is seen only when that takes longer than a moment. */
@Composable
internal fun Waiting(modifier: Modifier, line: Color, dot: Color) {
    val still = LocalLook.current.still
    var seen by remember { mutableFloatStateOf(0f) }
    var turn by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(still) {
        kotlinx.coroutines.delay(300)
        if (still) {
            seen = 1f
            return@LaunchedEffect
        }
        val start = withFrameNanos { it }
        while (true) withFrameNanos {
            seen = ((it - start) / 3e8f).coerceAtMost(1f)
            turn = (it - start) / 1.7e9f
        }
    }
    Spacer(
        modifier.size(56.dp).drawBehind {
            val r = size.width / 2 - 6.dp.toPx()
            drawCircle(line.copy(alpha = line.alpha * 0.45f * seen), r, style = Stroke(1.3f.dp.toPx()))
            val angle = 2 * PI * turn
            drawCircle(dot.copy(alpha = seen), 5.dp.toPx(), Offset(center.x + r * sin(angle).toFloat(), center.y - r * cos(angle).toFloat()))
        }
    )
}

/** A place in the book with its percent, in the question about a newer one: the lamp stands there, the ring here. */
@Composable
internal fun PlaceLine(where: String, percent: Float, section: String, far: Boolean) = Row(verticalAlignment = Alignment.Top) {
    val look = LocalLook.current
    Spacer(Modifier.padding(top = 3.dp).size(18.dp).drawBehind { drawPlace(look.now, center, 5.5f.dp.toPx(), far) })
    Column(Modifier.weight(1f).padding(start = 10.dp, end = 12.dp)) {
        Words(where, sayLetters(15.5f)) { if (far) text else quiet }
        if (section.isNotBlank()) Words(section, titleLetters(16.5f), maxLines = 3) { if (far) title else text }
    }
    Words(exactPercent(percent), figureLetters(24f), maxLines = 1, softWrap = false) { if (far) lamp else quiet }
}

/** Signs only the reader needs. */
internal object ReaderSigns {
    /** Letters, large and small. */
    const val LETTERS = "M3 18.5L8.2 5.5L13.4 18.5M4.8 14.2H11.6M21 11V18.5M21 14.8A2.7 3.7 0 1 0 15.6 14.8A2.7 3.7 0 1 0 21 14.8"
    /** A bar with buttons. */
    const val BAR = "M6.8 7.5H17.2A4.5 4.5 0 0 1 17.2 16.5H6.8A4.5 4.5 0 0 1 6.8 7.5M8 12V12.01M12 12V12.01M16 12V12.01"
    /** The other way round. */
    const val ORDER = "M8 19V5M4.5 8.5L8 5L11.5 8.5M16 5V19M12.5 15.5L16 19L19.5 15.5"
}
