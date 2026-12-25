package dev.orbit.reader.settings

import androidx.compose.runtime.Immutable
import dev.orbit.reader.say.t
import kotlin.math.min

// Where the text stands on the screen while somebody reads, which piece of the book the living page shows, and from where it is looked at. Without
// Android.

/** The screen of the reader in dp, with the same numbers as in ReaderScreen: what is seen in the settings is what will be read. */
@Immutable
internal data class PageFrame(
    val width: Float, val height: Float, val columns: Int,
    /** Margins at both sides, above and below, and between the two pages. */
    val side: Float, val top: Float, val foot: Float, val gutter: Float,
    /** The text of one page. */
    val wide: Float, val high: Float,
) {
    fun left(column: Int): Float = side + column * (wide + gutter)

    /** The line of the book lies under the clock: only a margin that has room for both gets it. */
    val lined: Boolean get() = foot >= 40f
}

/** `roomy`: the margins of a large screen, also for a page of it that is shown narrower than it is. */
internal fun pageFrame(
    width: Float, height: Float, spread: Boolean, scroll: Boolean, margins: Float, gutter: Float, topBottom: Float, roomy: Boolean = width >= 600f,
): PageFrame {
    val columns = if (width >= SPREAD && width > height && spread && !scroll) 2 else 1
    val side = (if (roomy) 44f else 22f) * margins
    val between = 56f * gutter
    val top = 46f * topBottom
    val foot = FOOT * topBottom
    val wide = (width - 2 * side - between * (columns - 1)) / columns
    return PageFrame(width, height, columns, side, top, foot, between, wide.coerceAtLeast(40f), (height - top - foot).coerceAtLeast(40f))
}

private const val FOOT = 42f

/** Whether the margin below, set so, leaves room for the line of the book. */
internal fun lineFits(topBottom: Float): Boolean = FOOT * topBottom >= 40f

/** So wide has a screen to be that two pages lie on it. */
internal const val SPREAD = 840f

/**
 * The page that is shown as a sheet in a room of this size. Where two lie side by side it is one of them as it is; a page that would have to be made
 * too small for its letters to be read gets narrower instead: its lines break elsewhere then, everything else about it is true.
 */
internal fun sheetFrame(real: PageFrame, wide: Float, high: Float, narrow: (Float, Float) -> PageFrame): PageFrame =
    if (real.columns == 2 || min(wide / real.width, high / real.height) >= LEAST) real else narrow(min(real.width, wide / GOOD), min(real.height, high / GOOD))

/** Smaller than this nobody likes to read the letters of a page, so large they are seen well. */
private const val LEAST = 0.62f
private const val GOOD = 0.72f

/**
 * A piece of the screen and where it lies in the window of the living page, all in dp: what of the page is seen (`left` to `bottom`), its upper left
 * corner in the window (`x`, `y`), and how large it is there.
 */
@Immutable
internal data class Sight(val left: Float, val top: Float, val right: Float, val bottom: Float, val x: Float, val y: Float, val scale: Float) {
    val wide: Float get() = (right - left) * scale
    val high: Float get() = (bottom - top) * scale

    /** On the way to another one of the same page: the paper goes straight from place to place in the window, and never out of it. */
    fun towards(to: Sight, share: Float): Sight {
        if (share <= 0f) return this
        if (share >= 1f) return to
        fun mid(a: Float, b: Float) = a + (b - a) * share
        val size = mid(scale, to.scale)
        val (l, t) = mid(left, to.left) to mid(top, to.top)
        return Sight(l, t, l + mid(wide, to.wide) / size, t + mid(high, to.high) / size, mid(x, to.x), mid(y, to.y), size)
    }

    companion object {
        /** As large as it will be, from edge to edge of a phone: the page goes on below. */
        fun close(frame: PageFrame, wide: Float, high: Float) = Sight(0f, 0f, min(frame.width, wide), min(frame.height, high), 0f, 0f, 1f)

        /** One whole page; of two that lie side by side the left one, with its half of the margin between them. */
        fun sheet(frame: PageFrame, wide: Float, high: Float) = fitted(if (frame.columns == 2) frame.width / 2 else frame.width, frame.height, wide, high, 0f)

        /** The whole screen like a small picture, with some air around it. */
        fun far(frame: PageFrame, wide: Float, high: Float, air: Float) = fitted(frame.width, frame.height, wide, high, air)

        private fun fitted(width: Float, height: Float, wide: Float, high: Float, air: Float): Sight {
            val scale = min((wide - 2 * air) / width, (high - 2 * air) / height).coerceAtLeast(0.01f)
            return Sight(0f, 0f, width, height, (wide - width * scale) / 2, (high - height * scale) / 2, scale)
        }
    }
}

/** A piece of a book for the living page: the name of its chapter, and paragraphs with an empty line between them, as the core gives them. */
internal data class Sample(
    val title: String, val text: String,
    /** It is the beginning of the chapter, with its heading. */
    val opens: Boolean = false,
    /** Where the chapter begins and ends in the book. */
    val from: Float = 0f, val to: Float = 0f,
    /** The title that is printed in the text; the book may have a better name for the chapter. */
    val heading: String = title,
)

/** The sign the core puts where a picture stands. */
private const val PICTURE = '\uFFFC'

/**
 * About `most` letters of a chapter from the paragraph on in which the reader is (`within`, a part of the chapter). Near its end the piece
 * begins earlier, so that the page is never half empty; pictures are left out. Null when the chapter has too little to show.
 */
internal fun sampleOf(title: String, text: String, within: Float, most: Int = 7000, least: Int = 1500): Sample? {
    class Piece(val at: Int, val words: String)
    val all = ArrayList<Piece>()
    var from = 0
    while (from <= text.length) {
        val end = text.indexOf('\n', from).let { if (it < 0) text.length else it }
        val words = text.substring(from, end).trim()
        if (words.isNotEmpty() && PICTURE !in words) all += Piece(from, words)
        from = end + 1
    }
    val sum = all.sumOf { it.words.length }
    if (sum < 300) return null
    val place = (text.length * within.coerceIn(0f, 1f)).toInt()
    var first = all.indexOfLast { it.at <= place }.coerceAtLeast(0)
    var rest = all.drop(first).sumOf { it.words.length }
    while (first > 0 && rest < min(least, sum)) rest += all[--first].words.length
    val out = StringBuilder()
    for (piece in all.drop(first)) {
        if (out.length >= most) break
        if (out.isNotEmpty()) out.append("\n\n")
        out.append(piece.words)
    }
    return Sample(title, out.toString(), first == 0)
}

/** What is shown as long as there is no book: a letter that tells what it is there for, long enough for two pages of small print. In the language of now. */
internal val OWN_SAMPLE: Sample get() = Sample(t("app.settings.page.letter.title"), t("app.settings.page.letter") + "\n\n" + t("app.settings.page.letter.more"))
