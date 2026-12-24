package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.math.sqrt

// Where everything stands in the library, for every screen: plain numbers in dp, counted from the upper left corner of the window.
// The sky, the shelf and the books that fly between them all ask this one frame, so they always agree.

/** How the scene is composed. */
enum class Scene {
    /** A tablet that lies, a wide window: words at the left of the orbit, neighbours at its right, the shelf below. */
    Wide,
    /** A tablet held upright: the orbit in the middle, words under it, neighbours at both sides. */
    Tall,
    /** A phone held upright. */
    Phone,
    /** A phone that lies: the sky at the left, the shelf at the right. */
    Low,
}

@Immutable
data class Box(val left: Float, val top: Float, val right: Float, val bottom: Float) {
    val width: Float get() = right - left
    val height: Float get() = bottom - top
    val x: Float get() = (left + right) / 2
    val y: Float get() = (top + bottom) / 2
    fun touches(other: Box): Boolean = left < other.right && other.left < right && top < other.bottom && other.top < bottom
}

/** The edge of the ground: a piece of a very large circle, `low` at both sides of its box and `rise` higher in the middle. */
@Immutable
data class Bow(val left: Float, val right: Float, val low: Float, val rise: Float) {
    private val half = (right - left) / 2
    private val radius = (half * half + rise * rise) / (2 * rise)
    val top: Float get() = low - rise
    fun y(x: Float): Float {
        val away = (x - (left + right) / 2).coerceIn(-radius, radius)
        return low - rise + radius - sqrt(radius * radius - away * away)
    }
}

/** What the system covers at the edges, in dp. */
@Immutable
data class Edges(val left: Float = 0f, val top: Float = 0f, val right: Float = 0f, val bottom: Float = 0f)

@Immutable
data class Frame(
    val scene: Scene, val width: Float, val height: Float, val edges: Edges, /** Margin at both sides, for words and buttons. */ val side: Float,
    /** The upper bar with its buttons. */
    val bar: Box,
    /** The orbit of the open book: its middle and its radius; ticks and halo reach further out. */
    val x: Float, val y: Float, val r: Float,
    /** The cover in it. */
    val cover: Box,
    /** The radius of the orbit of the neighbours, and the angles under which they stand there, from the top clockwise. */
    val outer: Float, val planets: List<Float>, val planet: Pair<Float, Float>,
    /** Room for the name of the open book, its chapter, its minutes and the buttons. */
    val words: Box, val centred: Boolean,
    /** The edge of the ground with today on it. */
    val horizon: Bow,
    /** The shelf: its floor, on which the books stand, is `floor`; the tallest book is `tall` high. Under the floor stand signs and names. */
    val shelf: Box, val floor: Float, val tall: Float,
    /** Groups, filters and order; without height on a very small screen: there they are behind a button of the bar. */
    val tools: Box,
) {
    /** A point at an angle from the top, clockwise, `out` further from the middle than the orbit. */
    fun onOrbit(share: Float, out: Float = 0f): Pair<Float, Float> = around(share * 360f, r + out)
    fun around(degrees: Float, radius: Float): Pair<Float, Float> {
        val angle = degrees / 180.0 * PI
        return (x + radius * sin(angle)).toFloat() to (y - radius * cos(angle)).toFloat()
    }
    fun planetAt(index: Int): Pair<Float, Float> = around(planets[index], outer)
}

/** The hours of the day hang so far down from the horizon: no book may reach up to them. */
const val HOURS = 25f

/** Height of the signs and of the names of groups under the floor. */
const val SIGNS = 26f
const val NAMES = 24f

/** The proportions of a cover. */
private const val SLOPE = 1.5f

/** So much of the circle a cover takes, corner to corner. */
private const val FILLS = 0.81f

private fun coverIn(x: Float, y: Float, r: Float): Box {
    val wide = 2 * r * FILLS / hypot(1f, SLOPE)
    return Box(x - wide / 2, y - wide * SLOPE / 2, x + wide / 2, y + wide * SLOPE / 2)
}

/**
 * The frame for a window of this size. `letters` is how much larger than usual the system shows words: they need more room then, and the
 * orbit gives it.
 */
fun frameOf(width: Float, height: Float, edges: Edges = Edges(), letters: Float = 1f): Frame {
    val w = width - edges.left - edges.right
    val h = height - edges.top - edges.bottom
    val scene = when {
        w >= 840f && h >= 540f && w > h -> Scene.Wide
        w > h -> Scene.Low
        w >= 600f -> Scene.Tall
        else -> Scene.Phone
    }
    val grow = letters.coerceIn(1f, 1.5f)
    return when (scene) {
        Scene.Wide -> wide(width, height, w, h, edges, grow)
        Scene.Low -> low(width, height, w, h, edges, grow)
        else -> upright(scene, width, height, w, h, edges, grow)
    }
}

