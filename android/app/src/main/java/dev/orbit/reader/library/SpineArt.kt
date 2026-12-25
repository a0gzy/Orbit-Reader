package dev.orbit.reader.library

import android.graphics.Bitmap
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.RectF
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.resolveAsTypeface
import dev.orbit.reader.look.Faces
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Tint
import dev.orbit.reader.look.between
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.soft
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.progress
import kotlin.math.roundToInt

// How a book on the shelf, in a hand or in the air is drawn: its spine with the strip of the cover, the cover beside it, the flap of its
// jacket, and the signs under the floor. Everything is drawn in dp counted from the upper left corner of the book.

/** The letters of the shelf as Android draws them: turned words of any size, without laying out a text for each of them. For the main thread. */
internal class SpinePens(val resolver: FontFamily.Resolver) {
    private fun pen(family: FontFamily, weight: FontWeight) = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        typeface = resolver.resolveAsTypeface(family, weight).value
    }
    val narrow = pen(Faces.narrow, FontWeight.Black).apply { fontFeatureSettings = "tnum" }
    val serif = pen(Faces.serif, FontWeight.Medium)
    val plain = pen(Faces.sans, FontWeight.ExtraBold)
    val small = pen(Faces.sans, FontWeight.SemiBold)
    val picture = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
    val greys = ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(0f) })
    /** Used again and again: the shelf is drawn by one thread. */
    val path = Path()
    val area = RectF()

    fun of(face: SpineFace): Paint = when (face) {
        SpineFace.Narrow -> narrow
        SpineFace.Serif -> serif
        SpineFace.Plain -> plain
    }

    /** Letters on cloth in the half-dark have to be strong. Those that are not get a line around them, so wide for letters of size 1. */
    fun stronger(face: SpineFace): Float = when (face) {
        SpineFace.Narrow -> 0f
        SpineFace.Serif -> 0.03f
        SpineFace.Plain -> 0.012f
    }

    private fun letters(pen: Paint): SpineLetters {
        val known = HashMap<String, Float>()
        fun <T> measured(what: (Paint) -> T): T {
            val before = pen.textSize
            pen.textSize = MEASURE
            return what(pen).also { pen.textSize = before }
        }
        fun seen(text: String) = android.graphics.Rect().also { box -> measured { it.getTextBounds(text, 0, text.length, box) } }
        return SpineLetters(seen("H").height() / MEASURE, { -seen(it).top / MEASURE }, { seen(it).bottom.coerceAtLeast(0) / MEASURE }) { text ->
            known.getOrPut(text) { measured { it.measureText(text) } / MEASURE }
        }
    }
    val letters: Map<SpineFace, SpineLetters> = SpineFace.entries.associateWith { letters(of(it)) }
    val smallLetters: SpineLetters = letters(small)

    private companion object { const val MEASURE = 200f }
}

/** Draws in dp instead of pixels. */
internal inline fun DrawScope.inDp(draw: DrawScope.() -> Unit) {
    val dp = density
    withTransform({ scale(dp, dp, Offset.Zero) }, draw)
}

/** Words that read from the bottom to the top, their baseline at `x`, their beginning at `y`. `stronger`: see [SpinePens.stronger]. */
internal fun DrawScope.drawTurned(text: String, x: Float, y: Float, size: Float, colour: Color, pen: Paint, stronger: Float = 0f) = drawIntoCanvas {
    val canvas = it.nativeCanvas
    pen.textSize = size
    pen.color = colour.toArgb()
    pen.textAlign = Paint.Align.LEFT
    if (stronger > 0f) {
        pen.style = Paint.Style.FILL_AND_STROKE
        pen.strokeWidth = size * stronger
        pen.strokeJoin = Paint.Join.ROUND
    }
    canvas.save()
    canvas.translate(x, y)
    canvas.rotate(-90f)
    canvas.drawText(text, 0f, 0f, pen)
    canvas.restore()
    pen.style = Paint.Style.FILL
}

