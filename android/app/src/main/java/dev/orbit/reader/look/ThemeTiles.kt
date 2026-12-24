package dev.orbit.reader.look

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt
import kotlinx.coroutines.delay

// The lights of the program as small living pictures: the library of the reader, his open book in its orbit, a few of his books on the
// ground, once in every light. Whoever presses one sees the whole program go over to it, and the lamp of the picture runs its way once.

/**
 * What the pictures show besides the light: the open book, how far it is read, and the palettes of some books that stand on the shelf. As long as
 * it is not `known` which book that is, nothing is shown of one: it comes up softly.
 */
@Immutable
data class TileBook(val palette: Int, val cover: ImageBitmap?, val share: Float, val shelf: List<Int> = emptyList(), val known: Boolean = true)

/** All lights, `across` of them in a row. `tall` is the height of a picture for its width. */
@Composable
fun ThemeTiles(theme: Theme, dark: Boolean, book: TileBook, across: Int, modifier: Modifier = Modifier, tall: Float = 1.28f, choose: (LightChoice) -> Unit) {
    BoxWithConstraints(modifier) {
        // One height for all: reckoned from the width of each it would differ by a pixel, and so would the names below.
        val high = (maxWidth - GAP * (across - 1)) / across * tall
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            for ((line, row) in LightChoice.entries.chunked(across).withIndex()) Row(horizontalArrangement = Arrangement.spacedBy(GAP)) {
                for ((at, light) in row.withIndex()) ThemeTile(theme, dark, light, book, line * across + at, high, Modifier.weight(1f)) { choose(light) }
                repeat(across - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

private val GAP = 14.dp

@Composable
private fun ThemeTile(theme: Theme, dark: Boolean, light: LightChoice, book: TileBook, at: Int, high: Dp, modifier: Modifier, choose: () -> Unit) {
    val outer = LocalLook.current
    val chosen = theme.light == light
    val goal = remember(theme.black, dark, light, book.palette) { nightOf(theme.copy(light = light, eink = false), dark, book.palette) }
    // Every picture has a light of its own; by day and by night it goes over in the same movement as the program.
    val own = remember { Look(goal, outer.still) }
    own.still = outer.still
    LaunchedEffect(own, goal) { own.go(goal) }
    val way = remember { Animatable(if (outer.still) 1f else 0f) }
    val there = remember { Animatable(if (book.known) 1f else 0f) }
    LaunchedEffect(book.known) { if (book.known) { if (outer.still) there.snapTo(1f) else there.animateTo(1f, tween(420, at * 45, Out)) } }
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(chosen, book.known) {
        if (!book.known) return@LaunchedEffect
        // They light up one after the other when the page opens; later only the one that was pressed.
        if (!shown) delay(at * 55L)
        if (!outer.still && (!shown || chosen)) {
            way.snapTo(0f)
            way.animateTo(1f, tween(760, easing = Weighty))
        }
        shown = true
    }
    val ring = remember { Animatable(if (chosen) 1f else 0f) }
    LaunchedEffect(chosen) { if (outer.still) ring.snapTo(if (chosen) 1f else 0f) else ring.animateTo(if (chosen) 1f else 0f, answering()) }
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val shape = RoundedCornerShape(TILE_ROUND.dp)
    Column(
        modifier.clickable(source, null, role = Role.RadioButton, onClick = choose).semantics { selected = chosen },
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Spacer(
            Modifier
                .fillMaxWidth()
                .height(high)
                .graphicsLayer {
                    val scale = if (pressed && !outer.still) 0.97f else 1f
                    scaleX = scale
                    scaleY = scale
                }
                .drawBehind {
                    if (ring.value <= 0f) return@drawBehind
                    val gap = 3.5f.dp.toPx()
                    val line = 2.2.dp.toPx()
                    drawRoundRect(
                        outer.now.lamp.copy(alpha = ring.value), Offset(-gap, -gap), Size(size.width + gap * 2, size.height + gap * 2),
                        CornerRadius(TILE_ROUND.dp.toPx() + gap), style = Stroke(line)
                    )
                }
                .clip(shape)
                .drawWithCache {
                    val scene = TileScene(size, 1.dp.toPx())
                    onDrawBehind {
                        drawTile(scene, own.now, book, way.value, there.value, light == LightChoice.Book)
                        // Its own sky may be that of the page around it: a thin edge holds the picture together.
                        val edge = 1.dp.toPx()
                        val round = CornerRadius(TILE_ROUND.dp.toPx() - edge / 2)
                        drawRoundRect(own.now.quiet.copy(alpha = 0.2f), Offset(edge / 2, edge / 2), Size(size.width - edge, size.height - edge), round, style = Stroke(edge))
                    }
                }
        )
        Spacer(Modifier.height(9.dp))
        Words(light.label, sayLetters(15f), align = TextAlign.Center, maxLines = 2) { if (chosen) text else quiet }
    }
}

private const val TILE_ROUND = 16f

/** Where everything stands in a picture of this size. */
private class TileScene(val size: Size, val dp: Float) {
    /** The picture grows with its place, lines only a little. */
    val unit = size.width / (120f * dp)
    val line = dp * (0.7f + 0.3f * unit)
    val low = size.height * 0.79f
    val rise = size.width * 0.05f
    val r = min(size.width * 0.335f, low * 0.40f)
    val middle = Offset(size.width / 2, low * 0.475f)
    /** The ground with its bow. */
    val land = Path().apply {
        moveTo(0f, low + rise)
        val steps = 24
        for (step in 0..steps) lineTo(size.width * step / steps, horizon(size.width * step / steps))
        lineTo(size.width, size.height)
        lineTo(0f, size.height)
        close()
    }
    /** Light from the disc down to the foot of the picture: a wide beam and a narrow one in it. */
    val beams = listOf(0.62f to 0.13f, 0.3f to 0.15f).map { (part, light) ->
        val from = middle.y + r * 0.96f
        Path().apply {
            moveTo(middle.x - r * 0.5f * part, from)
            lineTo(middle.x + r * 0.5f * part, from)
            lineTo(middle.x + r * 1.7f * part, size.height)
            lineTo(middle.x - r * 1.7f * part, size.height)
            close()
        } to light
    }
    val edge = Path().apply {
        moveTo(0f, horizon(0f))
        val steps = 24
        for (step in 1..steps) lineTo(size.width * step / steps, horizon(size.width * step / steps))
    }
    fun horizon(x: Float): Float {
        val half = size.width / 2
        val radius = (half * half + rise * rise) / (2 * rise)
        val away = x - half
        return low + radius - sqrt(radius * radius - away * away)
    }
}

/** `falls`: this light comes from the book itself, so a beam of it falls onto the shelf. `there`: how far the books have come up. */
private fun DrawScope.drawTile(s: TileScene, c: Night, book: TileBook, way: Float, there: Float, falls: Boolean) {
    drawRect(Brush.verticalGradient(listOf(c.skyTop, c.skyLow), 0f, s.low))
    // The light in the air: strong beside the disc and gone at the edge of the picture. By day nothing glows.
    if (c.dark) {
        val glow = c.glow
        val far = s.r * 2.3f
        val stops = arrayOf(0f to glow.copy(alpha = 0.62f), 0.43f to glow.copy(alpha = 0.55f), 0.7f to glow.copy(alpha = 0.16f), 1f to glow.copy(alpha = 0f))
        drawCircle(Brush.radialGradient(*stops, center = s.middle, radius = far), far, s.middle)
    }
    drawCircle(Brush.verticalGradient(listOf(c.moonTop, c.moonLow), s.middle.y - s.r, s.middle.y + s.r), s.r, s.middle)
    drawCircle(c.line.copy(alpha = 0.55f), s.r, s.middle, style = Stroke(s.line * 0.9f))
    for (tick in 0 until 24) {
        val angle = (tick / 24f * 2 * PI).toFloat()
        val from = s.r + 3.4f * s.line
        val to = from + (if (tick % 6 == 0) 4.2f else 2.4f) * s.line
        drawLine(c.line.copy(alpha = 0.5f), around(s.middle, from, angle), around(s.middle, to, angle), s.line * 0.8f)
    }
    if (there > 0f) {
        val wide = s.r * 0.88f
        drawSmallCover(Offset(s.middle.x - wide / 2, s.middle.y - wide * 0.75f), wide, c, c, book.cover, s.line, there)
    }
    val share = book.share.coerceIn(0f, 1f) * way
    val box = Offset(s.middle.x - s.r, s.middle.y - s.r)
    val round = Size(s.r * 2, s.r * 2)
    if (share > 0f) {
        if (c.dark) drawArc(c.lamp.copy(alpha = 0.16f), -90f, share * 360, false, box, round, style = Stroke(s.line * 6.4f, cap = StrokeCap.Round))
        drawArc(c.lamp, -90f, share * 360, false, box, round, style = Stroke(s.line * 2.3f, cap = StrokeCap.Round))
    }
    val lamp = around(s.middle, s.r, (share * 2 * PI).toFloat())
    drawCircle(c.lamp.copy(alpha = 0.13f), s.line * 10.5f, lamp)
    drawCircle(c.lamp.copy(alpha = 0.24f), s.line * 6.8f, lamp)
    drawCircle(c.lamp, s.line * 3.6f, lamp)

    drawPath(s.land, Brush.verticalGradient(listOf(c.landTop, c.landLow), s.low, size.height))
    drawPath(s.edge, c.line.copy(alpha = 0.6f), style = Stroke(s.line * 0.8f))
    if (falls && c.dark) for ((wide, light) in s.beams) {
        drawPath(wide, Brush.verticalGradient(listOf(c.lamp.copy(alpha = light * way), c.lamp.copy(alpha = 0f)), s.middle.y + s.r, size.height))
    }
    if (there > 0f) drawShelf(s, c, book.shelf, there)
}

private fun around(middle: Offset, radius: Float, angle: Float) = Offset(middle.x + radius * sin(angle), middle.y - radius * cos(angle))

/**
 * A small cover, half as high again as it is wide, over its shadow; for a book without one a cloth in the colours of the book (`own`) with two lines
 * for its name. `c` is the light it hangs in, `there` how far it can be seen.
 */
internal fun DrawScope.drawSmallCover(at: Offset, wide: Float, c: Night, own: Night, cover: ImageBitmap?, line: Float, there: Float = 1f) {
    val high = wide * 1.5f
    if (!c.eink) for (step in 1..3) {
        // By night one sees only that there is something under it, by day a soft shadow.
        val out = line * (step - 1) * if (c.dark) 0.7f else 1.5f
        drawRoundRect(
            Color.Black.copy(alpha = (if (c.dark) 0.2f else 0.075f) * there),
            at + Offset(-out, line * 2f - out * 0.4f), Size(wide + out * 2, high + out * 1.4f), CornerRadius(line * 1.4f + out)
        )
    }
    if (cover == null) {
        drawRoundRect(Brush.verticalGradient(listOf(own.clothTop(0), own.clothFoot(0)), at.y, at.y + high), at, Size(wide, high), CornerRadius(line * 1.4f), alpha = there)
        drawLine(own.name.copy(alpha = 0.8f * there), at + Offset(wide * 0.2f, high * 0.72f), at + Offset(wide * 0.8f, high * 0.72f), line * 1.6f)
        drawLine(own.name.copy(alpha = 0.8f * there), at + Offset(wide * 0.2f, high * 0.82f), at + Offset(wide * 0.6f, high * 0.82f), line * 1.6f)
        return
    }
    clipRect(at.x, at.y, at.x + wide, at.y + high) {
        // As large as it has to be to fill its place, whatever its proportions.
        val scale = maxOf(wide / cover.width, high / cover.height)
        val size = IntSize((cover.width * scale).roundToInt(), (cover.height * scale).roundToInt())
        val corner = IntOffset((at.x + (wide - size.width) / 2f).roundToInt(), (at.y + (high - size.height) / 2f).roundToInt())
        drawImage(cover, dstOffset = corner, dstSize = size, alpha = there, filterQuality = FilterQuality.Medium)
    }
}

/** A few spines in their own colours: those stay what they are in every light. They grow out of the floor. */
private fun DrawScope.drawShelf(s: TileScene, c: Night, shelf: List<Int>, there: Float) {
    if (shelf.isEmpty()) return
    val floor = size.height - s.dp * 7.5f * s.unit
    val wide = s.dp * 7.2f * s.unit
    val gap = s.dp * 1.3f * s.unit
    val all = shelf.size * (wide + gap) - gap
    var x = (size.width - all) / 2
    for ((at, palette) in shelf.withIndex()) {
        val own = Night.ofBook(palette)
        val high = (floor - s.low) * floatArrayOf(0.82f, 0.94f, 0.74f, 0.88f, 0.7f, 0.9f)[at % 6] * there
        val box = Rect(x, floor - high, x + wide, floor)
        val (top, foot) = if (c.dark) own.clothTop(at % 2) to own.clothFoot(at % 2) else own.clothLit(at % 2) to own.clothTop(at % 2)
        drawRect(Brush.verticalGradient(listOf(top, foot), box.top, box.bottom), box.topLeft, box.size)
        drawRect(own.bar(0), box.topLeft, Size(wide, high * 0.2f))
        x += wide + gap
    }
}
