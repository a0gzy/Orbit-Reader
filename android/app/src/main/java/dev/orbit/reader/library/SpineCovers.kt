package dev.orbit.reader.library

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.util.LruCache
import dev.orbit.reader.look.CoverMeasure
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// The pictures of the shelf: a piece of a cover for a spine, a whole one for a book that is pulled out or lies in the grid. They are cut
// beside the main thread, exactly as large as they are seen, and the latest are kept.

/** A piece of a picture, in its own pixels. */
internal data class Piece4(val left: Int, val top: Int, val right: Int, val bottom: Int)

/** The part of a cover that a spine shows: the busiest window of it, widened to the shape of the strip. */
internal fun stripOf(coverWide: Int, coverHigh: Int, measure: CoverMeasure?, wide: Float, high: Float): Piece4 {
    val (left, top, size) = if (measure == null) Triple(0.24f, 0.24f, 0.52f) else Triple(measure.left, measure.top, measure.size)
    // The window has the shape 2:3 on a cover taken as 2:3.
    val whole = maxOf(wide / size, high / size / 1.5f)
    val partWide = (wide / whole).coerceAtMost(1f)
    val partHigh = (high / (whole * 1.5f)).coerceAtMost(1f)
    val x = (left + (size - partWide) / 2).coerceIn(0f, 1f - partWide)
    val y = (top + (size - partHigh) / 2).coerceIn(0f, 1f - partHigh)
    val from = (x * coverWide).roundToInt() to (y * coverHigh).roundToInt()
    return Piece4(from.first, from.second, from.first + (partWide * coverWide).roundToInt().coerceAtLeast(1), from.second + (partHigh * coverHigh).roundToInt().coerceAtLeast(1))
}

/** The middle of a cover in the shape 2:3; what does not fit is cut off at both sides. */
internal fun wholeOf(coverWide: Int, coverHigh: Int): Piece4 =
    if (coverHigh * 2 > coverWide * 3) ((coverHigh - coverWide * 3 / 2) / 2).let { Piece4(0, it, coverWide, coverHigh - it) }
    else ((coverWide - coverHigh * 2 / 3) / 2).let { Piece4(it, 0, coverWide - it, coverHigh) }

internal object SpineCovers {
    // Three views of the shelf and three of the grid have to go in, on a sharp screen, too: the pictures of the next books are cut beforehand.
    private val strips = object : LruCache<String, Bitmap>(10 shl 20) {
        override fun sizeOf(key: String, value: Bitmap) = value.byteCount
    }
    private val covers = object : LruCache<String, Bitmap>(34 shl 20) {
        override fun sizeOf(key: String, value: Bitmap) = value.byteCount
    }
    private val readers = Dispatchers.IO.limitedParallelism(3)

    private fun nameOf(path: String, wide: Int, high: Int) = "$wide $high $path"

    /** What was cut before is there at once. */
    fun knownStrip(path: String?, wide: Int, high: Int): Bitmap? = path?.let { strips[nameOf(it, wide, high)] }
    fun knownCover(path: String?, wide: Int): Bitmap? = path?.let { covers[nameOf(it, wide, wide * 3 / 2)] }

    suspend fun strip(path: String, measure: CoverMeasure?, wide: Int, high: Int): Bitmap? = knownStrip(path, wide, high) ?: withContext(readers) {
        cut(path, wide, high) { stripOf(it.width, it.height, measure, wide.toFloat(), high.toFloat()) }?.also { strips.put(nameOf(path, wide, high), it) }
    }

    suspend fun cover(path: String, wide: Int): Bitmap? = knownCover(path, wide) ?: withContext(readers) {
        cut(path, wide, wide * 3 / 2) { wholeOf(it.width, it.height) }?.also { covers.put(nameOf(path, wide, wide * 3 / 2), it) }
    }

    private fun cut(path: String, wide: Int, high: Int, piece: (Bitmap) -> Piece4): Bitmap? {
        if (wide <= 0 || high <= 0) return null
        var picture = runCatching { thumbnail(path) }.getOrNull() ?: return null
        var (left, top, right, bottom) = piece(picture)
        // Halved step by step: at one stroke fine lines and letters would come out jagged.
        while (right - left >= wide * 2 && bottom - top >= high * 2 && picture.width > 3 && picture.height > 3) {
            picture = Bitmap.createScaledBitmap(picture, picture.width / 2, picture.height / 2, true)
            left /= 2; top /= 2; right /= 2; bottom /= 2
        }
        val out = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888)
        Canvas(out).drawBitmap(picture, Rect(left, top, right, bottom), RectF(0f, 0f, wide.toFloat(), high.toFloat()), Paint(Paint.FILTER_BITMAP_FLAG))
        return out
    }
}