internal fun DrawScope.drawUpright(text: String, x: Float, y: Float, size: Float, colour: Color, pen: Paint, align: Paint.Align = Paint.Align.CENTER) = drawIntoCanvas {
    pen.textSize = size
    pen.color = colour.toArgb()
    pen.textAlign = align
    it.nativeCanvas.drawText(text, x, y, pen)
}

/** Width of the name of a group; those of the ratings are drawn as stars. */
internal fun SpinePens.nameWidth(name: String, size: Float): Float = starsIn(name).let { if (it > 0) it * size * 0.86f else letters.getValue(SpineFace.Narrow).width(name) * size }

internal fun DrawScope.drawName(name: String, x: Float, base: Float, size: Float, colour: Color, pens: SpinePens) {
    val stars = starsIn(name)
    if (stars == 0) return drawUpright(name, x, base, size, colour, pens.narrow, Paint.Align.LEFT)
    for (at in 0 until stars) drawSign(Signs.STAR, colour, Offset(x + size * 0.86f * (at + 0.45f), base - size * 0.33f), size * 0.84f, 1.4f, filled = true)
}

/** A picture stretched over a place. */
internal fun DrawScope.drawPicture(picture: Bitmap, left: Float, top: Float, wide: Float, high: Float, alpha: Float, pens: SpinePens, greys: Boolean) = drawIntoCanvas {
    pens.area.set(left, top, left + wide, top + high)
    pens.picture.alpha = (alpha * 255).toInt().coerceIn(0, 255)
    pens.picture.colorFilter = if (greys) pens.greys else null
    it.nativeCanvas.drawBitmap(picture, null, pens.area, pens.picture)
}

/** Something that comes or goes as a whole, not every line of it on its own. */
internal inline fun DrawScope.fading(alpha: Float, wide: Float, high: Float, draw: DrawScope.() -> Unit) {
    if (alpha >= 1f) return draw()
    if (alpha <= 0.004f) return
    val canvas = drawContext.canvas.nativeCanvas
    canvas.saveLayerAlpha(-2f, -2f, wide + 2f, high + 2f, (alpha * 255).toInt())
    draw()
    canvas.restore()
}

/** How much of its cover a book shows on its spine in the half-dark, in the light, and when it is only in Dropbox. */
private const val DIM = 0.52f
private const val LIT = 0.86f
private const val GHOST = 0.34f

/** Everything that is needed to draw one book. The pictures come later: until then there is only cloth. */
@Stable
internal class SpineArt(val book: Book, val spine: Spine, val tint: Tint, val pens: SpinePens) {
    var strip by mutableStateOf<Bitmap?>(null)
    var cover by mutableStateOf<Bitmap?>(null)
    /** How much is seen of a picture that came later than its book: it comes up softly, 0 to 1. */
    var stripLight by mutableFloatStateOf(1f)
        private set
    var coverLight by mutableFloatStateOf(1f)
        private set
    /** How many places on the screen show it. The pictures of a book that nobody sees are let go; the latest are still in [SpineCovers]. */
    var uses = 0
    val own: Night = tint.night
    val ghost: Boolean get() = book.way == Way.Cloud
    /** Without a picture the program draws one: two fields in the colours of the book. */
    val plain: Boolean = book.coverPath == null
    /** A second colour in the title only on the book that is lit: it shows which one that is. */
    val last: Color = if (contrast(own.lamp.toArgb(), own.clothLit(tint.tone).toArgb()) >= 4.5f) own.lamp else own.text
    /** How much of its cover is seen at night on the shelf, and when it hangs in the sky: a light one is a lamp of its own. */
    val veil: Float = tint.measure?.veil(open = false) ?: 1f
    val openVeil: Float = tint.measure?.veil(open = true) ?: 1f

