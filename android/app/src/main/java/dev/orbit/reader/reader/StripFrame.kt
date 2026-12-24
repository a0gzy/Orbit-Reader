package dev.orbit.reader.reader

import androidx.compose.runtime.Immutable

// Where the lower strip of the reader stands on every screen: plain numbers in dp, counted from the upper left corner of the window.
// From below: the bar with the buttons, the minutes beside it or above it, the percent under its lamp, the line with the book on it.

/** How the buttons of the bar look: a sign with its word beside it, or a small word under it. */
internal enum class BarForm { Wide, Narrow }

/** What the words and the buttons need, measured with the letters of the system. */
@Immutable
internal data class StripWants(
    /** The whole bar in both of its forms. */
    val wide: Float, val narrow: Float,
    /** Minutes with the words under them and the button beside them. */
    val corner: Float,
    /** How much larger than usual the system shows words. */
    val letters: Float = 1f,
)

/** What the system covers, in dp. */
@Immutable
internal data class Covered(val left: Float = 0f, val top: Float = 0f, val right: Float = 0f, val bottom: Float = 0f)

/** The way back is as high as this where it stands under the ring. */
internal const val BACK_HIGH = 26f

@Immutable
internal data class StripFrame(
    val width: Float, val height: Float,
    /** The horizon with the book on it, and the heights of its chapters. */
    val line: Horizon, val measures: Measures,
    /** The bar stands in the middle of this room. */
    val form: BarForm, val barLeft: Float, val barRight: Float, val barTop: Float, val barHigh: Float,
    /** The minutes stand at both sides of the bar, otherwise in a row above it. `side` is also the distance of the upper line from the edges. */
    val beside: Boolean, val wordsTop: Float, val wordsHigh: Float, val side: Float, val sideEnd: Float,
    /** Sizes of the percent, of the figures of the minutes and of the small words. */
    val percent: Float, val figures: Float, val say: Float,
    /** Here the air over the horizon begins, with the light of the lamp in it. */
    val mist: Float,
    /** Under the line is room for the way back at its old place; otherwise it stands in the row of the minutes. */
    val roomy: Boolean,
) {
    /** The highest point of the line. */
    val crest: Float get() = line.low - line.rise
    /** Under this height stands what stands on the horizon, the lamp and the flags: no letter of the page reaches below it. */
    val ends: Float get() = crest - measures.stands - measures.lamp * 2 + 2f
    /** On e-ink the page ends at a line of its own, a little higher. */
    val rule: Float get() = ends - 12f
    /** So far everything sinks until nothing of it is left in the window. */
    val sinks: Float get() = height - crest + measures.stands + measures.lamp * 2 + 16f
    /** The bar goes a shorter way. */
    val barSinks: Float get() = height - minOf(barTop, wordsTop) + 24f
    /** So far from the lamp stands the middle of something that is twice `half` wide: beside its percent. */
    fun beside(half: Float): Float = half + percent * 1.15f + 8f
    /** So far may the way back reach over the ends of the book: the line bends down there, and under it the bar begins. */
    val backOver: Float get() = minOf(line.left - 8f, 45f)
    /**
     * Upper edge of the way back in the window, its middle at `s` on the line. The line bends down to both sides: the end that lies nearer to the
     * edge has to stay under it, and all of it over the bar.
     */
    fun backTop(s: Float, half: Float): Float = minOf(maxOf(line.y(s - half), line.y(s + half)) + 3f, barTop - BACK_HIGH - 2f)
    /** Between two of the round numbers below the line. */
    val ruler: Float get() = if (line.width > 700f) 90f else 56f
}

internal fun stripFrame(width: Float, height: Float, covered: Covered, wants: StripWants): StripFrame {
    val w = width - covered.left - covered.right
    val h = height - covered.top - covered.bottom
    val foot = height - covered.bottom
    // A phone that lies has little height, one that stands little width.
    val low = h < 520f
    val slender = w < 600f
    val letters = wants.letters.coerceIn(1f, 1.5f)
    val figures = if (slender || low) 22f else 25f
    val say = if (slender || low) 12.5f else 13.5f
    val percent = if (slender || low) 20f else 23f
    val high = (figures * FIGURE_LINE + say * SANS_LINE) * letters + 1f
    val edge = if (slender) 0f else if (low) 10f else 22f

    // Beside the bar the minutes cost no height; for that the signs may lose their words to the small ones, but not on a tablet held upright.
    val between = w - 2 * (edge + wants.corner + 14f)
    val beside = low || w > h && between >= minOf(wants.wide, wants.narrow, 640f)
    val room = if (beside) between else w - 2 * if (slender) 10f else 28f
    val form = if (wants.wide <= room && !low) BarForm.Wide else BarForm.Narrow
    val barHigh = if (form == BarForm.Wide) 54f else (if (low) 37f else 43f) + 14.5f * letters
    val barTop = foot - barHigh - if (low) 6f else if (slender) 10f else if (beside) 18f else 16f
    val wordsTop = if (beside) barTop + (barHigh - high) / 2 else barTop - high - if (slender) 6f else 12f
    // Under the line stands the percent, and under the ends of the book the ground must reach as far.
    val under = 5f + percent * letters * 1.08f + if (slender || low) 1.5f else 4f
    val lowest = (if (beside) barTop else wordsTop) - under
    val rise = if (low) 13f else if (slender) 13f else if (w < 840f) 20f else 28f
    val side = when {
        low -> 40f
        slender -> 18f
        w < 840f -> 48f
        else -> w * 0.1f
    }
    val measures = when {
        low -> Measures(lies = 9f, rises = 30f, stands = 28f, wave = 92f)
        slender -> Measures(lies = 9f, rises = 34f, stands = 31f, wave = 84f, open = 34f)
        else -> Measures()
    }
    val line = Horizon(covered.left + side, w - 2 * side, lowest, rise)
    return StripFrame(
        width, height, line, measures, form,
        covered.left + (w - room) / 2, covered.left + (w + room) / 2, barTop, barHigh,
        beside, wordsTop, high, covered.left + edge, covered.right + edge, percent * letters, figures, say,
        (lowest - rise - if (low) 100f else 150f).coerceAtLeast(covered.top), beside && !low,
    )
}
