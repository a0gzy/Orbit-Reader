package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.library.Book
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.coverFilter
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.say.t
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/** How much of the circle the cover fills, corner to corner; a small one leaves more to the percent. */
internal fun coverPart(unit: Float): Float = if (unit < 0.8f) 0.79f else 0.835f

/**
 * The cover inside of its orbit: the way through the book runs round it, a lamp stands where the reader
 * is, short strokes outside are the chapters. Good without any counted day.
 */
@Composable
internal fun BookOrbit(
    title: String,
    coverPath: String?,
    /** Read so far, from 0 to 1. */
    percent: Float,
    /** Null when the text is not on this device: then there are no strokes. */
    map: BookMap?,
    size: Dp,
    modifier: Modifier = Modifier,
    /** Shared with [ChapterMap]: the chosen chapter lies on the orbit too, and a finger on the ring chooses one. */
    cursor: ChapterCursor? = null,
    /** What a tap on the cover does, and how it is called. */
    onCover: (() -> Unit)? = null, coverLabel: String = t("ui.read"),
    /** Whose cover it is: it gives the drawn one its colours, and a light one is turned down, or it would outshine its lamp. */
    book: Book = remember(title) { bareBook(title, title, "", "", "") },
) {
    val tones = rememberTones()
    val done = progress(percent)
    val finished = percent >= DONE
    val scale = remember(map) { map?.takeIf { it.chapters.isNotEmpty() }?.let { ChapterScale(it.words()) } }
    // By words, as the strokes are: the lamp stands exactly in its chapter.
    val share = if (finished) 1f else if (map != null && scale != null) scale.share(map.place) else percent.coerceIn(0f, 1f)
    val picture = rememberCover(coverPath, size * 0.48f)

    // Everything is drawn for a circle of 330 dp and grows and shrinks with it, but not without end.
    val unit = (size / 330.dp).coerceIn(0.68f, 1.3f)
    val ring = size / 2 - 21.dp * unit
    // The cover keeps its own proportions; its corners stay inside of the circle.
    val slope = picture.picture?.let { it.height.toFloat() / it.width }?.coerceIn(1.15f, 1.75f) ?: 1.5f
    val width = ring * (2 * coverPart(unit) / sqrt(1 + slope * slope))
    val cover = DpSize(width, width * slope)

    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(4)
    val label = remember(done, share, size, cover, finished, tones, density, measurer) {
        if (finished || share <= 0f) null else with(density) { percentLabel(measurer, t("ui.percent", "n" to done), tones.glow, share, size, ring, cover, unit) }
    }

    // The lamp runs along its orbit to the place of the reader when the page opens.
    val grown = remember { Animatable(if (tones.eink) 1f else 0f) }
    LaunchedEffect(Unit) { grown.animateTo(1f, arriving()) }

    val said = if (finished) t("app.charts.book.finished.spoken", "title" to title) else if (percent <= 0f) t("app.charts.book.unread.spoken", "title" to title)
    else t("app.charts.book.part.spoken", "title" to title, "percent" to t("ui.percent", "n" to done))
    Box(
        modifier
            .size(size)
            .semantics(mergeDescendants = true) { contentDescription = said }
            .then(if (cursor == null || cursor.scale.count < 2) Modifier else Modifier.choosesOnRing(cursor, share, ring, tones.eink)),
        contentAlignment = Alignment.Center
    ) {
        OrbitGround(scale, share, ring, unit, finished, tones)
        OrbitCover(picture, book, tones, Modifier.size(cover), onCover, coverLabel)
        Canvas(Modifier.fillMaxSize().graphicsLayer()) {
            val end = share * grown.value
            if (end > 0f) {
                // The light of the line on the air beside it.
                if (!tones.eink) {
                    drawRing(tones.glow.copy(alpha = 0.07f), ring.toPx(), 0f, end, 16.dp.toPx() * unit)
                    drawRing(tones.glow.copy(alpha = 0.1f), ring.toPx(), 0f, end, 9.dp.toPx() * unit)
                }
                drawRing(tones.glow, ring.toPx(), 0f, end, 4.dp.toPx() * unit)
            }
            val lamp = onCircle(center, ring.toPx(), end)
            if (finished && grown.value > 0.98f) drawFinish(lamp, 10.5f.dp.toPx() * unit, tones.glow, tones.inks)
            else drawLamp(lamp, 7.5f.dp.toPx() * unit, tones.glow, tones.inks)
            if (label != null) drawText(label.words, topLeft = center + label.corner, alpha = grown.value)
        }
        // The chapter that is asked about lies on the ring, as long as it is.
        if (cursor != null) Canvas(Modifier.fillMaxSize().graphicsLayer()) {
            val chapter = cursor.chosen ?: return@Canvas
            val from = cursor.scale.start(chapter)
            val to = cursor.scale.start(chapter + 1)
            drawRing(tones.ground, ring.toPx(), from, to, 7.dp.toPx() * unit + 5.dp.toPx())
            drawRing(tones.title, ring.toPx(), from, to, 7.dp.toPx() * unit)
        }
    }
}