    private fun wide(scale: Float) = (spine.wide * scale).roundToInt()
    private fun high(scale: Float) = (spine.strip * scale).roundToInt()

    /** What was cut before is there with the very first picture of the book. `scale`: pixels a dp. Asked while composing, but nothing is composed anew for it. */
    fun recallStrip(scale: Float) = Snapshot.withoutReadObservation {
        if (strip == null) strip = SpineCovers.knownStrip(book.coverPath, wide(scale), high(scale))
    }
    fun recallCover(wide: Int) = Snapshot.withoutReadObservation {
        if (cover == null) cover = SpineCovers.knownCover(book.coverPath, wide)
    }

    /** Gets the pieces ready for later, without showing them. */
    suspend fun prepareStrip(scale: Float) {
        if (strip == null) book.coverPath?.let { SpineCovers.strip(it, tint.measure, wide(scale), high(scale)) }
    }

    /** The piece of its cover for the spine; a book without a picture has none. */
    suspend fun bringStrip(scale: Float, still: Boolean) {
        if (strip != null) return
        strip = book.coverPath?.let { SpineCovers.strip(it, tint.measure, wide(scale), high(scale)) } ?: return
        comesUp(still) { stripLight = it }
    }

    /** The whole cover, so many pixels wide. */
    suspend fun bringCover(wide: Int, still: Boolean) {
        if (cover != null) return
        cover = book.coverPath?.let { SpineCovers.cover(it, wide) } ?: return
        comesUp(still) { coverLight = it }
    }

    private suspend fun comesUp(still: Boolean, light: (Float) -> Unit) {
        if (still) return light(1f)
        try {
            animate(0f, 1f, animationSpec = tween(COMES_MILLIS)) { value, _ -> light(value) }
        } finally {
            light(1f)
        }
    }
}

/** So long a picture takes to come up that was read too late. */
private const val COMES_MILLIS = 130

/**
 * The spine of a book over a place of its own size. `glow`: 0 in the half-dark of the shelf, 1 in full light. `near`: how near it stands
 * to the lamp, whose light lies on its edges; `right`: the lamp hangs at its right side. `c` is the light of the program.
 */
internal fun DrawScope.drawSpine(art: SpineArt, glow: Float, near: Float, right: Boolean, c: Night) {
    val spine = art.spine
    val (w, h) = spine.wide to spine.high
    if (c.eink) return drawPaperSpine(art, c)
    if (art.ghost) return drawGhost(art, glow, c)
    val own = art.own
    val lit = if (c.dark) glow else 1f
    val full = own.clothLit(art.tint.tone)
    val top = mix(own.clothTop(art.tint.tone), full, lit)
    val foot = mix(own.clothFoot(art.tint.tone), if (c.dark) full else mix(full, own.clothTop(art.tint.tone), 0.8f), lit)
    drawRect(Brush.verticalGradient(0f to top, spine.strip / h to top, 1f to foot, endY = h), Offset.Zero, Size(w, h))
    val seen = if (c.dark) between(DIM, LIT, lit) * art.veil else 1f
    val strip = art.strip
    if (strip != null) drawPicture(strip, 0f, 0f, w, spine.strip, seen * art.stripLight, art.pens, greys = false)
    else if (art.plain) drawPlainStrip(art, seen, c)
    // The cloth lies over the lower edge of the picture; along the slant runs a bright line that parts the two.
    val path = art.pens.path
    path.rewind()
    path.moveTo(0f, spine.left)
    path.lineTo(w, spine.right)
    path.lineTo(w, spine.strip + 0.6f)
    path.lineTo(0f, spine.strip + 0.6f)
    path.close()
    drawPath(path, top)
    path.rewind()
    path.moveTo(0f, spine.left)
    path.lineTo(w, spine.right)
    path.lineTo(w, spine.right + SPINE_FOIL)
    path.lineTo(0f, spine.left + SPINE_FOIL)
    path.close()
    val rim = if (c.dark) c.rim else own.rim
    drawPath(path, rim, alpha = between(0.35f + 0.4f * near, 0.92f, glow))
    if (c.dark) {
        // The lamp hangs over the middle of the ground: it touches the upper edge of a book and the side that looks to it.
        val edge = between(0.16f + 0.5f * near, 0.95f, glow)
        val side = if (right) w - 1.5f else 0f
        drawRect(Brush.verticalGradient(listOf(rim.copy(alpha = edge), rim.copy(alpha = edge * 0.15f)), endY = h), Offset(side, 0f), Size(1.5f, h))
        drawRect(rim, Offset.Zero, Size(w, 1.2f), alpha = edge)
    } else {
        // By day a book is a thing with a round back: a little lighter where the light comes from, a little darker at the other side.
        val round = Brush.horizontalGradient(0f to Color.White.copy(alpha = 0.16f), 0.18f to Color.Transparent, 0.75f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.2f), endX = w)
        drawRect(round, Offset.Zero, Size(w, h))
    }
    val words = mix(own.name, own.text, lit)
    val pen = art.pens.of(spine.face)
    spine.lines.forEachIndexed { at, line ->
        val second = at > 0 && at == spine.lines.lastIndex
        drawTurned(line.text, line.x, spine.foot, spine.size, if (second && c.dark) mix(own.name, art.last, glow) else words, pen, art.pens.stronger(spine.face))
    }
    if (spine.number.isNotEmpty()) drawUpright(spine.number, w / 2, spine.numberFoot, spine.numberSize, words, art.pens.narrow)
}

