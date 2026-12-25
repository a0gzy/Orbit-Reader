package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.TapAction
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.reader.PageTurn
import dev.orbit.reader.reader.Screen
import dev.orbit.reader.reader.pageLook
import dev.orbit.reader.say.t
import kotlinx.coroutines.delay

// The screen of the reader as a small picture that can be touched: its left and right parts tell what a press there does and let it be
// chosen, and the pages turn as they will turn in the book whenever something about it was changed.

/** What the picture does by itself: it turns a page, or scrolls one, and stands still again. */
@Stable
internal class Turner {
    /** How far the page has gone, 0 to 1. */
    val way = Animatable(0f)
    /** The panes of glass over the text; they go away while a page turns, or nothing of it would be seen. */
    val glass = Animatable(1f)
    /** The first page that is seen. */
    var at by mutableIntStateOf(0)
    /** Asks for a movement: every new number is one. */
    var wish by mutableIntStateOf(0)
        private set
    var forward by mutableStateOf(true)
        private set

    fun turn(forward: Boolean = true) {
        this.forward = forward
        wish++
    }
}

/** As long as a turn takes in the book. */
internal fun turnMillis(style: TurnStyle, speed: Float): Int = (220 * (if (style == TurnStyle.Curl) 1.7f else 1f) / speed).toInt()

