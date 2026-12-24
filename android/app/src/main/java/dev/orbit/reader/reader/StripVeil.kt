package dev.orbit.reader.reader

import android.graphics.Canvas
import android.graphics.Paint
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.between
import dev.orbit.reader.look.soft
import kotlin.math.roundToInt

// What comes over the page covers whole lines of it and never cuts one through its letters. The lines under it sink into the page itself, into
// its own cloth or paper; the last ones before the horizon grow pale, each of them evenly. The text stays where it is.

/** A column of text in the window, in pixels: from `left` to `right` everything belongs to it, its margins too. */
@Immutable
internal class TextColumn(
    val pages: ChapterPages, val left: Float, val right: Float,
    /** Where it begins and ends in the window. */
    val top: Float, val bottom: Float,
    /** The height of the chapter that is seen at its top, and the one with which it ends. */
    val from: () -> Float, val to: Float,
)

/** The columns of a page or of two pages beside each other, or of the text that is scrolled by so much. */
internal fun columnsOf(screen: Screen, left: Float, top: Float, gutter: Float, width: Float, scrolled: (() -> Float)?): List<TextColumn> {
    val pages = screen.chapter
    if (scrolled != null) return listOf(TextColumn(pages, 0f, width, top, top + pages.style.pageHeight, scrolled, pages.height.toFloat()))
    val step = pages.style.pageWidth + gutter
    return (0 until screen.columns).mapNotNull { column ->
        val page = screen.left + column
        if (page !in 0 until pages.pageCount) return@mapNotNull null
        val from = heightOf(pages.pageStart(page), pages.height) { pages.offsetAtY(it.toFloat()) }
        val to = if (page + 1 < pages.pageCount) heightOf(pages.pageStart(page + 1), pages.height) { pages.offsetAtY(it.toFloat()) } else pages.height
        val begins = if (column == 0) 0f else left + column * step - gutter / 2
        val ends = if (column == screen.columns - 1) width else left + (column + 1) * step - gutter / 2
        TextColumn(pages, begins, ends, top, top + (to - from), { from.toFloat() }, to.toFloat())
    }
}

/** The first height at which this place or a later one stands. `placeAt` only grows. */
internal fun heightOf(place: Int, height: Int, placeAt: (Int) -> Int): Int {
    if (placeAt(0) >= place) return 0
    var before = 0
    var there = height
    while (there - before > 1) {
        val middle = (before + there) ushr 1
        if (placeAt(middle) >= place) there = middle else before = middle
    }
    return there
}

/**
 * Finds the line that stands at a height of the chapter. The pages tell only which place is where, and that is enough: a line ends where the
 * place becomes another one. Nothing is made anew here, it is asked in every frame of a movement.
 */
internal class LineFinder {
    var top = 0
        private set
    var bottom = 0
        private set

    fun find(y: Int, height: Int, most: Int, placeAt: (Int) -> Int) {
        val at = y.coerceIn(0, (height - 1).coerceAtLeast(0))
        val place = placeAt(at)
        var other = (at - most).coerceAtLeast(0)
        var same = at
        if (placeAt(other) == place) same = other
        while (same - other > 1) {
            val middle = (same + other) ushr 1
            if (placeAt(middle) == place) same = middle else other = middle
        }
        top = same
        same = at
        other = minOf(at + most, height)
        if (other < height && placeAt(other) == place) same = other
        while (other - same > 1) {
            val middle = (same + other) ushr 1
            if (placeAt(middle) == place) same = middle else other = middle
        }
        bottom = maxOf(other, same)
    }
}

/** So far over the horizon the lines begin to grow pale, in dp. */
private const val DUSK = 74f

/** A line that is higher than this is a picture. It is not taken away as a whole, only what lies under something. */
private const val TALL = 110f

/**
 * How much of a line has sunk into the page under the upper line, 0 to 1. `below`: so far below the edge its box begins, in dp; its letters
 * begin a little lower. Text that is scrolled passes the edge softly, on a page that stands a line is there or not: one right under the words
 * of the upper line would read like their third row.
 */
internal fun sunkAbove(below: Float, scrolls: Boolean): Float = if (scrolls) 1f - soft(below, 3f, 22f) else if (below < 5f) 1f else 0f

/** The same over the horizon. `above`: so far over the things that stand on it its letters end. */
internal fun sunkBelow(above: Float, pale: Float, scrolls: Boolean): Float = when {
    above < 0f && !scrolls || above < -16f -> 1f
    above < 0f -> between(pale, 1f, soft(-above, 0f, 16f))
    else -> pale * (1f - soft(above, 6f, DUSK))
}

/** How far a line is gone while the ground rises: those that lie lowest go first and come back last. `deep` is its depth under the edge, 0 to 1. */
internal fun risen(at: Float, deep: Float): Float = (1f - deep.coerceIn(0f, 1f)).let { reached -> soft(at, reached * 0.55f, reached * 0.55f + 0.4f) }