private fun DrawScope.dashes(line: Float) = Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(5f, 4f)))

/** A book that lies only in Dropbox is the outline of one, with a sign that it can be brought here. */
private fun DrawScope.drawGhost(art: SpineArt, glow: Float, c: Night) {
    val spine = art.spine
    val (w, h) = spine.wide to spine.high
    val own = art.own
    val ground = if (c.dark) mix(c.landTop, own.tag, 0.14f + 0.6f * glow) else mix(c.landTop, own.name, 0.18f)
    drawRect(ground, Offset.Zero, Size(w, h))
    val strip = art.strip
    if (strip != null) drawPicture(strip, 0f, 0f, w, spine.strip, (if (c.dark) between(GHOST, LIT, glow) * art.veil else 0.55f) * art.stripLight, art.pens, greys = false)
    else if (art.plain) drawPlainStrip(art, GHOST, c)
    val path = art.pens.path
    path.rewind()
    path.moveTo(0f, spine.left)
    path.lineTo(w, spine.right)
    path.lineTo(w, spine.strip + 0.6f)
    path.lineTo(0f, spine.strip + 0.6f)
    path.close()
    drawPath(path, ground)
    val words = if (c.dark) mix(own.quiet, own.text, glow) else c.quiet
    drawRect(if (c.dark) mix(own.well, own.quiet, 0.35f + 0.5f * glow) else c.quiet, Offset(0.7f, 0.7f), Size(w - 1.4f, h - 1.4f), style = dashes(1.4f))
    drawFetch(art, words, if (c.dark) own.floor else c.landTop)
    drawWords(art, words)
}

/** The arrow that brings a file here, on the strip of the cover. */
private fun DrawScope.drawFetch(art: SpineArt, colour: Color, ground: Color) {
    val spine = art.spine
    val size = minOf(spine.strip - spine.cut * 0.7f, spine.wide * 0.6f, 30f)
    // On a ribbon there is no room for it: the cloud below the floor has to do.
    if (size < 13f) return
    val at = Offset(spine.wide / 2, (spine.strip - spine.cut / 2) / 2 + 1f)
    drawCircle(ground, size * 0.62f, at, alpha = 0.6f)
    drawSign(Signs.FETCH, colour, at, size, 2.2f)
}

