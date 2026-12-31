package dev.orbit.reader.reader

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PointF
import android.graphics.Shader
import dev.orbit.reader.data.TurnStyle
import kotlin.math.abs
import kotlin.math.hypot

/**
 * Draws the screen while a page turns.
 *
 * `shift` is how far the turn has gone, in pixels: negative while turning
 * forward (towards `next`), positive while turning back, from 0 to the width
 * of the screen. `touchY` is the height of the finger, which tilts the curl.
 * `draw` paints one screen (text and pictures) on an empty canvas; the page
 * background is painted here.
 */
class PageTurn(private val fill: Paint) {
    private val paper = fill.color
    private val shade = Paint(Paint.ANTI_ALIAS_FLAG)
    private val flap = Paint(Paint.ANTI_ALIAS_FLAG)
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.2f
        color = Color.argb(60, 0, 0, 0)
    }

    fun draw(
        canvas: Canvas,
        style: TurnStyle,
        shift: Float,
        width: Float,
        height: Float,
        touchY: Float,
        current: Screen?,
        next: Screen?,
        previous: Screen?,
        draw: (Canvas, Screen) -> Unit,
    ) {
        fun page(screen: Screen?, dx: Float = 0f, dy: Float = 0f, alpha: Int = 255) {
            screen ?: return
            canvas.save()
            canvas.translate(dx, dy)
            canvas.clipRect(0f, 0f, width, height)
            if (alpha < 255) canvas.saveLayerAlpha(0f, 0f, width, height, alpha)
            canvas.drawRect(0f, 0f, width, height, fill)
            draw(canvas, screen)
            if (alpha < 255) canvas.restore()
            canvas.restore()
        }
        val neighbour = if (shift < 0f) next else previous
        if (shift == 0f || width <= 0f || height <= 0f || neighbour == null || style == TurnStyle.None) {
            page(current)
            return
        }
        val progress = (abs(shift) / width).coerceIn(0f, 1f)
        if (progress >= 1f) return page(neighbour)
        when (style) {
            TurnStyle.None -> page(current)
            TurnStyle.Slide -> {
                page(current, shift)
                if (shift < 0f) page(next, shift + width) else page(previous, shift - width)
            }
            TurnStyle.Fade -> {
                page(current)
                page(neighbour, alpha = (progress * 255).toInt())
            }
            TurnStyle.Cover, TurnStyle.Lift -> {
                val vertical = style == TurnStyle.Lift
                val extent = if (vertical) height else width
                val offset = sheetOffset(shift, width, extent)
                val seam = extent + offset
                val top = if (shift < 0f) current else previous
                val below = if (shift < 0f) next else current
                canvas.save()
                if (vertical) canvas.clipRect(0f, seam, width, height) else canvas.clipRect(seam, 0f, width, height)
                page(below)
                val reach = minOf(width, height) * 0.058f
                val startX = if (vertical) 0f else seam
                val startY = if (vertical) seam else 0f
                val strength = (minOf(progress, 1f - progress) * 9f).coerceAtMost(1f)
                shade.shader = LinearGradient(startX, startY, if (vertical) 0f else seam + reach, if (vertical) seam + reach else 0f,
                    Color.argb((92 * strength).toInt(), 0, 0, 0), Color.TRANSPARENT, Shader.TileMode.CLAMP)
                canvas.drawRect(startX, startY, width, height, shade)
                canvas.restore()
                if (vertical) page(top, dy = offset) else page(top, dx = offset)
            }
            TurnStyle.Curl -> {
                if (shift < 0f) {
                    // The current page lifts from its right edge and uncovers the next one.
                    curl(canvas, width, height, touchY, (-shift / width).coerceIn(0f, 1f),
                        { page(current) }, { page(next) })
                } else {
                    // Going back the previous page comes down over the current one.
                    curl(canvas, width, height, touchY, (1f - shift / width).coerceIn(0f, 1f),
                        { page(previous) }, { page(current) })
                }
            }
        }
    }

    /**
     * A page curl: the corner of the top page is pulled to the left; the part
     * past the fold shows its back, the page below appears where it lifted.
     */
    private fun curl(
        canvas: Canvas,
        width: Float,
        height: Float,
        touchY: Float,
        progress: Float,
        top: () -> Unit,
        below: () -> Unit,
    ) {
        if (progress <= 0f) {
            top()
            return
        }
        if (progress >= 1f) {
            below()
            return
        }
        // The corner nearest to the finger is the one being pulled.
        val corner = PointF(width, if (touchY < height / 2) 0f else height)
        val reach = touchY.coerceIn(0f, height)
        // A finger near the middle lifts the whole edge (an almost upright
        // fold); near the top or the bottom it pulls the corner.
        val tilt = (abs(reach - height / 2f) / (height / 2f)).coerceIn(0f, 1f)
        val pulled = PointF(
            width - progress * 2f * width,
            corner.y + (reach - corner.y) * 0.3f * tilt * (1f - progress * 0.5f),
        )
        val mid = PointF((corner.x + pulled.x) / 2f, (corner.y + pulled.y) / 2f)
        val dx = pulled.x - corner.x
        val dy = pulled.y - corner.y
        val length = hypot(dx, dy).coerceAtLeast(0.001f)
        val nx = dx / length
        val ny = dy / length
        // Signed distance from the fold: negative on the side of the corner.
        fun side(x: Float, y: Float) = (x - mid.x) * nx + (y - mid.y) * ny
        val rect = listOf(PointF(0f, 0f), PointF(width, 0f), PointF(width, height), PointF(0f, height))
        val kept = clip(rect) { side(it.x, it.y) >= 0f }
        val lifted = clip(rect) { side(it.x, it.y) < 0f }
        val back = lifted.map {
            val d = side(it.x, it.y)
            PointF(it.x - 2 * d * nx, it.y - 2 * d * ny)
        }

        below()
        // Shadow of the lifted page on the one below, along the fold.
        if (lifted.size >= 3) {
            canvas.save()
            canvas.clipPath(path(lifted))
            val reachShadow = (length * 0.25f).coerceAtLeast(12f).coerceAtMost(width * 0.08f)
            shade.shader = LinearGradient(
                mid.x, mid.y, mid.x - nx * reachShadow, mid.y - ny * reachShadow,
                Color.argb(110, 0, 0, 0), Color.TRANSPARENT, Shader.TileMode.CLAMP
            )
            canvas.drawRect(0f, 0f, width, height, shade)
            canvas.restore()
        }
        if (kept.size >= 3) {
            canvas.save()
            canvas.clipPath(path(kept))
            top()
            canvas.restore()
        }
        if (back.size >= 3) {
            // The back of the page: plain paper, lit at the fold and darker at the edge.
            val outline = path(back)
            canvas.save()
            canvas.clipPath(outline)
            val far = back.maxOf { side(it.x, it.y) }.coerceAtLeast(1f)
            flap.shader = LinearGradient(
                mid.x, mid.y, mid.x + nx * far, mid.y + ny * far,
                intArrayOf(mix(paper, Color.WHITE, 0.25f), mix(paper, Color.GRAY, 0.18f), mix(paper, Color.BLACK, 0.2f)),
                floatArrayOf(0f, 0.6f, 1f), Shader.TileMode.CLAMP
            )
            canvas.drawPaint(flap)
            // The text shows through the paper from the other side, mirrored and faint.
            val along = mid.x * nx + mid.y * ny
            val mirror = android.graphics.Matrix().apply {
                setValues(
                    floatArrayOf(
                        1 - 2 * nx * nx, -2 * nx * ny, 2 * along * nx,
                        -2 * nx * ny, 1 - 2 * ny * ny, 2 * along * ny,
                        0f, 0f, 1f,
                    )
                )
            }
            canvas.saveLayerAlpha(0f, 0f, width, height, 24)
            canvas.concat(mirror)
            top()
            canvas.restore()
            canvas.restore()
            canvas.drawPath(outline, edge)
            // Shadow of the flap on the page it lies on.
            canvas.save()
            canvas.clipPath(path(kept))
            shade.shader = LinearGradient(
                mid.x, mid.y, mid.x + nx * 18f, mid.y + ny * 18f,
                Color.argb(70, 0, 0, 0), Color.TRANSPARENT, Shader.TileMode.CLAMP
            )
            canvas.drawPath(outline, shade)
            canvas.restore()
        }
    }

    private fun path(points: List<PointF>) = Path().apply {
        moveTo(points[0].x, points[0].y)
        for (i in 1 until points.size) lineTo(points[i].x, points[i].y)
        close()
    }

    /** The part of a convex polygon on one side of a straight line. */
    private fun clip(polygon: List<PointF>, inside: (PointF) -> Boolean): List<PointF> {
        val out = ArrayList<PointF>()
        for (i in polygon.indices) {
            val a = polygon[i]
            val b = polygon[(i + 1) % polygon.size]
            val ina = inside(a)
            val inb = inside(b)
            if (ina) out += a
            if (ina != inb) {
                // Bisect along the edge for the crossing point.
                var lo = 0f
                var hi = 1f
                repeat(24) {
                    val t = (lo + hi) / 2
                    val p = PointF(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
                    if (inside(p) == ina) lo = t else hi = t
                }
                out += PointF(a.x + (b.x - a.x) * lo, a.y + (b.y - a.y) * lo)
            }
        }
        return out
    }

    private fun mix(a: Int, b: Int, t: Float): Int = Color.rgb(
        (Color.red(a) + (Color.red(b) - Color.red(a)) * t).toInt(),
        (Color.green(a) + (Color.green(b) - Color.green(a)) * t).toInt(),
        (Color.blue(a) + (Color.blue(b) - Color.blue(a)) * t).toInt(),
    )
}

/** Forward and back trace the same path. Input is always measured in screen widths. */
internal fun sheetOffset(shift: Float, width: Float, extent: Float): Float {
    val progress = (abs(shift) / width).coerceIn(0f, 1f)
    return -extent * if (shift < 0f) progress else 1f - progress
}
