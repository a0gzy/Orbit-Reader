package dev.orbit.reader.stats

import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.tween
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.LastBaseline
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters

// One hand for all pages of the statistics: the letters, the corners, how things move, and the lamp.
// Whoever draws here takes them from this file; the letters themselves are those of the whole program, see look/Letters.kt.

// ---- Letters. Three voices: figures and headings in a narrow strong face, names of books in the
// serif of books, everything else in the plain letters of the app.

/**
 * The names Material has for the plain letters, in the sizes of these pages. The sentences here are short: in two lines both are
 * about equally long, or a single word would be left on the second.
 */
private fun lettersOf(base: Typography): Typography {
    fun say(size: Float, line: Float, weight: FontWeight = FontWeight.Medium) = sayLetters(size, weight, line)
    fun TextStyle.even() = copy(lineBreak = LineBreak.Heading)
    return base.copy(
        titleMedium = say(17f, 22f, FontWeight.SemiBold), titleSmall = say(16f, 21f, FontWeight.Bold),
        bodyLarge = say(17f, 24f).even(), bodyMedium = say(15f, 21f).even(), bodySmall = say(13.5f, 18f),
        labelLarge = say(15f, 20f, FontWeight.SemiBold), labelMedium = say(13f, 17f, FontWeight.SemiBold), labelSmall = say(12f, 15f, FontWeight.SemiBold),
    )
}

@Composable
internal fun rememberLetters(): Typography {
    val base = MaterialTheme.typography
    return remember(base) { lettersOf(base) }
}

/** On a tablet a chart is seen from farther away than on a phone, and there is room: its small letters are larger there. */
@Composable
internal fun LettersFor(room: Room, content: @Composable () -> Unit) {
    val base = MaterialTheme.typography
    val letters = remember(base, room) {
        fun TextStyle.larger() = copy(fontSize = 14.sp, lineHeight = 18.sp)
        if (room == Room.Phone) base else base.copy(labelMedium = base.labelMedium.larger(), labelSmall = base.labelSmall.larger())
    }
    MaterialTheme(typography = letters, content = content)
}

/** The title of a page: the period, the book. */
@Composable
internal fun titleStyle(): TextStyle = figureStyle(29)

/** The heading of a part of a page. */
@Composable
internal fun headingStyle(): TextStyle = figureStyle(25)

/** Figures that stand out of the text, and everything else in the narrow face. */
@Composable
internal fun figureStyle(size: Int, color: Color = LocalInks.current.text): TextStyle = remember(size, color) { figureLetters(size.toFloat()).copy(color = color) }

/** Figures on the axes of charts, over columns and under them. They are narrow, so they may be larger than words in the same place. */
@Composable
internal fun axisStyle(): TextStyle {
    // As much larger as the small letters are on this screen.
    val size = MaterialTheme.typography.labelSmall.fontSize.value + 3.5f
    return remember(size) { figureLetters(size) }
}

/** The same letters smaller. In pixels: the system enlarges small letters more than large ones, so a part of the size is not a part of the width. */
internal fun TextStyle.smaller(part: Float, density: Density): TextStyle = with(density) {
    copy(fontSize = (fontSize.toPx() * part).toSp(), lineHeight = (lineHeight.toPx() * part).toSp())
}

/** The name of a book; where it takes several lines, they are about equally long. */
@Composable
internal fun bookStyle(size: Int, color: Color = LocalInks.current.text, weight: FontWeight = if (size >= 27) FontWeight.Light else FontWeight.Normal): TextStyle =
    remember(size, color, weight) { titleLetters(size.toFloat(), weight).copy(color = color) }

/** The unit of a large number against it. */
private const val UNIT = 0.46f

/** The line of the largest figures, in parts of their size: hardly higher than they are, so that the words about them stand close under them. */
internal const val TIGHT = 0.76f
/** So much of it lies under the figures. */
private const val UNDER_FIGURES = 0.07f

/** How high the line of figures of this size is, however long the number in it. */
@Composable
internal fun bigLine(size: Int): Dp = with(LocalDensity.current) { (size * TIGHT).sp.toDp() }

/**
 * Puts figures on a line that is hardly higher than they are: the letters bring air of their own above and below, and a page does not need it. A
 * long number that had to shrink stands on the same line, so nothing below it moves.
 */