/**
 * Takes the lines away over which the menu lies. `high` is the lower edge of the upper line, in dp. It moves nothing and hears nothing, and it is
 * drawn anew only while the menu comes or goes, or while the text is scrolled under it.
 */
@Composable
internal fun PageVeil(state: StripState, frame: StripFrame, high: Float, ground: PageGround, columns: List<TextColumn>, scrolls: Boolean) {
    val eink = LocalLook.current.goal.eink
    val paint = remember(ground) { Paint(ground.fill) }
    val line = remember { LineFinder() }
    // The lines of a heading are half as high again as those of the text.
    val heading = remember(columns) { columns.firstOrNull()?.pages?.style?.let { usualLine(it) * 1.28f } ?: 0f }
    Spacer(Modifier.fillMaxSize().drawBehind {
        val dp = density
        val above = soft(state.top.at, 0.1f, 0.8f)
        val below = state.arc.at
        if (above <= 0f && below <= 0f) return@drawBehind
        val edge = high * dp
        val ends = (if (eink) frame.rule - 3f else frame.ends) * dp
        drawIntoCanvas { canvas ->
            val native = canvas.nativeCanvas
            fun cover(left: Float, top: Float, right: Float, bottom: Float, strength: Float) {
                if (strength <= 0.004f || bottom <= top) return
                paint.alpha = (255 * strength).roundToInt().coerceIn(0, 255)
                native.drawRect(left, top, right, bottom, paint)
            }
            // The running head goes with the first lines, the foot of the page before the last ones: the ground comes from there.
            columns.minOfOrNull { it.top }?.let { cover(0f, 0f, size.width, it, above) }
            columns.maxOfOrNull { it.bottom }?.let { cover(0f, it, size.width, size.height, risen(below, 1f)) }
            for (column in columns) {
                val pages = column.pages
                val from = column.from()
                val spacing = pages.style.lineSpacing.coerceAtLeast(1f)
                val most = pages.style.pageHeight * 2
                /** Every line between two heights of the window, with the place where its letters end. */
                fun each(first: Float, last: Float, line: LineFinder, what: (top: Float, foot: Float, bottom: Float) -> Unit) {
                    var y = maxOf(from + first - column.top, from)
                    val end = minOf(from + last - column.top, column.to)
                    while (y < end) {
                        line.find(y.toInt(), pages.height, most) { pages.offsetAtY(it.toFloat()) }
                        val top = line.top - from + column.top
                        val bottom = line.bottom - from + column.top
                        // Between two lines there is air, and all of it belongs to the upper one.
                        val foot = if (line.bottom >= pages.height) bottom else top + (bottom - top) / spacing
                        what(maxOf(top, column.top), foot, bottom)
                        y = maxOf(line.bottom.toFloat(), y + 1f)
                    }
                }
                // The upper line tells the name of the chapter: a heading whose first line lies under it goes as a whole.
                var going = false
                if (above > 0f) each(0f, edge + if (scrolls) 28f * dp else size.height / 3, line) { top, foot, bottom ->
                    val large = bottom - top > heading
                    if (foot - top > TALL * dp) {
                        cover(column.left, top, column.right, edge, above)
                        native.fade(paint, column.left, column.right, maxOf(top, edge), minOf(bottom, edge + 26f * dp), above, 0f)
                        going = false
                    } else {
                        val gone = sunkAbove((top - edge) / dp, scrolls)
                        going = large && !scrolls && (gone > 0f || going)
                        cover(column.left, top, column.right, bottom, if (going) above else above * gone)
                    }
                }
                if (below > 0f) each(ends - (DUSK + 60f) * dp, minOf(size.height, column.bottom), line) { top, foot, bottom ->
                    val deep = (foot - ends) / (size.height - ends)
                    val gone = risen(below, deep)
                    if (foot - top > TALL * dp) {
                        val soft = maxOf(top, ends - 40f * dp)
                        native.fade(paint, column.left, column.right, soft, minOf(ends, bottom), 0f, gone)
                        cover(column.left, maxOf(ends, top), column.right, bottom, gone)
                    } else cover(column.left, top, column.right, bottom, gone * sunkBelow((ends - foot) / dp, ground.pale, scrolls && !eink))
                }
            }
        }
    })
}

/** The height of a line of text in these letters, in pixels. */
private fun usualLine(style: PageStyle): Float = Paint().run {
    typeface = Fonts.typeface(style.font)
    textSize = style.textSize
    fontMetrics.let { it.descent - it.ascent }
} * style.lineSpacing

/** From one strength to another, in fine steps of the same ground: a gradient would have no cloth in it. */
private fun Canvas.fade(paint: Paint, left: Float, right: Float, top: Float, bottom: Float, from: Float, to: Float) {
    var y = top
    while (y < bottom) {
        val next = minOf(y + 2f, bottom)
        paint.alpha = (255 * between(from, to, (y - top) / (bottom - top).coerceAtLeast(1f))).roundToInt().coerceIn(0, 255)
        drawRect(left, y, right, next, paint)
        y = next
    }
}
