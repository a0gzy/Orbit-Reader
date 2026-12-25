package dev.orbit.reader.settings

import android.graphics.Paint
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.ChapterContent
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Texture
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.between
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.reader.ChapterPages
import dev.orbit.reader.reader.PageStyle
import dev.orbit.reader.reader.Textures
import dev.orbit.reader.reader.luminanceValue
import dev.orbit.reader.reader.pageLook
import dev.orbit.reader.say.t
import java.time.LocalTime
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.withContext

// The living page beside the settings of the page. It is laid out by the same code as the page of the reader, with the text of the open book at the
// place where he is: whatever is changed is seen at once. On a phone it is as large as it will be; on a wide screen one whole page hangs there as a
// sheet. A press looks at the whole screen from afar, and back.

/** Which margin a finger is just changing: it is lit on the page. */
internal enum class Margin { Sides, Middle, Edges }

/** The text as it stands on the screen: both belong together, so that margins and lines change in the same moment. */
internal class Laid(val frame: PageFrame, val pages: ChapterPages, val title: String)

/** Lays the page out whenever something about it changes, beside the main thread; under a fast finger only the latest state counts. Without a frame it is not needed. */
@Composable
internal fun rememberLaid(settings: Settings, sample: Sample?, frame: PageFrame?): Laid? {
    val density = LocalDensity.current
    val names = remember(settings.replacements) { parseReplacements(settings.replacements) }
    val style = frame?.let {
        with(density) {
            PageStyle(
                it.wide.dp.roundToPx(), it.high.dp.roundToPx(), settings.fontSize.sp.toPx(), settings.lineSpacing, settings.justify, density.density, names,
                settings.font, settings.paragraphSpacing, settings.indent,
            )
        }
    }
    val wanted by rememberUpdatedState(Triple(frame, style, sample))
    var laid by remember { mutableStateOf<Laid?>(null) }
    LaunchedEffect(Unit) {
        snapshotFlow { wanted }.conflate().collect { (frame, style, sample) ->
            if (frame == null || style == null) laid = null
            else if (sample != null) laid = withContext(Dispatchers.Default) {
                // Without a title when it begins in the middle: a paragraph that happens to start with the same word is no heading.
                Laid(frame, ChapterPages.build(0, ChapterContent(if (sample.opens) sample.heading else "", sample.text, emptyList()), style, null), sample.title)
            }
        }
    }
    return laid
}

/** The paint of a page: its plain colour until its surface has been made beside the main thread. While `moves`, a finger runs through hundreds of colours, and none gets one. */
@Composable
internal fun rememberFill(texture: Texture, paper: Color, moves: Boolean = false): Paint {
    val argb = paper.toArgb()
    val plain = remember(argb) { Textures.paint(Texture.None, argb) }
    var made by remember(texture, argb) { mutableStateOf<Paint?>(null) }
    LaunchedEffect(texture, argb, moves) { if (texture != Texture.None && !moves && made == null) made = withContext(Dispatchers.Default) { Textures.paint(texture, argb) } }
    return made ?: plain
}

/** Colours of the page in this frame. Those of the program go over with it; all others stand still. */
private class Paper(val paper: Color, val ink: Color, val muted: Color, val fill: Paint?)

/** Whether a value is just being moved by a finger. */
@Composable
private fun moves(value: Any): Boolean {
    var last by remember { mutableStateOf(value) }
    LaunchedEffect(value) {
        delay(220)
        last = value
    }
    return last != value
}

/** The quiet words above and below a page: the chapter, the clock and the percent, as the reader writes them. */
private class Notes(val head: TextLayoutResult, val clock: TextLayoutResult, val percent: TextLayoutResult?)

/** The way through the book under them: what is read, and where the open chapter lies. `seen` 0 to 1. */
private class Way(val at: Float, val from: Float, val to: Float, val seen: () -> Float)

