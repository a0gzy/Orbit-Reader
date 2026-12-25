package dev.orbit.reader.reader

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Halo
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.between
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.soft
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.floor

// The horizon under the page as it is seen: the dusk over it, the light of the lamp, the ground, the chapters with their numbers and flags, the
// lamp itself. Everything in dp on a canvas that is scaled by the density.

/** Writes figures and a few words. They change with every frame of a running finger: none is composed or laid out like a text. */
internal class Figures(face: Typeface?, features: String?) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        typeface = face
        fontFeatureSettings = features
    }
    /** From the middle of a figure down to its foot, for letters of size 1. */
    private val half = android.graphics.Rect().let { bounds ->
        paint.textSize = 200f
        paint.getTextBounds("0", 0, 1, bounds)
        bounds.height() / 400f
    }

    fun wide(text: String, size: Float): Float {
        paint.textSize = size
        return paint.measureText(text)
    }

    /** The middle of its figures stands at the height `y`, and at `x` its middle or the end that `align` tells. */
    fun DrawScope.write(text: String, x: Float, y: Float, size: Float, colour: Color, alpha: Float = 1f, align: Paint.Align = Paint.Align.CENTER) {
        if (alpha <= 0.02f) return
        paint.textAlign = align
        paint.textSize = size
        paint.color = colour.toArgb()
        paint.alpha = (255 * alpha * colour.alpha).toInt().coerceIn(0, 255)
        drawIntoCanvas { it.nativeCanvas.drawText(text, x, y + half * size, paint) }
    }
}

@Composable
internal fun rememberFigures(letters: TextStyle): Figures {
    val fonts = LocalFontFamilyResolver.current
    return remember(fonts, letters.fontFamily, letters.fontWeight) {
        Figures(fonts.resolve(letters.fontFamily, letters.fontWeight ?: FontWeight.Normal).value as? Typeface, letters.fontFeatureSettings)
    }
}

@Composable
internal fun rememberStripPainter(): StripPainter {
    val strong = rememberFigures(figureLetters(20f))
    val plain = rememberFigures(sayLetters(12f))
    return remember(strong, plain) { StripPainter(strong, plain) }
}

/** The bookmarks: where they are on the strip, the words that stand there, and the file with the characters before each of them. */
@Immutable
internal class Flags(val places: FloatArray, val words: List<String>, val marks: List<Pair<Int, Int>>)

/** What the strip shows. All that moves is asked from the state while drawing. */
@Stable
internal class StripScene(
    val state: StripState, val frame: StripFrame, val page: PageGround, val book: StripBook, val ranks: Ranks,
    val flags: Flags,
    /** Places where found words are, in the order of the book. */
    val sparks: FloatArray,
    /** The place before the last jump. */
    val back: Float?,
    /** The way back under the line, for the numbers it would cover; null where it stands elsewhere. */
    val offer: Offer?,
) {
    private var aimed: Aim? = null
    private val asked = FloatArray(6) { Float.NaN }

    /** What the finger means now. Many ask for it in one frame: it is reckoned once, as long as nothing has moved. */
    fun aim(): Aim? {
        if (!state.held) return null
        state.stand(ranks)
        var same = aimed != null
        fun check(at: Int, value: Float) {
            if (asked[at] == value) return
            asked[at] = value
            same = false
        }
        check(0, ranks.stamp.toFloat())
        check(1, state.finger)
        check(2, state.up)
        check(3, if (state.pulls) 1f else 0f)
        check(4, state.rest)
        if (!same) aimed = state.aim(ranks, back, flags.places)
        return aimed
    }

    /** Where the lamp is seen along the book. */
    fun lamp(): Float = state.lampAt(state.stand(ranks), aim())
}

/** The outline of a piece of the ring over the line, between two places, so high. */
private fun Path.piece(line: Horizon, from: Float, to: Float, high: Float) {
    val steps = line.steps(from, to)
    moveTo(line.x(from), line.y(from))
    for (step in 0..steps) between(from, to, step / steps.toFloat()).let { lineTo(line.x(it, high), line.y(it, high)) }
    for (step in steps downTo 0) between(from, to, step / steps.toFloat()).let { lineTo(line.x(it), line.y(it)) }
    close()
}

