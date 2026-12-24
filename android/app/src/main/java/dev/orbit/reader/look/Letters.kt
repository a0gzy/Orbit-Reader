package dev.orbit.reader.look

import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorProducer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.sp

// Three voices, the same in the library, the reader, the statistics and the settings: names of books and chapters in the serif of
// a book, figures and headings in a narrow strong face, everything else in a plain one.

private val centred = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None)
private val tidy = PlatformTextStyle(includeFontPadding = false)

/** Names of books and chapters. Large ones are light, small ones regular. */
fun titleLetters(size: Float, weight: FontWeight = if (size >= 27f) FontWeight.Light else FontWeight.Normal, line: Float = size * 1.2f) = TextStyle(
    fontFamily = Faces.serif, fontWeight = weight, fontSize = size.sp, lineHeight = line.sp, lineBreak = LineBreak.Heading, platformStyle = tidy, lineHeightStyle = centred,
)

/** Numbers and headings of a few words. Under a running finger the figures change, they must not dance: all of them are equally wide. */
fun figureLetters(size: Float, line: Float = size * 1.08f) = TextStyle(
    fontFamily = Faces.narrow, fontWeight = FontWeight.Black, fontSize = size.sp, lineHeight = line.sp, fontFeatureSettings = "tnum", platformStyle = tidy,
    lineHeightStyle = centred, lineBreak = LineBreak.Heading,
)

/** All small words. */
fun sayLetters(size: Float, weight: FontWeight = FontWeight.SemiBold, line: Float = size * 1.32f) = TextStyle(
    fontFamily = Faces.sans, fontWeight = weight, fontSize = size.sp, lineHeight = line.sp, platformStyle = tidy, lineHeightStyle = centred,
)

/** The names Material has for letters, with the letters of the app: dialogs, menus, fields and buttons take theirs from here. */
internal fun lettersOfApp(): Typography {
    fun say(size: Float, line: Float, weight: FontWeight = FontWeight.Medium) = sayLetters(size, weight, line)
    fun title(size: Float, line: Float) = titleLetters(size, line = line)
    return Typography(
        displayLarge = title(52f, 58f), displayMedium = title(44f, 50f), displaySmall = title(36f, 42f),
        headlineLarge = title(32f, 38f), headlineMedium = title(28f, 34f), headlineSmall = title(24f, 30f),
        titleLarge = title(22f, 28f), titleMedium = say(17f, 23f, FontWeight.SemiBold), titleSmall = say(15f, 20f, FontWeight.SemiBold),
        bodyLarge = say(17f, 24f), bodyMedium = say(15f, 21f), bodySmall = say(13.5f, 18f),
        labelLarge = say(15.5f, 20f, FontWeight.SemiBold), labelMedium = say(13f, 17f, FontWeight.SemiBold), labelSmall = say(12f, 15f, FontWeight.SemiBold),
    )
}

/** Words in a colour of the light. The colour is asked for while drawing: when the light changes, no word is laid out or composed anew. */
@Composable
fun Words(
    text: String, style: TextStyle, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Unspecified, maxLines: Int = Int.MAX_VALUE, softWrap: Boolean = true,
    overflow: TextOverflow = TextOverflow.Ellipsis, colour: Night.() -> Color = { this.text },
) = Words(AnnotatedString(text), style, modifier, align, maxLines, softWrap, overflow, colour)

@Composable
fun Words(
    text: AnnotatedString, style: TextStyle, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Unspecified, maxLines: Int = Int.MAX_VALUE, softWrap: Boolean = true,
    overflow: TextOverflow = TextOverflow.Ellipsis, colour: Night.() -> Color = { this.text },
) {
    val look = LocalLook.current
    BasicText(
        text, modifier, if (align == TextAlign.Unspecified) style else style.copy(textAlign = align), overflow = overflow, softWrap = softWrap, maxLines = maxLines,
        color = ColorProducer { look.steps.colour() },
    )
}

/**
 * The largest of these sizes in which a name stands in `lines` lines of this width without a word of it being broken. The last size
 * takes anything. `steps`: size in sp, and how many lines it may take.
 */
@Composable
fun fittingTitle(text: String, width: Dp, steps: List<Pair<Float, Int>>, letters: (Float) -> TextStyle = { titleLetters(it) }): Pair<TextStyle, Int> {
    val measurer = rememberTextMeasurer(1)
    val density = LocalDensity.current
    return remember(text, width, steps, density, measurer) {
        val room = with(density) { width.roundToPx() }.coerceAtLeast(1)
        // The word with the most letters need not be the widest one.
        val words = text.split(' ', '-').sortedByDescending { it.length }.take(4)
        for ((size, lines) in steps) {
            val style = letters(size)
            if (words.any { measurer.measure(it, style, softWrap = false).size.width > room }) continue
            val laid = measurer.measure(text, style, constraints = androidx.compose.ui.unit.Constraints(maxWidth = room), maxLines = lines)
            if (!laid.hasVisualOverflow) return@remember style to lines
        }
        letters(steps.last().first) to steps.last().second
    }
}