@Composable
private fun rememberNotes(laid: Laid?, percent: Float?, measurer: TextMeasurer, density: Density): Notes? = remember(laid?.title, laid?.frame?.wide, percent, density, measurer) {
    laid?.let {
        val letters = sayLetters(12.5f, FontWeight.Medium)
        val room = Constraints(maxWidth = with(density) { it.frame.wide.dp.roundToPx() }.coerceAtLeast(1))
        Notes(
            measurer.measure(it.title, letters, TextOverflow.Ellipsis, maxLines = 1, constraints = room),
            measurer.measure(LocalTime.now().let { now -> "${now.hour}:${now.minute.toString().padStart(2, '0')}" }, letters),
            percent?.let { share -> measurer.measure(percentTold(share), letters) },
        )
    }
}

/**
 * The page in its window. `sheet`: the size of a window in which one whole page hangs as a sheet; without it a piece of the page reaches from edge to
 * edge. `far` shows the whole screen instead, a press changes between both. `lies`: on a phone that is held upright, null as long as nobody could ask
 * for it, the screen as it is when the phone lies. `lit` is the margin under a finger, `percent` stands below the page.
 */
@Composable
internal fun LivingPage(
    settings: Settings, sample: Sample?, screen: DpSize, sheet: DpSize?, far: Boolean, lit: Margin?, modifier: Modifier = Modifier, lies: Boolean? = null, percent: Float? = null,
    turn: () -> Unit,
) {
    val look = LocalLook.current
    fun frame(width: Float, height: Float, roomy: Boolean) =
        pageFrame(width, height, settings.spread, settings.scrollMode, settings.margins, settings.gutter, settings.topBottom, roomy)
    val large = screen.width >= 600.dp
    val real = frame(screen.width.value, screen.height.value, large)
    val near = if (sheet == null) real else sheetFrame(real, sheet.width.value, sheet.height.value) { width, height -> frame(width, height, large) }
    val way = remember { Animatable(if (far) 1f else 0f) }
    val away by remember { derivedStateOf { way.value > 0f } }
    val laid = rememberLaid(settings, sample, near)
    // Where the sheet is narrower than the page, the whole screen has lines of its own.
    val other = rememberLaid(settings, sample, if (near != real && (far || away)) real else null)
    val whole = if (near == real) laid else other
    val lying = rememberLaid(settings, sample, if (lies != null) frame(screen.height.value, screen.width.value, screen.height >= 600.dp) else null)
    LaunchedEffect(far, whole != null) {
        if (far && whole == null) return@LaunchedEffect
        (if (far) 1f else 0f).let { if (look.still) way.snapTo(it) else way.animateTo(it, turning()) }
    }
    val turned = remember { Animatable(0f) }
    val lain = lies == true && lying != null
    LaunchedEffect(lain) { (if (lain) 1f else 0f).let { if (look.still) turned.snapTo(it) else turned.animateTo(it, turning()) } }

    val own = pageLook(settings)
    val follows = settings.readerTheme == ReaderTheme.App && !settings.eink
    val fill = rememberFill(own.texture, own.paper, moves(own.paper))
    // The text comes up softly when it has been read, and the light on a margin goes softly.
    val there = remember { Animatable(if (look.still) 1f else 0f) }
    LaunchedEffect(laid != null) { if (laid != null) there.animateTo(1f, answering()) }
    val glow = remember { Animatable(0f) }
    var last by remember { mutableStateOf(lit) }
    LaunchedEffect(lit) {
        if (lit != null) last = lit
        (if (lit != null) 1f else 0f).let { if (look.still) glow.snapTo(it) else glow.animateTo(it, answering()) }
    }
    val lined = remember { Animatable(if (settings.bookLine) 1f else 0f) }
    LaunchedEffect(settings.bookLine) { (if (settings.bookLine) 1f else 0f).let { if (look.still) lined.snapTo(it) else lined.animateTo(it, answering()) } }
    val line = remember(percent, sample?.from, sample?.to) { Way(percent ?: 0f, sample?.from ?: 0f, sample?.to ?: 0f) { lined.value } }
    val measurer = rememberTextMeasurer(12)
    val density = LocalDensity.current
    val notes = rememberNotes(laid, percent, measurer, density)
    val wholeNotes = rememberNotes(whole, percent, measurer, density)
    val lyingNotes = rememberNotes(lying, percent, measurer, density)
    val outline = remember { Path() }
    Spacer(
        modifier
            .fillMaxWidth()
            .then(if (sheet == null) Modifier.clipToBounds() else Modifier)
            .clickable(remember { MutableInteractionSource() }, null, onClickLabel = if (far) t("app.settings.page.near.spoken") else t("app.settings.page.far.spoken"), role = Role.Image, onClick = turn)
            .semantics { contentDescription = pageSpoken(settings.fontSize, settings.margins) }
            .drawBehind {
                val c = look.now
                val paper = if (follows) Paper(c.page, c.print, c.quiet, null) else Paper(own.paper, own.ink, own.muted, fill)
                val w = size.width / this.density
                val h = size.height / this.density
                if (sheet == null) drawRect(if (c.eink) c.room else c.floor)
                // The paper hangs there before anybody has read what stands on it.
                val first = laid
                val base = first?.frame ?: near
                val from = if (sheet == null) Sight.close(base, w, h) else Sight.sheet(base, w, h)
                val share = if (whole == null) 0f else way.value
                val end = if (share > 0f && whole != null) Sight.far(whole.frame, w, h, FAR_AIR) else from
                val same = whole === first
                val turnedTo = if (lying == null) 0f else turned.value
                // What is seen of the paper, on its way from one view to the next.
                val sight = if (same) from.towards(end, share) else from.placed(end, share)
                val shown = if (lying == null || turnedTo <= 0f) sight else sight.placed(Sight.far(lying.frame, w, h, FAR_AIR), turnedTo)
                val sheetRect = Rect(shown.x.dp.toPx(), shown.y.dp.toPx(), (shown.x + shown.wide).dp.toPx(), (shown.y + shown.high).dp.toPx())
                val round = between(if (sheet == null) 0f else SHEET_ROUND, FAR_ROUND, share).dp.toPx()
                outline.rewind()
                outline.addRoundRect(RoundRect(sheetRect, CornerRadius(round)))
                if (!c.eink && (sheet != null || share > 0f)) drawUnder(sheetRect, round, c, if (sheet == null) share else 1f)
                clipPath(outline) {
                    drawPaper(paper, sheetRect, shown.scale)
                    /** One of the pages that are laid out, as large as it has to be to fill the paper. */
                    fun page(one: Laid?, notes: Notes?, seen: Sight, alpha: Float, light: Float, across: Float) {
                        if (one == null || alpha <= 0f) return
                        val scale = sheetRect.width / this.density / (seen.right - seen.left)
                        val (x, y) = seen.left.dp.toPx() to seen.top.dp.toPx()
                        withTransform({
                            translate(sheetRect.left, sheetRect.top)
                            scale(scale, scale, Offset.Zero)
                            translate(-x, -y)
                        }) { drawPage(one, notes, line, paper, last, light, alpha * there.value, c, across) }
                    }
                    val upright = 1f - turnedTo
                    // A sheet shows one page of two: the way through the book goes over this one then, and over both when the whole screen is seen.
                    val both = if (sheet != null && base.columns == 2) share else 1f
                    if (same) page(first, notes, sight, ((upright - 0.4f) / 0.6f).coerceIn(0f, 1f), glow.value, both)
                    else {
                        // Two pages with other lines: one goes, then the other comes.
                        page(first, notes, from, (1f - share * 2.2f).coerceIn(0f, 1f) * upright, glow.value, both)
                        page(whole, wholeNotes, end, ((share - 0.45f) / 0.55f).coerceIn(0f, 1f) * upright, glow.value, 1f)
                    }
                    if (lying != null) page(lying, lyingNotes, Sight.far(lying.frame, w, h, FAR_AIR), ((turnedTo - 0.4f) / 0.6f).coerceIn(0f, 1f), glow.value, 1f)
                    if (sheet != null && base.columns == 2 && !c.eink) drawFold(sheetRect, c, 1f - share)
                    // Below the window the page goes on: it melts there instead of being cut. Nothing melts on e-ink, there the last line is a whole one.
                    val melt = if (sheet != null) 0f else 1f - maxOf(share, turnedTo)
                    if (melt > 0f && !c.eink) {
                        val low = size.height - 34.dp.toPx()
                        val fog = Brush.verticalGradient(listOf(paper.paper.copy(alpha = 0f), paper.paper.copy(alpha = melt)), low, size.height)
                        drawRect(fog, Offset(0f, low), Size(size.width, size.height - low))
                    }
                    if (melt == 1f && c.eink && first != null) {
                        val text = base.top.dp.toPx()
                        val cut = first.pages.let { it.yOf(it.offsetAtY((size.height - text - 6.dp.toPx()).coerceAtLeast(0f))) }
                        drawRect(paper.paper, Offset(0f, text + cut), Size(size.width, size.height))
                    }
                    // The warm light lies over everything that is seen of the page.
                    drawFilters(settings, sheetRect)
                }
                if (sheet == null && share <= 0f) return@drawBehind
                val edge = if (c.eink) c.text else c.quiet.copy(alpha = 0.24f * if (sheet == null) share else 1f)
                drawRoundRect(edge, sheetRect.topLeft, sheetRect.size, CornerRadius(round), style = Stroke(1.2.dp.toPx()))
            }
    )
}