/** A lamp, or the ring of a lamp that is out. */
internal fun DrawScope.drawPlace(c: Night, at: Offset, r: Float, lit: Boolean) {
    if (lit) {
        if (!c.eink) drawCircle(c.lamp.copy(alpha = 0.24f), r * 1.75f, at)
        drawCircle(c.lamp, r, at)
    } else {
        drawCircle(if (c.eink) c.page else c.shelf, r * 0.8f, at)
        drawCircle(c.text, r * 0.8f, at, style = Stroke(r * 0.26f))
    }
}

/**
 * The whole book small, with two places in it: `here` a ring, `there` the lamp of the other device. What lies between them was read
 * elsewhere, or would have to be read again.
 */
@Composable
internal fun TwoPlaces(book: StripBook, here: Float, there: Float, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val path = remember { Path() }
    BoxWithConstraints(modifier.height(66.dp)) {
        val line = remember(maxWidth) { Horizon(10f, maxWidth.value - 20f, 52f, 13f) }
        val ranks = remember(book, line) { Ranks(book.widths, line.width, Measures(lies = 11f)).apply { stand(Risen()) } }
        Spacer(Modifier.fillMaxSize().clearAndSetSemantics { }.drawBehind {
            val c = look.now
            scale(density, Offset.Zero) {
                val (first, last) = minOf(here, there) to maxOf(here, there)
                fun pieces(from: Float, to: Float, brush: Brush) {
                    path.rewind()
                    for (n in 0 until ranks.count) {
                        val a = maxOf(ranks.from(n), ranks.s(from))
                        val b = minOf(ranks.to(n), ranks.s(to))
                        if (b > a) path.piece(line, a, b, ranks.highs[n])
                    }
                    drawPath(path, brush)
                }
                val whole = ranks.count.toFloat()
                if (c.eink) {
                    // Hundreds of black edges would be one black bar.
                    path.rewind()
                    path.piece(line, 0f, line.width, ranks.measures.lies)
                    drawPath(path, c.text, style = Stroke(1.2f))
                    pieces(0f, first, SolidColor(c.text))
                } else {
                    pieces(last, whole, SolidColor(c.rest(0)))
                    pieces(first, last, SolidColor(mix(c.readLast, c.lamp, if (there > here) 0.6f else 0.25f)))
                    pieces(0f, first, Brush.horizontalGradient(listOf(c.readFirst, c.readLast), line.left, line.x(ranks.s(first)).coerceAtLeast(line.left + 40f)))
                }
                for (lit in listOf(false, true)) ranks.s(if (lit) there else here).let { drawPlace(c, Offset(line.x(it, 18f), line.y(it, 18f)), 6f, lit) }
            }
        })
    }
}

/** Its paths and paints are kept: while a finger runs over the chapters nothing is made anew but what has moved. */
internal class StripPainter(private val strong: Figures, private val plain: Figures) {
    private val ground = Path()
    private val edge = Path()
    private val read = Path()
    private val rest = arrayOf(Path(), Path())
    private val one = Path()
    private val flags = Path()
    private val halo = Halo()

    private var framed: StripFrame? = null
    private var lit: Night? = null
    private var dusk: Brush? = null
    private var land: Brush? = null
    private var low = -1f
    private var percent = -1
    private var percentWords = ""

    /** What stays as it is as long as neither the window nor the light changes. */
    private fun prepare(f: StripFrame, c: Night, low: Float) {
        if (framed !== f) {
            ground.rewind()
            edge.rewind()
            val steps = 48
            for (step in 0..steps) {
                val x = between(-4f, f.width + 4f, step / steps.toFloat())
                val y = f.line.y(x - f.line.left)
                if (step == 0) edge.moveTo(x, y) else edge.lineTo(x, y)
            }
            ground.addPath(edge)
            ground.lineTo(f.width + 4f, f.height + f.sinks)
            ground.lineTo(-4f, f.height + f.sinks)
            ground.close()
        }
        if (framed !== f || lit !== c || low != this.low) {
            val sky = c.skyLow
            fun over(share: Float) = sky.copy(alpha = low * share)
            // Hardly any of it lies on the last lines of the page; under them it falls quickly.
            val ends = (f.ends - f.mist) / (f.crest - f.mist)
            dusk = if (low <= 0f) null else Brush.verticalGradient(
                0f to over(0f), ends * 0.5f to over(0.05f), ends * 0.8f to over(0.16f), ends to over(0.34f), (1f + ends) / 2 to over(0.76f), 1f to over(1f),
                startY = f.mist, endY = f.crest,
            )
            land = Brush.verticalGradient(0f to c.landTop, 1f to c.landLow, startY = f.crest, endY = f.height)
        }
        framed = f
        lit = c
        this.low = low
    }