private fun DrawScope.drawWords(art: SpineArt, colour: Color) {
    val spine = art.spine
    val pen = art.pens.of(spine.face)
    for (line in spine.lines) drawTurned(line.text, line.x, spine.foot, spine.size, colour, pen, art.pens.stronger(spine.face))
    if (spine.number.isNotEmpty()) drawUpright(spine.number, spine.wide / 2, spine.numberFoot, spine.numberSize, colour, art.pens.narrow)
}

/** On e-ink: paper, a black outline, and the picture in greys. */
private fun DrawScope.drawPaperSpine(art: SpineArt, c: Night) {
    val spine = art.spine
    val (w, h) = spine.wide to spine.high
    drawRect(c.room, Offset.Zero, Size(w, h))
    val strip = art.strip
    if (strip != null && !art.ghost) drawPicture(strip, 0f, 0f, w, spine.strip, 1f, art.pens, greys = true)
    val path = art.pens.path
    path.rewind()
    path.moveTo(0f, spine.left)
    path.lineTo(w, spine.right)
    path.lineTo(w, spine.strip + 0.6f)
    path.lineTo(0f, spine.strip + 0.6f)
    path.close()
    drawPath(path, c.room)
    if (!art.ghost) drawLine(c.text, Offset(0f, spine.left), Offset(w, spine.right), 1.5f)
    drawRect(c.text, Offset(0.75f, 0.75f), Size(w - 1.5f, h - 1.5f), style = if (art.ghost) dashes(1.5f) else Stroke(1.5f))
    if (art.ghost) drawFetch(art, c.text, c.room)
    drawWords(art, c.text)
}

/** The strip of a book without a picture: the two fields of its drawn cover. */
private fun DrawScope.drawPlainStrip(art: SpineArt, alpha: Float, c: Night) {
    // By day what is far from the light is pale and not dark.
    val far = if (c.dark) Color.Black else c.floor
    val (w, h) = art.spine.wide to art.spine.strip
    // Darkened and not seen through: two colours over each other would be a grey.
    drawRect(mix(far, art.own.clothLit(1), 0.35f + 0.65f * alpha), Offset.Zero, Size(w, h))
    val path = art.pens.path
    path.rewind()
    path.moveTo(w * 0.35f, 0f)
    path.lineTo(w, 0f)
    path.lineTo(w, h * 0.62f)
    path.lineTo(0f, h * 0.4f)
    path.close()
    drawPath(path, mix(far, posterLight(art.own), 0.25f + 0.75f * alpha))
}

/** The place that the open book left: its light falls into it, and a word says where the book is, or which one it is (`name`). `said`: how much of the word is there. */
internal fun DrawScope.drawEmpty(high: Float, number: String, word: String, name: Boolean, touched: Float, c: Night, pens: SpinePens, said: Float = 1f) {
    val w = ROW_EMPTY
    if (c.eink) drawRect(c.text, Offset.Zero, Size(w, high))
    else {
        val above = if (c.dark) c.glow.copy(alpha = 0.08f + 0.3f * touched) else c.lamp.copy(alpha = 0.05f + 0.1f * touched)
        val below = if (c.dark) mix(c.glow, c.lamp, 0.14f + 0.2f * touched).copy(alpha = 0.78f) else c.lamp.copy(alpha = 0.24f + 0.1f * touched)
        drawRect(Brush.verticalGradient(listOf(above, below), endY = high), Offset.Zero, Size(w, high))
    }
    val narrow = pens.letters.getValue(SpineFace.Narrow)
    val stand = high * 0.05f + 1f
    val letters = (high * 0.085f).coerceIn(13f, 16f)
    val long = pens.smallLetters.width(word) * letters
    val size = if (number.isEmpty()) 0f else minOf(high * 0.13f, 25f, (w - 8f) / narrow.width(number)).coerceAtLeast(16f)
    // On a low shelf there is room for one of the two: the word tells more.
    val both = number.isNotEmpty() && long <= high - stand - size * 0.7f - 11f
    val foot = high - stand - if (both) size * 0.7f + 7f else 3f
    if (said <= 0f) return
    val strong = (if (c.eink) c.room else c.title).copy(alpha = said)
    val ink = (if (c.eink) c.room else if (c.dark) c.soft else c.title).copy(alpha = said)
    if (name) {
        val size = minOf(21f, (foot - 14f) / narrow.width(word).coerceAtLeast(0.1f)).coerceAtLeast(13f)
        drawTurned(cutOff(word, (foot - 8f) / size, narrow.width), w / 2 + size * narrow.cap / 2, foot, size, strong, pens.narrow)
    } else drawTurned(word, w / 2 + letters * pens.smallLetters.cap / 2, foot, letters, ink, pens.small)
    if (both) drawUpright(number, w / 2, high - stand, size, strong, pens.narrow)
}