/** Air around the whole screen when it is seen from afar, and how round its corners are; those of a sheet. */
private const val FAR_AIR = 12f
private const val FAR_ROUND = 12f
private const val SHEET_ROUND = 12f

/** The place of another page while one gives way to the other: only the paper goes over, both keep their own lines. */
private fun Sight.placed(to: Sight, share: Float): Sight {
    if (share <= 0f) return this
    fun mid(a: Float, b: Float) = a + (b - a) * share
    val wide = mid(wide, to.wide)
    return Sight(0f, 0f, wide, mid(high, to.high), mid(x, to.x), mid(y, to.y), 1f)
}

/** Something hangs there: a soft shadow under the paper. */
private fun DrawScope.drawUnder(paper: Rect, round: Float, c: Night, strength: Float) {
    val dp = 1.dp.toPx()
    for (step in 1..6) {
        val out = step * (if (c.dark) 3f else 3.4f) * dp
        // Lower than the paper: the light comes from above.
        val shade = Color.Black.copy(alpha = (if (c.dark) 0.075f else 0.012f) * strength)
        drawRoundRect(shade, Offset(paper.left - out * 0.8f, paper.top - out * 0.25f), Size(paper.width + out * 1.6f, paper.height + out * 1.5f), CornerRadius(round + out))
    }
}