    /** The dusk over the page and the ground, with the light of a lamp that stands there; in the first moments nobody knows where. */
    fun DrawScope.paintLand(f: StripFrame, c: Night, low: Float, lamp: Offset?) {
        prepare(f, c, low)
        if (c.eink) {
            // The page ends at a clear line. No letter crosses it: a line of text it would cut is taken away.
            drawRect(c.page, Offset(0f, f.rule), Size(f.width, f.height - f.rule))
            drawLine(c.text, Offset(0f, f.rule), Offset(f.width, f.rule), 1.2f)
        } else {
            dusk?.let { drawRect(it, Offset(0f, f.mist), Size(f.width, f.line.low + 40f - f.mist)) }
            // Like a moon that comes up there: the ground hides its lower half. It is a breath of light and no ball: the last lines of the page lie
            // in it and have to be read. On light paper it would only be a stain.
            val far = if (f.line.width > 700f) 180f else 124f
            if (lamp != null && c.dark) with(halo) { draw(lamp, f.measures.lamp * 3.4f, far, c.glow.copy(alpha = 0.16f)) }
            drawPath(ground, land!!)
        }
        drawPath(edge, c.faint(0.34f), style = Stroke(if (c.eink) 1.6f else 1.1f))
    }

    fun DrawScope.paint(scene: StripScene, c: Night, low: Float) {
        val f = scene.frame
        val state = scene.state
        val ranks = state.stand(scene.ranks)
        val line = f.line
        val aim = scene.aim()
        val s = scene.lamp()
        val place = if (state.pulls) ranks.place(s) else state.lamp.at
        val high = ranks.highAt(s)
        paintLand(f, c, low, Offset(line.x(s, high + 5f), line.y(s, high + 5f)))

        chapters(scene, ranks, s, place, c)
        sparks(scene, ranks, c)
        flags(scene, ranks, s, c)
        lamp(scene, ranks, s, high, c)
        numbers(scene, ranks, place, c)
        ruler(scene, ranks, s, c)
        val share = wholePercent(scene.book.share(state.toldPlace(ranks, aim)))
        if (share != percent) {
            percent = share
            percentWords = t("ui.percent", "n" to share)
        }
        with(strong) {
            val half = wide(percentWords, f.percent) / 2 + 5f
            write(percentWords, line.x(s).coerceIn(half, f.width - half), line.y(s) + 5f + f.percent * 0.5f, f.percent, c.lamp)
        }
    }

    /** By tens the chapters that are not read take turns between two tones, so that one can count them. */
    private fun ten(book: StripBook, chapter: Int): Int = book.numbers[chapter].let { if (it < 0) chapter else it } / 10 % 2

    private fun DrawScope.chapters(scene: StripScene, ranks: Ranks, s: Float, place: Float, c: Night) {
        val line = scene.frame.line
        val book = scene.book
        val chapter = book.chapter(place)
        val aim = scene.aim()
        val under = if (aim?.what == What.Chapter && !scene.state.pulls) aim.place.toInt() else -1
        read.rewind()
        rest.forEach(Path::rewind)
        for (n in 0 until ranks.count) {
            val from = ranks.from(n)
            // Those that touch each other reach a little under the next one, or their edges would be seen as fine lines.
            val to = ranks.to(n).let { if (it == ranks.end(n) && n + 1 < ranks.count) it + 0.35f else it }
            when {
                n == under -> {}
                n == chapter -> if (s > from) read.piece(line, from, s.coerceAtMost(to), ranks.highs[n])
                n < chapter -> read.piece(line, from, to, ranks.highs[n])
                else -> rest[if (c.eink) 0 else ten(book, n)].piece(line, from, to, ranks.highs[n])
            }
        }
        if (c.eink) return inked(ranks, line, chapter, under, s, c)
        for (tone in 0..1) drawPath(rest[tone], c.rest(tone))
        // One light over all that is read: the nearer to the lamp the stronger.
        drawPath(read, Brush.horizontalGradient(listOf(c.readFirst, c.readLast), line.x(0f), line.x(s).coerceAtLeast(line.x(0f) + 40f)))
        fun single(n: Int, from: Float, to: Float, colour: Color) {
            if (to <= from) return
            one.rewind()
            one.piece(line, from, to, ranks.highs[n])
            drawPath(one, colour)
        }
        val left = mix(c.rest(ten(book, chapter)), c.left, slim(ranks.wide(chapter), ranks.measures.broad))
        if (under != chapter) single(chapter, s.coerceAtLeast(ranks.from(chapter)), ranks.to(chapter), left)
        // The one under the finger lights up.
        if (under >= 0) {
            val (ground, light) = if (under <= chapter) c.readLast to c.underRead else c.rest(ten(book, under)) to c.underRest
            single(under, ranks.from(under), ranks.to(under), mix(ground, light, scene.state.power.at))
        }
    }