/** What stands under a spine, its middle at `x`, on a line `high` dp high: stars or a tick, not begun, in Dropbox, or the percent. The filters have the same signs. */
internal fun DrawScope.drawMark(book: Book, x: Float, y: Float, letters: Float, c: Night, pens: SpinePens, alpha: Float = 1f) {
    fun shown(colour: Color) = if (alpha >= 1f) colour else colour.copy(alpha = colour.alpha * alpha)
    val cap = pens.letters.getValue(SpineFace.Narrow).cap * letters
    when {
        book.way == Way.Cloud -> drawSign(Signs.CLOUD, shown(c.quiet), Offset(x, y), letters, 2.1f)
        book.way == Way.Unread -> drawCircle(shown(c.quiet), letters * 0.26f, Offset(x, y), style = Stroke(letters * 0.115f))
        book.way == Way.Reading -> drawUpright(t("ui.percent", "n" to progress(book.percent)), x, y + cap / 2, letters, shown(c.text), pens.narrow)
        book.stars > 0 -> {
            val wide = pens.letters.getValue(SpineFace.Narrow).width("${book.stars}") * letters
            val star = letters * 0.78f
            val left = x - (wide + star + 2f) / 2
            drawUpright("${book.stars}", left, y + cap / 2, letters, shown(c.soft), pens.narrow, Paint.Align.LEFT)
            drawSign(Signs.STAR, shown(c.soft), Offset(left + wide + 2f + star / 2, y), star, 1.2f, filled = true)
        }
        else -> drawSign(Signs.CHECK, shown(c.soft), Offset(x, y), letters, 2.8f)
    }
}

/** The side of the cover, as wide as it is seen now. */
internal fun DrawScope.drawFront(art: SpineArt, left: Float, wide: Float, high: Float, light: Float, c: Night) {
    if (wide < 0.4f) return
    val at = Offset(left, 0f)
    val size = Size(wide, high)
    drawRect(if (c.eink) c.room else art.own.floor, at, size)
    val picture = art.cover
    if (picture != null) drawPicture(picture, left, 0f, wide, high, light * art.coverLight, art.pens, greys = c.eink)
    else if (art.plain) withTransform({ translate(left, 0f); scale(wide / POSTER_WIDE, high / POSTER_HIGH, Offset.Zero) }) { drawPoster(art.book, art.own, light, c, art.pens) }
    if (c.eink) drawRect(c.text, at, size, style = Stroke(1.5f)) else drawRect(art.own.text, at + Offset(0.4f, 0.4f), Size(wide - 0.8f, high - 0.8f), alpha = 0.18f, style = Stroke(0.8f))
}

/** The dark between a spine and the cover beside it. */
internal fun SpineArt.fold(c: Night): Color = if (c.eink) c.text else mix(Color.Black, own.clothLit(tint.tone), 0.3f)

/** So much lighter a flap is at its outer edge: more, and its lesser words would be hard to read there. */
internal const val FLAP_LIGHT = 0.2f