/** The percent as it is drawn, and its upper left corner from the middle of the orbit. */
private class PercentLabel(val words: TextLayoutResult, val corner: Offset)

/** The percent beside its lamp, as large as it has room there. */
private fun Density.percentLabel(
    measurer: TextMeasurer, words: String, color: Color, share: Float, size: Dp, ring: Dp, cover: DpSize, unit: Float,
): PercentLabel? {
    val dp = 1.dp.toPx()
    // Large letters of the system may not push it out of its place between cover and orbit.
    val letters = min((36 * unit).sp.toPx(), (42 * unit).dp.toPx())
    fun write(part: Float) =
        measurer.measure(words, figureLetters(36f).copy(color = color, fontSize = (letters * part).toSp(), lineHeight = TextUnit.Unspecified), maxLines = 1, softWrap = false)
    val lamp = onCircle(Offset.Zero, ring.toPx(), share)
    val room = OrbitRoom(
        ring.toPx() - 4 * dp, ring.toPx() + 17 * dp * unit,
        cover.width.toPx() / 2 + 7 * dp, cover.height.toPx() / 2 + 4 * dp, size.toPx() / 2, size.toPx() / 2
    )
    val whole = write(1f)
    val spot = percentSpot(room, lamp.x, lamp.y, listOf(17 * dp * unit, 13 * dp * unit, 10 * dp * unit), whole.size.width.toFloat(), letters * FIGURE_HIGH, 1.5f * dp)
        ?: return null
    val text = if (spot.part == 1f) whole else write(spot.part)
    // The figures stand on their line, and what is above and below them in it does not count.
    return PercentLabel(text, Offset(spot.x - text.size.width / 2f, spot.y + letters * spot.part * FIGURE_HIGH / 2 - text.firstBaseline))
}

internal fun BookMap.words(): List<Int> = chapters.map { it.words.toInt() }

/** A point on a circle around `middle`; the angle is a share of the whole turn, from the top, clockwise. */
private fun onCircle(middle: Offset, radius: Float, share: Float): Offset {
    val angle = (share * 2 * PI - PI / 2).toFloat()
    return Offset(middle.x + radius * cos(angle), middle.y + radius * sin(angle))
}

private fun DrawScope.drawRing(color: Color, radius: Float, from: Float, to: Float, width: Float) = drawArc(
    color, from * 360 - 90, (to - from) * 360, false,
    Offset(center.x - radius, center.y - radius), Size(radius * 2, radius * 2), style = Stroke(width, cap = StrokeCap.Round)
)

/**
 * A finger on the ring chooses a chapter. A tap does it everywhere, and on the lamp it leads back to the
 * place of the reader. The lamp looks as if it could be taken, so it can, along the ring in every
 * direction; elsewhere the ring takes a finger as the dial of the day does. What is taken may then go
 * all the way round.
 */
@Composable
private fun Modifier.choosesOnRing(cursor: ChapterCursor, share: Float, ring: Dp, still: Boolean): Modifier {
    val scope = rememberCoroutineScope()
    val ticks = rememberTicks()
    // Where on the way through the book the finger was last.
    val last = remember { floatArrayOf(0f) }
    fun PointerInputScope.spot(touch: Offset) = touch - Offset(size.width / 2f, size.height / 2f)
    fun PointerInputScope.turn(touch: Offset) = spot(touch).let { ((atan2(it.y, it.x) / (2 * PI) + 1.25) % 1).toFloat() }
    fun PointerInputScope.onRing(touch: Offset) = abs(spot(touch).getDistance() - ring.toPx()) < 24.dp.toPx()
    fun PointerInputScope.onLamp(touch: Offset) = (spot(touch) - onCircle(Offset.Zero, ring.toPx(), share)).getDistance() < 24.dp.toPx()
    val along = onCircle(Offset.Zero, 1f, share + 0.25f)
    return scrub(
        Finger(
            tap = { touch ->
                if (onRing(touch)) {
                    ticks.firm()
                    cursor.glide(scope, if (onLamp(touch)) cursor.home else cursor.scale.chapter(cursor.scale.place(turn(touch))), still)
                }
            },
            begin = { last[0] = turn(it) },
            move = { touch, _ ->
                // The way begins and ends at the top: nobody slips from the last page to the first.
                val next = turn(touch).let { if (abs(it - last[0]) <= 0.5f) it else if (last[0] > 0.5f) 1f else 0f }
                last[0] = next
                if (cursor.follow(cursor.scale.place(next), still)) ticks.light()
            },
            end = { _, _ -> cursor.glide(scope, cursor.chapter, still) },
            rests = { onRing(it) },
            // The cover lies in the middle and has a tap of its own.
            follows = { from, way ->
                onRing(from) && (sideways(way.x, way.y) || onLamp(from) && abs(way.x * along.x + way.y * along.y) > way.getDistance() * 0.8f)
            },
        )
    )
}