@Composable
internal fun ScreenPicture(settings: Settings, sample: Sample?, screen: DpSize, turner: Turner, wide: Dp, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val layers = LocalLayers.current
    val laid = rememberLaid(settings, sample, with(settings) { pageFrame(screen.width.value, screen.height.value, spread, scrollMode, margins, gutter, topBottom) })
    val page = pageLook(settings)
    val fill = rememberFill(page.texture, page.paper)
    val leaf = remember(fill) { PageTurn(fill) }
    LaunchedEffect(turner.wish) {
        val pages = laid?.pages ?: return@LaunchedEffect
        if (turner.wish == 0 || look.still) return@LaunchedEffect
        val step = laid.frame.columns
        turner.way.snapTo(0f)
        turner.glass.animateTo(0f, tween(130, easing = Out))
        if (settings.scrollMode) turner.way.animateTo(1f, tween(520, easing = FastOutSlowInEasing))
        else if (settings.effectiveTurn != TurnStyle.None) turner.way.animateTo(1f, tween(turnMillis(settings.turnStyle, settings.turnSpeed), easing = FastOutSlowInEasing))
        val next = turner.at + if (turner.forward) step else -step
        turner.at = if (next + step > pages.pageCount || next < 0) 0 else next
        turner.way.snapTo(0f)
        delay(180)
        turner.glass.animateTo(1f, tween(300, easing = Out))
    }
    // Another size of the letters makes other pages: from the first one on.
    LaunchedEffect(laid) { turner.at = 0 }

    val scale = wide / screen.width
    val high = screen.height * scale
    val round = if (screen.height > screen.width) 18.dp else 14.dp
    var asking by remember { mutableStateOf<Pair<Boolean, Rect>?>(null) }
    Box(modifier.size(wide, high)) {
        Spacer(
            Modifier.fillMaxSize().clip(RoundedCornerShape(round)).drawBehind {
                val pages = laid?.pages
                drawIntoCanvas { canvas ->
                    val native = canvas.nativeCanvas
                    val w = screen.width.toPx()
                    val h = screen.height.toPx()
                    native.save()
                    native.scale(size.width / w, size.height / h)
                    val ink = page.ink.toArgb()
                    if (pages == null) native.drawRect(0f, 0f, w, h, fill)
                    else {
                        val frame = laid.frame
                        val step = frame.columns
                        fun show(at: Int) = Screen(pages, at.mod(pages.pageCount), step)
                        fun paint(target: android.graphics.Canvas, shown: Screen, down: Float = 0f) {
                            for (column in 0 until step) {
                                target.save()
                                target.translate(frame.left(column).dp.toPx(), frame.top.dp.toPx() + down)
                                pages.draw(target, (shown.left + column).mod(pages.pageCount), ink)
                                target.restore()
                            }
                        }
                        val way = turner.way.value
                        if (settings.scrollMode) {
                            native.drawRect(0f, 0f, w, h, fill)
                            val far = frame.high.dp.toPx() + 14.dp.toPx()
                            val sign = if (turner.forward) -1f else 1f
                            paint(native, show(turner.at), sign * way * far)
                            if (way > 0f) paint(native, show(turner.at + if (turner.forward) step else -step), sign * (way - 1f) * far)
                        } else leaf.draw(
                            native, settings.effectiveTurn, way * w * if (turner.forward) -1f else 1f, w, h, h * 0.8f,
                            show(turner.at), show(turner.at + step), show(turner.at - step),
                        ) { target, shown -> paint(target, shown) }
                    }
                    native.restore()
                }
                // Beside the panes the words go under them softly; on e-ink, where nothing fades, only the lines of the page are shown between them.
                val glass = turner.glass.value
                if (glass <= 0f) return@drawBehind
                val pane = wide.toPx() * PANE
                if (look.now.eink) return@drawBehind drawLines(page.paper, pane, laid?.frame, size.width / screen.width.toPx())
                val fade = 30.dp.toPx().coerceAtMost((size.width - pane * 2) * 0.28f)
                val paper = page.paper.copy(alpha = glass)
                val none = page.paper.copy(alpha = 0f)
                drawRect(Brush.horizontalGradient(0f to paper, 0.35f to paper, 1f to none, startX = pane - fade * 0.5f, endX = pane + fade), Offset.Zero, Size(pane + fade, size.height))
                val right = size.width - pane
                val other = Brush.horizontalGradient(0f to none, 0.65f to paper, 1f to paper, startX = right - fade, endX = right + fade * 0.5f)
                drawRect(other, Offset(right - fade, 0f), Size(pane + fade, size.height))
            }
        )
        Box(Modifier.fillMaxSize().graphicsLayer { alpha = turner.glass.value }) {
            // The parts of the screen a finger can press, with what they do.
            Row(Modifier.fillMaxSize()) {
                Zone(settings.tapLeft, t("app.settings.tap.left.spoken", "action" to settings.tapLeft.label), wide * PANE) { asking = true to it }
                Spacer(
                    Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .clickable(remember { MutableInteractionSource() }, null, onClickLabel = t("app.settings.tap.middle.why.spoken")) { layers.say(t("app.settings.tap.middle.note")) }
                        .semantics { contentDescription = t("app.settings.tap.middle.spoken") }
                )
                Zone(settings.tapRight, t("app.settings.tap.right.spoken", "action" to settings.tapRight.label), wide * PANE) { asking = false to it }
            }
            val plate = Modifier.align(Alignment.Center).ground(RoundedCornerShape(16.dp), edge = true) { if (eink) room else shelf.copy(alpha = 0.96f) }
            Box(plate.padding(horizontal = 11.dp, vertical = 6.dp)) {
                Words(TapAction.Menu.label, sayLetters(zoneLetters(wide * PANE), FontWeight.Bold), maxLines = 1, softWrap = false) { quiet }
            }
            Corner(Signs.SUN, t("app.settings.tap.brightness.note"), Modifier.align(Alignment.TopStart))
            Corner(Signs.FLAG, t("app.settings.tap.bookmark.note"), Modifier.align(Alignment.TopEnd))
        }
        Edge(Modifier.fillMaxSize(), round)
    }
    asking?.let { (left, at) ->
        val now = if (left) settings.tapLeft else settings.tapRight
        Menu(at, { asking = null }, TapAction.entries.map { action ->
            Line(action.label, signOf(action), on = action == now) {
                if (left) settings.tapLeft = action else settings.tapRight = action
                if (action == TapAction.Forward || action == TapAction.Back) turner.turn(action == TapAction.Forward)
            }
        })
    }
}

