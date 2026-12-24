package dev.orbit.reader.stats

import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Look
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Theme
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.nightOf
import dev.orbit.reader.look.schemeOf

/**
 * The colours of everything that tells about one book alone: its orbit, its chapters, its days. What is read is lit by the lamp, the
 * rest lies in the dark. They are those of the light around it, and on the page of a book that is the book's own, see [InTheLightOf].
 */
@Immutable
internal class BookTones(val inks: Inks) {
    private val c = inks.night
    val eink: Boolean = inks.eink
    val dark: Boolean = inks.dark
    val ground: Color = inks.surface
    val text: Color = inks.text
    val quiet: Color = inks.quiet
    val grid: Color = inks.grid
    val band: Color = inks.band

    /** The lamp: the way that is read, where the reader is, the day that is meant. */
    val glow: Color = c.lamp
    /** Large figures in the light of the book, and small words there. */
    val title: Color = c.title
    val soft: Color = c.soft

    /** Days and hours with the book as columns: bright where the light falls on them, dark at their foot. */
    val bar: Color = c.open
    val foot: Color = if (eink) c.text else c.readFirst
    /** The same a step back, for thin columns without a light of their own. */
    val calm: Color = if (eink) c.text else mix(bar, ground, 0.42f)
    /** Days still to come: the shape of what will be read, and the line of light on it. */
    val coming: Color = if (eink) ground else if (dark) mix(c.beam, ground, 0.2f) else mix(ground, c.readFirst, 0.34f)
    val edge: Color = if (eink) c.text else if (dark) mix(c.core, c.lamp, 0.4f) else c.readLast

    // ---- Chapters, in the colours of the arc under the page of the reader.

    /** A read one; `share` is its place in what is read, so the light grows towards the lamp. */
    fun read(share: Float): Color = if (eink) c.text else mix(c.readFirst, c.readLast, share)
    val onRead: Color = c.onRead
    /** What is left of the open chapter. */
    val left: Color = if (eink) ground else c.left
    /** One that was not read yet, by turns. */
    fun rest(chapter: Int): Color = if (eink) ground else c.rest(chapter % 2)
    val onRest: Color = c.onRest
    /** Under the finger. */
    val underRead: Color = if (eink) c.text else c.underRead
    val underRest: Color = if (eink) ground else c.underRest
    val onUnder: Color = c.onUnder

    /** A column between these heights, `back`: another one is meant. */
    fun column(top: Float, foot: Float, back: Boolean = false): Brush {
        val dim = if (!back || eink) 0f else 0.42f
        return Brush.verticalGradient(listOf(mix(bar, ground, dim), mix(this.foot, ground, dim)), top, foot)
    }
}

@Composable
internal fun rememberTones(): BookTones {
    val inks = LocalInks.current
    return remember(inks) { BookTones(inks) }
}

/** The night of a book under this theme; the one that is on when nobody would see a difference: then nothing has to go over to anything. */
internal fun nightFor(theme: Theme, on: Night, palette: Int): Night {
    if (on.eink) return on
    val own = nightOf(theme, on.dark, palette)
    return if (own.room == on.room && own.lamp == on.lamp && own.act == on.act) on else own
}

/**
 * What stands inside of it is lit by this book: the page about a book is a small night of its own, with its cover as the lamp in it, and so are
 * the statistics while a book is lit there. Where the theme has one light for all books it stays that one. Another light comes in the same
 * movement in which a book is opened; what opens in a light has it from its first frame. Null: the light that is on.
 */
@Composable
internal fun InTheLightOf(book: String?, theme: Theme, content: @Composable () -> Unit) {
    val outer = LocalLook.current
    val goal = outer.goal
    val palette = book?.let { LocalTints.current.of(it).palette }
    val to = remember(theme, goal, palette) { if (palette == null) goal else nightFor(theme, goal, palette) }
    val own = remember(outer) { Look(to, outer.still) }
    SideEffect { own.still = outer.still }
    LaunchedEffect(own, to) { own.go(to) }
    // As long as nobody here wanted another light it is the one around it, with all its movements.
    val apart = remember(outer) { booleanArrayOf(false) }
    if (to !== goal) apart[0] = true
    val look = if (apart[0]) own else outer
    // The words take the new colours at once and in one composition, only what is drawn goes over to them.
    val scheme = remember(to) { schemeOf(to) }
    MaterialTheme(scheme) {
        CompositionLocalProvider(LocalLook provides look, LocalContentColor provides scheme.onBackground) { StatsTheme(to, content) }
    }
}