internal fun Modifier.onLine(size: Int): Modifier = layout { measurable, constraints ->
    val text = measurable.measure(constraints.copy(minHeight = 0, maxHeight = Constraints.Infinity))
    val high = (size * TIGHT).sp.roundToPx()
    layout(text.width, high) { text.place(0, high - (size * UNDER_FIGURES).sp.roundToPx() - text[LastBaseline]) }
}

/** "5 ч 40 мин" with the units small and quiet. */
internal fun figureText(parts: List<Figure>, quiet: Color): AnnotatedString = buildAnnotatedString {
    parts.forEachIndexed { index, part ->
        if (index > 0) withStyle(SpanStyle(fontSize = 0.62f.em)) { append(NBSP) }
        append(part.number)
        if (part.unit.isNotEmpty()) withStyle(SpanStyle(fontSize = UNIT.em, color = quiet)) { append(NBSP + part.unit) }
    }
}

/**
 * A time or a number of words in large figures, never cut and never on two lines: where `size` does not fit into `room` it
 * shrinks. `widest` is the longest number that may come to stand here: it gives the size once and for all, or the
 * figures would grow and shrink under a running finger.
 */
@Composable
internal fun Figures(
    parts: List<Figure>, size: Int, room: Dp, modifier: Modifier = Modifier,
    color: Color = LocalInks.current.text, quiet: Color = LocalInks.current.quiet, widest: List<Figure> = parts,
) {
    val measurer = rememberTextMeasurer(2)
    val density = LocalDensity.current
    val style = figureStyle(size, color)
    val fit = remember(widest, style, room, density, measurer) {
        val part = with(density) { room.toPx() } / measurer.measure(figureText(widest, quiet), style, softWrap = false, maxLines = 1).size.width
        if (part >= 1f) style else style.smaller(part * 0.99f, density)
    }
    val said = parts.joinToString(" ") { "${it.number} ${it.unit}" }
    Text(figureText(parts, quiet), modifier.clearAndSetSemantics { contentDescription = said }, style = fit, maxLines = 1, softWrap = false)
}

// ---- Corners.

/** Pieces of charts: columns, chapters, days. As good as square, like the backs of books. */
internal val PIECE_ROUND = 2.dp
/** What a finger can press, when it has no other shape. */
internal val TOUCH_ROUND = 14.dp
/** A field that opened under what was chosen. */
internal val PANEL_ROUND = 18.dp

// ---- Movements. All alike: quick at first, then they settle, as everywhere in the program (look/Motion.kt). On e-ink nothing moves.

/** A figure falls into place when its page opens. */
internal fun <T> arriving(): TweenSpec<T> = tween(420, easing = Out)
/** Something opens, lights up or goes out. */
internal fun <T> changing(): TweenSpec<T> = tween(240, easing = Out)
/** A mark follows the finger to the next piece. */
internal fun <T> following(): TweenSpec<T> = tween(130, easing = Out)

// ---- The lamp: it stands where the reader is, at the end of a way, and wherever a finger can take hold of something.

/** `cut` keeps it apart from bright ground by a dark edge instead of a halo. */
internal fun DrawScope.drawLamp(at: Offset, radius: Float, color: Color, inks: Inks, cut: Boolean = false) {
    if (inks.eink || cut) drawCircle(inks.surface, radius * 1.55f, at)
    else {
        // Two circles of light, as on the orbit of the library: a near one, and a wide one that is hardly there. That of a large lamp
        // is not wider than that of a small one, or the edge of a page would cut it.
        drawCircle(color, minOf(radius * 3.1f, radius + 12.dp.toPx()), at, alpha = 0.09f)
        drawCircle(color, minOf(radius * 2f, radius + 6.dp.toPx()), at, alpha = 0.2f)
    }
    drawCircle(color, radius, at)
}

/** The lamp at the end of a book, with a check mark. */
internal fun DrawScope.drawFinish(at: Offset, radius: Float, color: Color, inks: Inks) {
    drawLamp(at, radius, color, inks)
    val line = radius * 0.22f
    val low = at + Offset(-radius * 0.1f, radius * 0.36f)
    val mark = if (inks.eink) inks.surface else inks.onMain
    drawLine(mark, at + Offset(-radius * 0.45f, 0f), low, line, StrokeCap.Round)
    drawLine(mark, low, at + Offset(radius * 0.46f, -radius * 0.34f), line, StrokeCap.Round)
}