/** So much of the screen belongs to each side. */
private const val PANE = 0.3f

/** The page on e-ink while the panes lie over it: its lines without letters, for so small letters are only grains there. */
private fun DrawScope.drawLines(paper: Color, pane: Float, frame: PageFrame?, scale: Float) {
    val from = pane + 9.dp.toPx()
    val to = size.width - from
    // Under the panes, too: they leave some air around them.
    drawRect(paper)
    if (frame == null) return
    val step = (30.dp.toPx() * scale).coerceAtLeast(9.dp.toPx())
    var y = frame.top.dp.toPx() * scale
    var line = 0
    while (y < size.height - frame.foot.dp.toPx() * scale) {
        // Every fifth line ends early, as the last one of a paragraph does.
        drawLine(Color.Black, Offset(from, y), Offset(if (line % 5 == 4) from + (to - from) * 0.55f else to, y), 1.dp.toPx())
        y += step
        line++
    }
}

internal fun signOf(action: TapAction): String = when (action) {
    TapAction.Back -> Signs.BEFORE
    TapAction.Forward -> Signs.AFTER
    TapAction.Menu -> Signs.LIST
    TapAction.Off -> Signs.CROSS
}

/** One side of the screen: a pane of glass over the text with the sign and the word of what a press does. `spoken` also tells which side it is. */
@Composable
private fun Zone(action: TapAction, spoken: String, wide: Dp, ask: (Rect) -> Unit) {
    val look = LocalLook.current
    var place by remember { mutableStateOf(Rect.Zero) }
    Box(
        Modifier
            .width(wide)
            .fillMaxHeight()
            .padding(5.dp)
            .onGloballyPositioned { place = it.boundsInWindow() }
            .clip(RoundedCornerShape(11.dp))
            .drawBehind {
                val c = look.now
                drawRect(if (c.eink) c.room else c.shelf)
                drawRoundRect(if (c.eink) c.text else c.lamp.copy(alpha = 0.55f), style = Stroke(1.2.dp.toPx()), cornerRadius = CornerRadius(11.dp.toPx()))
            }
            .clickable(role = Role.DropdownList, onClickLabel = t("app.settings.choose.spoken")) { ask(place) }
            .clearAndSetSemantics { contentDescription = spoken },
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Sign(signOf(action), size = 24.dp, line = 2.3f) { if (eink) text else lamp }
            Words(action.label, sayLetters(zoneLetters(wide), FontWeight.Bold), maxLines = 1, softWrap = false, align = TextAlign.Center)
        }
    }
}

/** The words belong to the picture and not to the letters of the system: the longest of them has air at both sides inside of its `pane`. */
@Composable
private fun zoneLetters(pane: Dp): Float {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(2)
    return remember(pane, density, measurer) {
        with(density) {
            val most = (15.dp * fontScale.coerceAtMost(1.2f)).toSp().value
            val longest = TapAction.entries.maxOf { measurer.measure(it.label, sayLetters(most, FontWeight.Bold), softWrap = false).size.width }
            most * ((pane - 20.dp).toPx() / longest).coerceAtMost(1f)
        }
    }
}

/** What else a finger does on the page, as a small sign at its place; a press tells it in words. */
@Composable
private fun Corner(sign: String, words: String, modifier: Modifier) {
    val layers = LocalLayers.current
    Box(
        modifier.size(44.dp).clip(CircleShape).clickable(role = Role.Button) { layers.say(words) }.semantics { contentDescription = words },
        contentAlignment = Alignment.Center
    ) { Sign(sign, size = 16.dp) { if (eink) text else soft } }
}

@Composable
private fun Edge(modifier: Modifier, round: Dp) {
    val look = LocalLook.current
    Spacer(modifier.drawBehind {
        val c = look.now
        drawRoundRect(if (c.eink) c.text else c.quiet.copy(alpha = 0.32f), Offset.Zero, Size(size.width, size.height), CornerRadius(round.toPx()), style = Stroke(1.2.dp.toPx()))
    })
}