private fun DrawScope.drawPaper(paper: Paper, at: Rect, scale: Float) {
    if (paper.fill == null) return drawRect(paper.paper, at.topLeft, at.size)
    drawIntoCanvas {
        val native = it.nativeCanvas
        native.save()
        native.translate(at.left, at.top)
        native.scale(scale, scale)
        native.drawRect(0f, 0f, at.width / scale, at.height / scale, paper.fill)
        native.restore()
    }
}

/** The screen of the reader with its text, in its own dp: whoever draws it has set scale and place. */
private fun DrawScope.drawPage(laid: Laid, notes: Notes?, line: Way, paper: Paper, margin: Margin?, light: Float, alpha: Float, c: Night, across: Float) {
    val frame = laid.frame
    drawMargins(frame, margin, light * alpha, c, paper.paper.luminanceValue() < 0.3f)
    drawIntoCanvas { canvas ->
        val ink = paper.ink.copy(alpha = alpha).toArgb()
        for (column in 0 until minOf(frame.columns, laid.pages.pageCount)) {
            canvas.nativeCanvas.save()
            canvas.nativeCanvas.translate(frame.left(column).dp.toPx(), frame.top.dp.toPx())
            laid.pages.draw(canvas.nativeCanvas, column, ink)
            canvas.nativeCanvas.restore()
        }
    }
    if (notes == null) return
    val muted = paper.muted.copy(alpha = alpha)
    drawText(notes.head, muted, Offset(frame.side.dp.toPx(), (frame.top - 30f).coerceAtLeast(2f).dp.toPx()))
    val low = (frame.height - (frame.foot - 30f).coerceAtLeast(2f)).dp.toPx() - notes.clock.size.height
    drawText(notes.clock, muted, Offset(frame.side.dp.toPx(), low))
    for (column in 0 until frame.columns) notes.percent?.let { drawText(it, muted, Offset((frame.left(column) + frame.wide).dp.toPx() - it.size.width, low)) }
    if (frame.lined) drawWay(frame, line, paper, alpha * line.seen(), c, across)
}