/** What stands still: the light, the disc, the orbit itself and the chapters outside of it. */
@Composable
private fun OrbitGround(scale: ChapterScale?, share: Float, ring: Dp, unit: Float, finished: Boolean, tones: BookTones) {
    Spacer(Modifier.fillMaxSize().drawWithCache {
        val middle = Offset(size.width / 2, size.height / 2)
        val radius = ring.toPx()
        // The disc behind the cover, the moon of this night, and a little of its light on the air. That light ends inside of the
        // bounds: a page that scrolls would cut it off at its upper edge.
        val c = tones.inks.night
        val glow = c.glow.copy(alpha = if (tones.dark) 0.62f else 0.24f)
        val light = Brush.radialGradient(0f to glow, 0.82f to glow, 1f to glow.copy(alpha = 0f), center = middle, radius = middle.x)
        val disc = Brush.verticalGradient(listOf(c.moonTop, c.moonLow), middle.y - radius, middle.y + radius)
        val short = Path()
        val long = Path()
        if (scale != null && scale.count > 1) {
            val from = radius + 7.dp.toPx() * unit
            val (step, every) = chapterTicks(scale.count, (2 * PI * from).toFloat(), 11.dp.toPx())
            for (chapter in 0 until scale.count step step) {
                val at = scale.start(chapter)
                // The lamp needs its light around it; a finished book has it at the top.
                if (abs(at - share % 1f).let { minOf(it, 1 - it) } < 0.017f) continue
                val main = chapter % every == 0
                val a = onCircle(middle, from, at)
                val b = onCircle(middle, from + (if (main) 8.dp else 4.dp).toPx() * unit, at)
                (if (main) long else short).apply { moveTo(a.x, a.y); lineTo(b.x, b.y) }
            }
        }
        val thin = Stroke(1.dp.toPx())
        fun faint(color: Color, alpha: Float) = if (tones.eink) color else color.copy(alpha = alpha)
        onDrawBehind {
            if (!tones.eink) {
                drawCircle(light, middle.x, middle)
                drawCircle(disc, radius, middle)
            }
            drawCircle(faint(c.line, 0.45f), radius, middle, style = thin)
            // A whole way: all of its chapters are lit.
            drawPath(short, if (finished) tones.glow else faint(tones.quiet, 0.6f), style = thin)
            drawPath(long, if (finished) tones.glow else faint(tones.text, 0.8f), style = thin)
        }
    })
}

/** The picture of the book, or its drawn cover when it has none. */
@Composable
private fun OrbitCover(cover: Cover, book: Book, tones: BookTones, modifier: Modifier, open: (() -> Unit)?, label: String) {
    if (cover.picture == null && cover.expected) return
    val shape = RoundedCornerShape(3.dp)
    // Loaded a moment after the page, it comes up softly instead of jumping in.
    val shown = remember { Animatable(if (tones.eink) 1f else 0f) }
    LaunchedEffect(Unit) { shown.animateTo(1f, changing()) }
    val card = Modifier
        .graphicsLayer {
            alpha = shown.value
            scaleX = 0.95f + 0.05f * shown.value
            scaleY = scaleX
        }
        .then(modifier)
        .shadow(if (tones.eink) 0.dp else 18.dp, shape)
        .clip(shape)
        .then(
            if (open == null) Modifier
            else Modifier.clickable(onClickLabel = label, role = Role.Button, onClick = open).semantics { contentDescription = t("app.charts.book.cover.spoken", "title" to book.title) }
        )
        .background(tones.inks.night.floor)
        // A thin edge of light, or a black cover would sink into the night.
        .border(1.dp, if (tones.eink) tones.text else tones.text.copy(alpha = 0.2f), shape)
    val dim = if (tones.dark && !tones.eink) LocalTints.current.of(book.id).measure?.veil(true) ?: 1f else 1f
    if (cover.picture == null) DrawnCover(book, card)
    else Image(cover.picture, null, card, contentScale = ContentScale.Crop, alpha = dim, colorFilter = coverFilter(tones.eink))
}
