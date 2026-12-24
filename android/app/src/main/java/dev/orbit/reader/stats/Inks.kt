package dev.orbit.reader.stats

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.mix

/** How a mark is filled. On e-ink shades of grey disappear, so devices differ by pattern. */
enum class Fill { Solid, Hatch, Outline, BackHatch }

@Immutable
data class Ink(val color: Color, val fill: Fill = Fill.Solid)

/**
 * Everything the charts are painted with, from the light that is on. Colours of their own belong to the books; what belongs to none
 * takes the lamp and the tones of the room. The steps of the heat differ by lightness, so they hold for every kind of colour blindness.
 */
@Immutable
class Inks(val night: Night) {
    val eink: Boolean = night.eink
    val dark: Boolean = night.dark
    val text: Color = night.text
    val quiet: Color = night.quiet
    /** The ground of the page, for whatever has to be cut out of a chart. */
    val surface: Color = night.room
    /** The largest figures of a page: a little calmer than its words, for so large a white strikes the eye. */
    val large: Color = if (eink || !dark) night.text else night.name
    /** Words that lead somewhere, among quiet ones. */
    val link: Color = if (eink) night.text else night.soft
    /** What was reached and where one is: rings of goals, the dot on the orbit, today. */
    val main: Ink = Ink(night.lamp)
    val onMain: Color = night.ink
    /** Thin lines nobody has to read. */
    val grid: Color = if (eink) night.text.copy(alpha = 0.35f) else night.line.copy(alpha = if (dark) 0.24f else 0.34f)
    /** The unfilled part of a ring or a share. */
    val track: Color = night.well
    /** What was before and is only there for comparison; take it with an opacity. */
    val pale: Color = if (eink) night.text else if (dark) mix(night.quiet, night.act, 0.45f) else night.quiet
    /** Under what is chosen. Seen through: the page has a light of its own, a flat field would look like a patch on it. */
    val band: Color = if (eink) night.room else night.well.copy(alpha = if (dark) 0.62f else 0.7f)

    /** What the program does, in its own colour: what is not a book. */
    private val act: Color = if (dark) night.act else mix(night.act, night.text, 0.12f)
    /** By device, from this one on; on e-ink patterns. */
    private val devices: List<Ink> = if (eink) Fill.entries.map { Ink(night.text, it) } else listOf(1f, 0.68f, 0.44f).map { Ink(mix(surface, act, it)) }
    /** The devices after those, and books nobody can tell apart. */
    val rest: Ink = if (eink) Ink(night.text, Fill.Outline) else Ink(mix(surface, act, 0.36f))
    /** Nothing read, then four shades; the longest days are the light of a lamp and not just a stronger tone. */
    val heat: List<Color> = when {
        eink -> List(5) { night.text }
        dark -> listOf(night.well.copy(alpha = 0.5f), mix(surface, act, 0.62f), mix(act, night.name, 0.12f), mix(act, night.name, 0.5f), night.title)
        else -> listOf(night.well.copy(alpha = 0.8f), mix(surface, act, 0.36f), mix(surface, act, 0.66f), act, night.title)
    }

    /** Lines and columns that belong to no book. */
    val calm: Color = if (eink) night.text else if (dark) heat[3] else act
    /** The line of a goal: there for whoever looks for it. */
    val goal: Color = if (eink) night.text else mix(night.well, night.quiet, if (dark) 0.32f else 0.45f)

    fun device(slot: Int): Ink = devices.getOrElse(slot) { rest }

    /** Figures on a field of the program's own colour: by night they are always light, on paper the pale fields want dark ones. */
    fun on(field: Color): Color = if (dark || field.luminance() < 0.32f) (if (dark) text else surface) else text
}

val LocalInks = staticCompositionLocalOf<Inks> { error("No inks") }

/** The colours of the charts in the light that is on; those of books are in BookInks.kt. */
@Composable
fun StatsTheme(night: Night = LocalLook.current.goal, content: @Composable () -> Unit) {
    val inks = remember(night) { Inks(night) }
    MaterialTheme(typography = rememberLetters()) { CompositionLocalProvider(LocalInks provides inks, content = content) }
}

/** The colour of what is not meant while something else is chosen: it steps back into the dark, or into the paper. */
internal fun Inks.aside(color: Color): Color = mix(surface, color, 0.36f)

/** How a book is painted while `lit` is chosen: the others step back, on e-ink as mere outlines beside a solid one. */
internal fun Inks.shade(ink: BookInk, id: String, lit: String?): Ink = when {
    lit == null -> ink.ink
    eink -> Ink(ink.bar, if (id == lit) Fill.Solid else Fill.Outline)
    id == lit -> ink.ink
    else -> Ink(aside(ink.bar), ink.fill)
}

/** A bar or a piece of one; `round` is the radius of the upper corners, `foot` of the lower. */
fun DrawScope.drawBlock(area: Rect, ink: Ink, round: Float, foot: Float = 0f) =
    drawBlock(area.left, area.top, area.right, area.bottom, ink, round, foot)

/** The same without a rectangle to be made for it. A solid one goes without a path: it is drawn again and again while it grows. */
fun DrawScope.drawBlock(left: Float, top: Float, right: Float, bottom: Float, ink: Ink, round: Float, foot: Float = 0f) {
    val wide = right - left
    val high = bottom - top
    if (high <= 0f || wide <= 0f) return
    val crown = minOf(round, wide / 2, if (foot > 0f) high / 2 else high)
    val base = minOf(foot, wide / 2, high / 2)
    if (ink.fill == Fill.Solid) {
        when {
            crown <= 0f && base <= 0f -> drawRect(ink.color, Offset(left, top), Size(wide, high))
            crown == base -> drawRoundRect(ink.color, Offset(left, top), Size(wide, high), CornerRadius(crown))
            // Longer than it is and cut at its foot: only the upper corners are round then.
            else -> clipRect(left, top, right, bottom) { drawRoundRect(ink.color, Offset(left, top), Size(wide, high + crown * 2), CornerRadius(crown)) }
        }
        return
    }
    val area = Rect(left, top, right, bottom)
    val topRound = CornerRadius(crown)
    val bottomRound = CornerRadius(base)
    val line = 1.dp.toPx()
    val inner = area.deflate(line / 2)
    val path = Path().apply { addRoundRect(RoundRect(inner, topRound, topRound, bottomRound, bottomRound)) }
    drawPattern(path, area, ink)
    drawPath(path, ink.color, style = Stroke(line))
}

/** The lines inside of a shape that tell one book from another on e-ink; an outline has none. */
internal fun DrawScope.drawPattern(path: Path, area: Rect, ink: Ink) {
    if (ink.fill == Fill.Outline) return
    clipPath(path) {
        val pitch = 4.dp.toPx()
        val lean = if (ink.fill == Fill.Hatch) area.height else -area.height
        var x = area.left - area.height
        while (x < area.right + area.height) {
            drawLine(ink.color, Offset(x, area.bottom), Offset(x + lean, area.top), 1.dp.toPx())
            x += pitch
        }
    }
}