    /** On e-ink what is read is black and the rest has black edges. Hundreds of them on a phone have only one edge together. */
    private fun DrawScope.inked(ranks: Ranks, line: Horizon, chapter: Int, under: Int, s: Float, c: Night) {
        drawPath(rest[0], c.page)
        one.rewind()
        for (n in chapter until ranks.count) {
            val from = maxOf(ranks.from(n), if (n == chapter) s else 0f)
            val to = ranks.to(n)
            val high = ranks.highs[n]
            if (to - from > 3f) one.piece(line, from, to, high) else {
                // Without the gap behind it: together they have one long edge.
                one.moveTo(line.x(from, high), line.y(from, high))
                one.lineTo(line.x(ranks.end(n), high), line.y(ranks.end(n), high))
            }
        }
        drawPath(one, c.text, style = Stroke(1.1f))
        // The chapters lie on the line and have taken a part of it.
        drawPath(edge, c.text, style = Stroke(1.6f))
        drawPath(read, c.text)
        if (under < 0) return
        // What the finger means is inverted: white among the black ones, black among the white ones.
        one.rewind()
        one.piece(line, ranks.from(under), ranks.to(under), ranks.highs[under])
        drawPath(one, if (under < chapter) c.page else c.text)
        drawPath(one, c.text, style = Stroke(2.2f))
    }

    /** Found words glow over the chapters; many beside each other are one spark. */
    private fun DrawScope.sparks(scene: StripScene, ranks: Ranks, c: Night) {
        val line = scene.frame.line
        var last = Float.NEGATIVE_INFINITY
        for (place in scene.sparks) {
            val s = ranks.s(place)
            if (s - last < 6f) continue
            last = s
            val high = ranks.highs[place.toInt()] + 5.5f
            drawCircle(c.title, 1.8f, Offset(line.x(s, high), line.y(s, high)))
        }
    }

    private fun DrawScope.flags(scene: StripScene, ranks: Ranks, lamp: Float, c: Night) {
        val meant = scene.aim()?.takeIf { it.what == What.Mark }?.mark ?: -1
        flags.rewind()
        one.rewind()
        var last = Float.NEGATIVE_INFINITY
        for ((n, place) in scene.flags.places.withIndex()) {
            // The lamp that is pulled onto a flag carries it itself.
            if (n == meant && scene.state.pulls) continue
            val s = ranks.s(place)
            // Where they would lie on each other they are one flag, until the glass parts them. One right behind the lamp would only be a rag on it.
            if (n != meant && (s - last < 8.4f || abs(s - lamp) < 5f)) continue
            last = s
            val high = ranks.highs[place.toInt()] + if (n == meant) 3f else 0f
            val x = scene.frame.line.x(s, high)
            val y = scene.frame.line.y(s, high)
            (if (n == meant) one else flags).flag(x, y - 0.5f, 3.8f, 12.5f)
        }
        drawPath(flags, if (c.eink) c.text else c.quiet)
        if (meant >= 0) drawPath(one, c.lamp)
    }

    /** A flag that stands at this place, so wide to each side and so high. */
    private fun Path.flag(x: Float, y: Float, half: Float, high: Float) {
        moveTo(x - half, y - high)
        lineTo(x + half, y - high)
        lineTo(x + half, y)
        lineTo(x, y - half)
        lineTo(x - half, y)
        close()
    }