/** The same as BookLine of the reader: a thin line at the very foot, the open chapter on it, and a small lamp where one is. `across`: 0 over the first page, 1 over all. */
private fun DrawScope.drawWay(frame: PageFrame, way: Way, paper: Paper, alpha: Float, c: Night, across: Float) {
    if (alpha <= 0f) return
    val dp = 1.dp.toPx()
    val left = frame.side * dp
    val wide = between(frame.wide, frame.width - frame.side * 2, across) * dp
    val y = (frame.height - 5f) * dp
    drawLine(paper.muted, Offset(left, y), Offset(left + wide, y), dp, alpha = alpha * if (c.eink) 0.5f else 0.26f)
    val long = maxOf(wide * (way.to - way.from), 10 * dp)
    val from = left + (wide * (way.from + way.to) / 2 - long / 2).coerceIn(0f, wide - long)
    drawLine(paper.muted, Offset(from, y), Offset(from + long, y), 2 * dp, StrokeCap.Round, alpha = alpha * if (c.eink) 1f else 0.62f)
    val dot = Offset(left + (wide * way.at).coerceIn(2.5f * dp, wide - 2.5f * dp), y)
    drawCircle(paper.paper, 4 * dp, dot, alpha)
    drawCircle(if (!c.eink && contrast(c.lamp.toArgb(), paper.paper.toArgb()) >= 2.2f) c.lamp else paper.muted, 2.6f * dp, dot, alpha)
}

/** Beside the sheet lies its neighbour: towards the fold the paper goes down into the dark. */
private fun DrawScope.drawFold(paper: Rect, c: Night, strength: Float) {
    if (strength <= 0f) return
    val wide = 30.dp.toPx()
    val shade = Color.Black.copy(alpha = (if (c.dark) 0.34f else 0.13f) * strength)
    val down = Brush.horizontalGradient(0f to Color.Transparent, 0.55f to shade.copy(alpha = shade.alpha * 0.28f), 1f to shade, startX = paper.right - wide, endX = paper.right)
    drawRect(down, Offset(paper.right - wide, paper.top), Size(wide, paper.height))
}

/** The margin that is being changed, in the light of the lamp. */
private fun DrawScope.drawMargins(frame: PageFrame, which: Margin?, lit: Float, c: Night, dark: Boolean) {
    if (which == null || lit <= 0f) return
    // On a dark page it is the brown light of the sky, on a bright one a breath of the lamp.
    val colour = if (c.eink) c.text.copy(alpha = 0.25f) else if (dark) c.core.copy(alpha = 0.78f * lit) else c.lamp.copy(alpha = 0.24f * lit)
    val high = frame.height
    fun band(x: Float, y: Float, w: Float, h: Float) = drawRect(colour, Offset(x.dp.toPx(), y.dp.toPx()), Size(w.dp.toPx(), h.dp.toPx()))
    when (which) {
        Margin.Sides -> {
            band(0f, 0f, frame.side, high)
            band(frame.width - frame.side, 0f, frame.side, high)
        }
        Margin.Middle -> if (frame.columns == 2) band(frame.left(0) + frame.wide, 0f, frame.gutter, high)
        Margin.Edges -> {
            band(0f, 0f, frame.width, frame.top)
            band(0f, frame.height - frame.foot, frame.width, frame.foot)
        }
    }
}

/** What lies over the page while reading: the darkness below the lowest brightness, and the warm light. The same as ScreenFilters does. */
private fun DrawScope.drawFilters(settings: Settings, at: Rect) {
    fun over(colour: Color) = drawRect(colour, at.topLeft, at.size)
    if (settings.brightnessOwn && settings.brightness < 0f) over(Color.Black.copy(alpha = (-settings.brightness * 0.9f).coerceIn(0f, 0.6f)))
    if (settings.nightFilter) {
        over(Color(0xFFFF8A00).copy(alpha = 0.12f + 0.33f * settings.warmth))
        over(Color(0xFF3A1A00).copy(alpha = 0.12f * settings.warmth))
    }
}