/** The ground of the flap beside the cover: it unfolds with it. */
internal fun DrawScope.drawFlap(art: SpineArt, left: Float, wide: Float, whole: Float, high: Float, c: Night) {
    if (wide < 0.4f) return
    if (c.eink) {
        drawRect(c.room, Offset(left, 0f), Size(wide, high))
        drawRect(c.text, Offset(left, 0.75f), Size(wide - 0.75f, high - 1.5f), style = Stroke(1.5f))
    } else drawRect(Brush.horizontalGradient(listOf(art.own.tag, mix(art.own.tag, art.own.act, FLAP_LIGHT)), left, left + whole), Offset(left, 0f), Size(wide, high))
}

/**
 * A book wherever it is: its spine and its cover side by side, as wide as they are seen, and what is left of its flap. `shadow`: how deep
 * the shadow under it is. Its place is given in dp of the window.
 */
internal fun DrawScope.drawVolume(art: SpineArt, seat: Seat, c: Night, shadow: Float = 0f, fullFlap: Float = seat.flap) {
    val spine = art.spine
    val dp = density
    withTransform({ scale(dp, dp, Offset.Zero); translate(seat.left, seat.top) }) {
        if (shadow > 0.01f && !c.eink) drawAirShadow(seat.wide + seat.flap, seat.high, shadow)
        if (seat.back > 0.4f) withTransform({ scale(seat.back / spine.wide, seat.high / spine.high, Offset.Zero) }) { drawSpine(art, 1f - seat.dim, 0.5f, false, c) }
        if (seat.flap > 0.4f) drawFlap(art, seat.wide, seat.flap, maxOf(fullFlap, 1f), seat.high, c)
        // With the cover alone to the front it is what hangs in the sky.
        val turned = soft(seat.front / maxOf(seat.wide, 1f), 0.7f, 1f)
        val light = if (!c.dark || c.eink) 1f else between(LIT * art.veil, art.openVeil, turned)
        drawFront(art, seat.back, seat.front, seat.high, light, c)
    }
}

/** Under a thing in the air there is a soft darkness. */
private fun DrawScope.drawAirShadow(wide: Float, high: Float, strength: Float) = drawSoftShadow(0f, 10f, wide, high, 26f, strength * 0.55f)

/** How a blurred edge falls. */
private val FALLS = floatArrayOf(1f, 0.7f, 0.44f, 0.24f, 0.09f, 0f)

/** Darkness around a thing that lies over others: `strength` at its edges, gone `out` further. Four sides and four corners, each of them one gradient, so no steps are seen. */
internal fun DrawScope.drawSoftShadow(left: Float, top: Float, wide: Float, high: Float, out: Float, strength: Float) {
    if (strength <= 0.004f || wide <= 0f || high <= 0f) return
    val stops = Array(FALLS.size) { it / (FALLS.size - 1f) to Color.Black.copy(alpha = strength * FALLS[it]) }
    val right = left + wide
    val foot = top + high
    drawRect(Color.Black.copy(alpha = strength), Offset(left, top), Size(wide, high))
    drawRect(Brush.horizontalGradient(*stops, startX = left, endX = left - out), Offset(left - out, top), Size(out, high))
    drawRect(Brush.horizontalGradient(*stops, startX = right, endX = right + out), Offset(right, top), Size(out, high))
    drawRect(Brush.verticalGradient(*stops, startY = top, endY = top - out), Offset(left, top - out), Size(wide, out))
    drawRect(Brush.verticalGradient(*stops, startY = foot, endY = foot + out), Offset(left, foot), Size(wide, out))
    for (x in floatArrayOf(left, right)) for (y in floatArrayOf(top, foot)) {
        val corner = Offset(if (x == left) x - out else x, if (y == top) y - out else y)
        drawRect(Brush.radialGradient(*stops, center = Offset(x, y), radius = out), corner, Size(out, out))
    }
}