    private fun DrawScope.lamp(scene: StripScene, ranks: Ranks, s: Float, high: Float, c: Night) {
        val line = scene.frame.line
        val state = scene.state
        val r = scene.frame.measures.lamp
        // The place he came from stays as a ring while the lamp is pulled and after a jump: a lamp that is out.
        val left = if (state.pulls) state.rest else scene.back
        if (left != null && (state.pulls || abs(left - state.lamp.at) > 0.001f)) {
            val at = ranks.s(left)
            val up = ranks.highAt(at) + r - 1.5f
            val middle = Offset(line.x(at, up), line.y(at, up))
            drawCircle(if (c.eink || scene.page.low < 1f) c.page else c.skyLow, r - 2f, middle)
            drawCircle(c.text, r - 2f, middle, style = Stroke(1.7f))
        }
        val middle = Offset(line.x(s, high + r - 1f), line.y(s, high + r - 1f))
        val grown = if (state.pulls) state.power.at * if (scene.aim()?.what == What.Mark) 3f else 1f else 0f
        if (c.eink) {
            drawCircle(c.page, r + 2.5f + grown, middle)
            drawCircle(c.text, r + grown, middle)
        } else {
            drawCircle(c.lamp.copy(alpha = if (state.pulls) 0.32f else 0.24f), r + if (state.pulls) 10f else 6f, middle)
            drawCircle(c.lamp, r + grown, middle)
        }
        if (grown > 2f) {
            one.rewind()
            one.flag(middle.x, middle.y + 5.5f, 3.3f, 10f)
            drawPath(one, c.ink)
        }
    }

    /** Numbers in the chapters that are high and wide enough for them. */
    private fun DrawScope.numbers(scene: StripScene, ranks: Ranks, place: Float, c: Night) {
        val line = scene.frame.line
        val chapter = scene.book.chapter(place)
        val pointed = scene.aim()?.takeIf { it.what == What.Chapter && !scene.state.pulls }?.place?.toInt() ?: -1
        for (n in 0 until ranks.count) {
            val high = ranks.highs[n]
            if (high < ranks.measures.lies + 5f) continue
            val number = scene.book.names[n].number
            if (number.isEmpty()) continue
            val stands = ranks.standing(n)
            val fits = (ranks.wide(n) - 3.5f) / (number.length * 0.43f)
            val size = floor(minOf(fits, between(18f, 26f, stands)) * 2f) / 2f
            if (size < 12.5f) continue
            // One that is only guessed would look like a stain; pale ones vanish on e-ink, there one is seen or not.
            val seen = soft(high, size * 0.7f + 7f, size * 0.7f + 9f).let { if (!c.eink) it else if (it > 0.4f) 1f else 0f }
            val s = ranks.middle(n)
            val up = high * 0.5f + (1f - stands) * high * 0.08f
            val x = line.x(s, up)
            val y = line.y(s, up)
            with(strong) {
                if (c.eink && n == pointed) write(number, x, y, size, if (n < chapter) c.onRest else c.onRead, seen)
                else if (c.eink && n == chapter) {
                    // Half of it is black: the number goes over from white to black at the lamp.
                    val cut = line.x(ranks.s(place), up)
                    clipRect(0f, 0f, cut, y + size) { write(number, x, y, size, c.onRead, seen) }
                    clipRect(cut, 0f, x + 60f, y + size) { write(number, x, y, size, c.onRest, seen) }
                } else {
                    val colour = if (n <= chapter) c.onRead else c.onRest
                    write(number, x, y, size, if (n == pointed && n <= chapter) mix(colour, c.onUnder, scene.state.power.at) else colour, seen)
                }
            }
        }
    }

    /** Round numbers under the line. The percent and the way back have their places already. */
    private fun DrawScope.ruler(scene: StripScene, ranks: Ranks, lamp: Float, c: Night) {
        val f = scene.frame
        val step = rulerStep(ranks.count, ranks.width, f.ruler)
        val offer = scene.offer
        val size = f.percent * 0.54f
        // One chapter alone needs no number.
        if (ranks.count < 2) return
        var last = Float.NEGATIVE_INFINITY
        for (n in 0 until ranks.count) {
            val number = scene.book.numbers[n]
            if (number <= 0 || number % step != 0) continue
            val s = ranks.middle(n)
            // Short chapters beside long ones: their numbers would run into each other.
            if (s - last < size * 1.9f) continue
            last = s
            fun free(place: Float, far: Float) = soft(abs(place - s), far + 3f, far + 9f)
            val seen = free(lamp, f.percent * 1.5f) * if (offer == null) 1f else between(1f, free(offer.at.value, offer.half + 6f), offer.there.value)
            val pale = if (!c.eink) (if (c.dark) 0.9f else 1f) * seen else if (seen > 0.5f) 1f else 0f
            with(plain) { write(scene.book.names[n].number, f.line.x(s), f.line.y(s) + 7f + size * 0.5f, size, if (c.eink) c.text else c.quiet, pale) }
        }
    }
}