private fun wide(width: Float, height: Float, w: Float, h: Float, edges: Edges, grow: Float): Frame {
    val side = if (w >= 1100f) 36f else 28f
    val bar = Box(edges.left + side, edges.top, width - edges.right - side, edges.top + 60f)
    val tools = Box(edges.left + side, height - edges.bottom - 58f, width - edges.right - side, height - edges.bottom - 6f)
    val room = tools.top - bar.bottom
    val rise = 26f
    // The horizon in the middle of the window: a little more than half belongs to the sky.
    val top = bar.bottom + room * 0.535f
    // On the PC the orbit reaches up beside the bar; here its ticks end just under it.
    val r = minOf((top - bar.bottom) / 2 - 5f, w * 0.165f)
    val x = edges.left + w * 0.535f
    val y = top - r - 16f
    val outer = r * 1.95f
    val planet = r * 0.5f to r * 0.75f
    val floor = tools.top - SIGNS - NAMES + 2f
    return Frame(
        Scene.Wide, width, height, edges, side, bar, x, y, r, coverIn(x, y, r), outer, listOf(74f, 108f), planet,
        Box(edges.left + side, bar.bottom + 4f, x - r - 34f, top - 8f), false, Bow(0f, width, top + rise, rise),
        Box(0f, top, width, tools.top), floor, (floor - top - rise * 0.26f - HOURS).coerceAtMost(340f), tools,
    )
}

private fun upright(scene: Scene, width: Float, height: Float, w: Float, h: Float, edges: Edges, grow: Float): Frame {
    val phone = scene == Scene.Phone
    val small = phone && h < 700f
    val side = if (phone) 20f else 36f
    val bar = Box(edges.left + (if (phone) 12f else side), edges.top, width - edges.right - (if (phone) 6f else side), edges.top + if (phone) 54f else 64f)
    val foot = height - edges.bottom
    val tools = if (small) Box(edges.left, foot, width - edges.right, foot)
    else Box(edges.left + (if (phone) 0f else side), foot - (if (phone) 52f else 62f), width - edges.right - (if (phone) 0f else side), foot - if (phone) 4f else 8f)
    val names = if (small) 0f else NAMES
    val rise = if (phone) 13f else 24f
    val ticks = if (phone) 15f else 20f
    // The words keep what they need, the orbit and the shelf share the rest.
    // Very large letters on a very small screen may not push the shelf off it.
    val words = ((if (small) 164f else if (phone) 206f else 262f) * (1f + (grow - 1f) * 0.8f)).coerceAtMost(h * 0.38f)
    val rest = tools.top - bar.bottom - words - ticks * 2 - rise - SIGNS - names - (if (small) 28f else if (phone) 34f else 54f)
    val r = (rest * if (phone) 0.335f else 0.31f).coerceIn(if (small) 50f else 66f, w * if (phone) 0.34f else 0.29f)
    val x = edges.left + w / 2
    val y = bar.bottom + ticks + r - if (phone) 4f else 0f
    val outer = w / 2 - if (phone) 8f else r * 0.16f
    val planet = r * 0.5f to r * 0.75f
    val place = Box(edges.left + side, y + r + ticks, width - edges.right - side, y + r + ticks + words)
    val low = place.bottom + rise + if (small) 20f else if (phone) 26f else 34f
    val floor = tools.top - SIGNS - names - if (small) 2f else 4f
    return Frame(
        scene, width, height, edges, side, bar, x, y, r, coverIn(x, y, r), outer, listOf(270f, 90f), planet, place, true, Bow(0f, width, low, rise),
        Box(0f, low - rise, width, tools.top), floor, (floor - low + rise * 0.74f - HOURS).coerceIn(56f, 330f), tools,
    )
}

private fun low(width: Float, height: Float, w: Float, h: Float, edges: Edges, grow: Float): Frame {
    val side = 16f
    val split = edges.left + w * 0.58f
    val bar = Box(edges.left + side, edges.top, width - edges.right - 8f, edges.top + 48f)
    val rise = 12f
    val top = height - edges.bottom - 40f
    val r = minOf((top - bar.bottom - 22f) / 2, w * 0.122f)
    val x = edges.left + side + r + 14f
    val y = bar.bottom + 8f + (top - bar.bottom - 8f) / 2
    val tools = Box(split + 14f, height - edges.bottom - 48f, width - edges.right - 8f, height - edges.bottom - 2f)
    val floor = tools.top - SIGNS - NAMES + 6f
    return Frame(
        Scene.Low, width, height, edges, side, bar, x, y, r, coverIn(x, y, r), r * 1.9f, emptyList(), r * 0.5f to r * 0.75f,
        Box(x + r + 26f, bar.bottom + 4f, split - 6f, top - 4f), false, Bow(0f, split, top + rise, rise),
        Box(split, bar.bottom + 6f, width, height), floor, (floor - bar.bottom - 22f).coerceIn(56f, 330f), tools,
    )
}
