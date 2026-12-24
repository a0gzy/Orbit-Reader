package dev.orbit.reader.library

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import dev.orbit.reader.look.Both
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Weighty
import dev.orbit.reader.look.between
import dev.orbit.reader.look.rememberHalo
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// From the shelf to the page and back. The cover of the book goes the way itself: it comes near, opens, and the page lies under it already.
// Going back the book closes and returns to its orbit.

private const val OPENS_MILLIS = 680
private const val CLOSES_MILLIS = 560

/** The part of a movement that lies between two shares of it, 0 to 1. */
internal fun part(t: Float, from: Float, to: Float): Float = ((t - from) / (to - from)).coerceIn(0f, 1f)

/** Where the cover is, and how far it is open: 0 closed, 1 wide open, then nothing is seen of it any more. */
internal class Leaf(val place: Rect, val open: Float)

/**
 * The cover at a moment `t` of its way, 0 to 1, from its place in the library to the place of the page or back (`opens` false). It is near
 * before it opens, and closed before it leaves. Edge on it is quick: nobody shall look at a thin line.
 */
internal fun leafAt(shelf: Rect, page: Rect, t: Float, opens: Boolean): Leaf {
    val near = if (opens) Weighty.transform(part(t, 0f, 0.68f)) else 1f - Weighty.transform(part(t, 0.3f, 1f))
    val open = if (opens) part(t, 0.36f, 1f).pow(1.8f) else (1f - part(t, 0f, 0.54f)).pow(1.8f)
    fun way(from: Float, to: Float) = between(from, to, near)
    return Leaf(Rect(way(shelf.left, page.left), way(shelf.top, page.top), way(shelf.right, page.right), way(shelf.bottom, page.bottom)), open)
}

/** Where a cover lies on a screen before it opens: over the only page, or over the right one of two, with its back in the fold. */
internal fun coverOnPage(size: Size, two: Boolean): Rect {
    val room = if (two) size.width / 2 else size.width
    val wide = min(room * 0.94f, size.height * 0.94f / 1.5f)
    val left = if (two) size.width / 2 else (size.width - wide) / 2
    val top = (size.height - wide * 1.5f) / 2
    return Rect(left, top, left + wide, top + wide * 1.5f)
}

/** The way between library and page. */
@Stable
class Passage {
    private val way = Animatable(1f)
    private var from by mutableStateOf<Rect?>(null)
    private var picture by mutableStateOf<ImageBitmap?>(null)
    private var glow = Color.Transparent
    private var opens by mutableStateOf(true)
    /** Counts the ways: one that is broken off by the next must not clear away what belongs to that. */
    private var ways = 0

    /** The book whose cover goes. */
    var book by mutableStateOf<String?>(null)
        private set

    /** Something is on its way: both screens are there. */
    var going by mutableStateOf(false)
        private set

    /** How much is seen of the library and of the page. Ask for them only while drawing. */
    val library: Float get() = if (!going) 1f else if (opens) 1f - Both.transform(part(way.value, 0f, 0.5f)) else Both.transform(part(way.value, 0.35f, 0.95f))
    val page: Float get() = if (!going) 1f else if (opens) Both.transform(part(way.value, 0.3f, 0.85f)) else 1f - Both.transform(part(way.value, 0.1f, 0.6f))

    /** The cover is on its way: the library leaves its own away. */
    val away: Boolean get() = going && picture != null && from != null

    /**
     * `shelf` finds the place of the cover in the library, in pixels of the window; it is asked again when the library stands, for on the way back it
     * comes only now. Without a place, or without a picture, one screen only gives way to the other. `sharp` brings the same picture as large as it
     * will be over the page; until then the one of the shelf has to do. Returns when it is over.
     */
    suspend fun go(opens: Boolean, book: String, shelf: () -> Rect?, picture: ImageBitmap?, glow: Color, still: Boolean, sharp: suspend () -> ImageBitmap? = { null }) = coroutineScope {
        if (still) {
            going = false
            return@coroutineScope
        }
        val mine = ++ways
        this@Passage.opens = opens
        this@Passage.book = book
        from = shelf()
        this@Passage.picture = picture
        this@Passage.glow = glow
        way.snapTo(0f)
        going = true
        val sharper = if (picture == null) null else launch { sharp()?.let { if (mine == ways && this@Passage.picture != null) this@Passage.picture = it } }
        try {
            // The first frame of the new screen is the longest: the movement begins after it and not in the middle of it.
            repeat(2) { withFrameNanos { } }
            shelf()?.let { from = it }
            if (from == null) this@Passage.picture = null
            way.animateTo(1f, tween(if (this@Passage.picture == null) 260 else if (opens) OPENS_MILLIS else CLOSES_MILLIS, easing = LinearEasing))
        } finally {
            sharper?.cancel()
            if (mine == ways) {
                going = false
                this@Passage.picture = null
                this@Passage.book = null
            }
        }
    }

    /** The cover on its way, over both screens. */
    @Composable
    fun Cover(two: Boolean) {
        val shown = picture ?: return
        val halo = rememberHalo()
        val look = LocalLook.current
        Canvas(Modifier.fillMaxSize()) {
            val shelf = from ?: return@Canvas
            val leaf = leafAt(shelf, coverOnPage(size, two), way.value, opens)
            // A page that turns away gets narrower, and its inside lies in the shadow.
            val wide = leaf.place.width * cos(leaf.open * PI.toFloat() / 2)
            if (wide < 1f) return@Canvas
            val high = leaf.place.height
            val shine = sin(leaf.open * PI.toFloat())
            // What falls out of a book that opens.
            if (look.now.dark) with(halo) { draw(Offset(leaf.place.left + wide / 2, leaf.place.center.y), high * 0.34f, high * 0.7f, glow.copy(alpha = 0.6f * shine)) }
            drawShadow(Rect(leaf.place.left, leaf.place.top, leaf.place.left + wide, leaf.place.bottom), 0.5f * (1f - leaf.open))
            val at = IntOffset(leaf.place.left.roundToInt(), leaf.place.top.roundToInt())
            val to = IntSize(wide.roundToInt().coerceAtLeast(1), high.roundToInt().coerceAtLeast(1))
            // Covers have proportions of their own: what does not fit is cut off at both sides, as everywhere.
            val slope = high / leaf.place.width
            val part = if (shown.height.toFloat() / shown.width > slope) IntSize(shown.width, (shown.width * slope).roundToInt()) else IntSize((shown.height / slope).roundToInt(), shown.height)
            drawImage(shown, IntOffset((shown.width - part.width) / 2, (shown.height - part.height) / 2), part, at, to)
            if (leaf.open > 0f) drawRect(Color.Black.copy(alpha = 0.55f * leaf.open), Offset(at.x.toFloat(), at.y.toFloat()), Size(to.width.toFloat(), to.height.toFloat()))
        }
    }
}

/** The shadow of a thing that hangs in the air: a few steps are enough, it is seen for half a second. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawShadow(of: Rect, strength: Float) {
    if (strength <= 0.01f) return
    val far = of.width * 0.09f
    val steps = 6
    for (step in steps downTo 1) {
        val out = far * step / steps
        drawRoundRect(Color.Black.copy(alpha = strength / steps * 0.9f), Offset(of.left - out, of.top - out + far * 0.5f), Size(of.width + out * 2, of.height + out * 2), CornerRadius(out + 4f))
    }
}
