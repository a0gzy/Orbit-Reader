package dev.orbit.reader.stats

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.ground
import dev.orbit.reader.say.t

// Pieces all pages of the statistics are put together from. Buttons, signs and grounds are those of the whole program (look/Parts.kt).

/** The first line of a screen: back, the title and, on a wide screen, what goes beside it. */
@Composable
internal fun TopLine(title: String, close: () -> Unit, beside: @Composable RowScope.() -> Unit = {}) {
    Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), verticalAlignment = Alignment.CenterVertically) {
        BackButton(close)
        PageTitle(title, Modifier.weight(1f).padding(start = 6.dp))
        beside()
    }
}

/** The title of a page. */
@Composable
internal fun PageTitle(title: String, modifier: Modifier = Modifier) = Name(title, titleStyle(), modifier.semantics { heading() })

/** A name of one line or two, in letters that suit the names beside it, too: `row` are all that stand side by side. */
@Composable
internal fun Name(name: String, style: TextStyle, modifier: Modifier = Modifier, row: List<String> = listOf(name)) {
    val measurer = rememberTextMeasurer(1)
    BoxWithConstraints(modifier) {
        val room = constraints.maxWidth
        // "Декабрь" and "2026" belong together only as long as there is room for both.
        val words = remember(name, style, room, measurer) {
            if (measurer.measure(name, style, softWrap = false).size.width <= room) name else name.replace(NBSP, " ")
        }
        Text(words, style = unbroken(row, style, maxWidth), maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

/** Large letters shrink before they would break a word of one of these names in so much room. */
@Composable
internal fun unbroken(names: List<String>, style: TextStyle, room: Dp): TextStyle {
    val measurer = rememberTextMeasurer(1)
    val density = LocalDensity.current
    return remember(names, style, room, density, measurer) {
        fun wide(words: String) = measurer.measure(words, style, softWrap = false).size.width
        val most = with(density) { room.toPx() }
        val longest = names.filter { wide(it) > most }.flatMap { it.replace(NBSP, " ").split(' ') }.maxOfOrNull(::wide) ?: 0
        if (longest <= most) style else style.smaller(most * 0.98f / longest, density)
    }
}

/** The arrow stands on the edge of the text below, its circle reaches outside. */
@Composable
internal fun BackButton(close: () -> Unit) =
    RoundButton(Signs.BACK, t("app.stats.back.spoken"), Modifier.width(35.dp).wrapContentWidth(Alignment.End, unbounded = true), signSize = 25.dp, on = false, action = close)

/** A sign that says "this leads somewhere", at the end of a line. */
@Composable
internal fun Chevron(color: Color, modifier: Modifier = Modifier, size: Dp = 18.dp, sign: String = Signs.AFTER) = Sign(sign, modifier, size, line = 2.4f) { color }

/** A part of the page: the name, something small on the right of it, and the content. */
@Composable
internal fun Section(
    title: String,
    modifier: Modifier = Modifier,
    aside: @Composable () -> Unit = {},
    /** How many there are, quietly after the title; 0 says nothing. */
    count: Int = 0,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().heightIn(min = 34.dp), verticalAlignment = Alignment.CenterVertically) {
            val quiet = LocalInks.current.quiet
            Text(
                buildAnnotatedString {
                    append(title)
                    if (count > 0) withStyle(SpanStyle(color = quiet)) { append(NBSP + NBSP + count) }
                },
                Modifier.weight(1f).semantics { heading() }, style = headingStyle()
            )
            // A switch is higher than this line: its touch reaches over the edges, and headings side by side stay level.
            Box(Modifier.heightIn(max = 34.dp).wrapContentHeight(unbounded = true)) { aside() }
        }
        Spacer(Modifier.height(8.dp))
        content()
    }
}

/** The time of a period, or of a book in it, in the largest figures of the page. */
@Composable
internal fun BigTime(seconds: Double, size: Int, color: Color = LocalInks.current.large) {
    // "0 мин" over a chart with a bar in it would be a contradiction.
    if (seconds > 0 && seconds < 60) BigFigures(listOf(Figure(duration(seconds), "")), (size * 0.6f).toInt(), color, line = size)
    else BigFigures(durationParts(seconds), size, color)
}

/** Words in the same large figures: "53 566 слов". */
@Composable
internal fun BigWords(count: Long, size: Int, color: Color = LocalInks.current.large) = BigFigures(wordsParts(count), size, color)

/** So large a letter has air of its own on its left; without it the figures stand on the same edge as the words below. */
@Composable
private fun BigFigures(parts: List<Figure>, size: Int, color: Color, line: Int = size) =
    BoxWithConstraints { Figures(parts, size, maxWidth, Modifier.onLine(line).offset(x = -(size / 28).dp), color = color) }

/** A sentence whose numbers, marked by asterisks in the tables of words, stand out, and in which [COLUMN_SIGN] is a small column. */
@Composable
internal fun Facts(
    text: String, modifier: Modifier = Modifier, style: TextStyle = MaterialTheme.typography.bodyMedium, align: TextAlign = TextAlign.Start,
    maxLines: Int = Int.MAX_VALUE, strong: Color = LocalInks.current.text,
) {
    val inks = LocalInks.current
    val marked = remember(text, strong) {
        buildAnnotatedString {
            text.split("*").forEachIndexed { index, piece ->
                if (index % 2 == 1) withStyle(SpanStyle(color = strong, fontWeight = FontWeight.Bold)) { append(piece) }
                else piece.split(COLUMN_SIGN).forEachIndexed { part, words ->
                    if (part > 0) appendInlineContent(COLUMN_SIGN, " ")
                    append(words)
                }
            }
        }
    }
    val signs = remember(inks) {
        mapOf(COLUMN_SIGN to InlineTextContent(Placeholder(0.7f.em, 0.86f.em, PlaceholderVerticalAlign.TextCenter)) {
            Canvas(Modifier.fillMaxSize()) { drawPale(Rect(Offset.Zero, size), inks, small = true) }
        })
    }
    Text(
        marked, modifier, style = style, color = inks.quiet, textAlign = align, maxLines = maxLines, overflow = TextOverflow.Ellipsis,
        inlineContent = if (COLUMN_SIGN in text) signs else emptyMap()
    )
}

/**
 * What a chart says as a whole, and in its place the numbers of the piece that was chosen. The whole keeps its room
 * meanwhile, or the chart would jump away from the finger when two lines become one.
 */
@Composable
internal fun Told(whole: String, piece: String?, modifier: Modifier = Modifier) {
    Box(modifier) {
        Facts(whole, if (piece == null) Modifier else Modifier.alpha(0f).clearAndSetSemantics { })
        if (piece != null) Facts(piece)
    }
}

/** Time or words: one word that tells what a tap gives; the figures of the page say what is shown now. */
@Composable
internal fun UnitSwitch(byWords: Boolean, modifier: Modifier = Modifier, show: (Boolean) -> Unit) = SignWords(
    Signs.SWAP, if (byWords) t("app.stats.show.time.button") else t("app.stats.show.words.button"),
    modifier.semantics { stateDescription = if (byWords) t("app.stats.shown.words.spoken") else t("app.stats.shown.time.spoken") }
) { show(!byWords) }

/** A sign and a word that do something to the figure they stand at. */
@Composable
internal fun SignWords(sign: String, words: String, modifier: Modifier = Modifier, action: () -> Unit) {
    val color = LocalInks.current.link
    Row(
        modifier
            .clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(role = Role.Button, onClick = action)
            .heightIn(min = 48.dp)
            .padding(start = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Sign(sign, size = 19.dp) { color }
        Spacer(Modifier.width(6.dp))
        Text(words, style = MaterialTheme.typography.labelLarge, color = color, maxLines = 1, softWrap = false)
    }
}

/** The one thing to do on a page: read on, or look at the example. It is the lamp of the light that is on. */
@Composable
internal fun MainButton(words: String, modifier: Modifier = Modifier, action: () -> Unit) = LampButton(words, modifier.widthIn(min = 210.dp), sign = Signs.ARROW, action = action)

/** Words that lead somewhere, with the chevron that says so. */
@Composable
internal fun Link(text: String, modifier: Modifier = Modifier, color: Color = LocalInks.current.link, open: () -> Unit) {
    Row(
        modifier
            .clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(role = Role.Button, onClick = open)
            .heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically
    ) { LinkWords(text, color, Modifier.weight(1f, fill = false)) }
}

/** The look of a link where something larger takes the touch. */
@Composable
internal fun RowScope.LinkWords(text: String, color: Color = LocalInks.current.link, modifier: Modifier = Modifier) {
    Text(text, modifier, style = MaterialTheme.typography.labelLarge, color = color)
    Spacer(Modifier.width(1.dp))
    Chevron(color)
}

/** A round button with a chevron; without an action it stays in its place, faded. */
@Composable
internal fun Step(direction: Int, label: String, modifier: Modifier = Modifier, action: (() -> Unit)?) {
    val sign = if (direction < 0) Signs.BEFORE else Signs.AFTER
    if (action != null) return RoundButton(sign, label, modifier, signSize = 24.dp, action = action)
    Box(modifier.size(48.dp).alpha(if (LocalInks.current.eink) 0f else 0.3f), contentAlignment = Alignment.Center) { Sign(sign, size = 24.dp) }
}

/** What a finger can do here, with a sign for it: run to both sides, or tap. It stands only until something was done once. */
@Composable
internal fun Hint(text: String, modifier: Modifier = Modifier, tap: Boolean = false) {
    val inks = LocalInks.current
    // Large letters need the room of the sign.
    val sign = LocalDensity.current.fontScale <= 1.3f
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        if (sign) Canvas(Modifier.padding(end = 10.dp).size(if (tap) 22.dp else 34.dp, 18.dp)) { if (tap) drawLifted(inks) else drawRunning(inks) }
        Text(text, style = MaterialTheme.typography.bodyMedium, color = inks.quiet)
    }
}

/** A finger that runs to both sides. */
private fun DrawScope.drawRunning(inks: Inks) {
    val line = 1.75.dp.toPx()
    val head = 4.dp.toPx()
    drawCircle(inks.main.color, 4.dp.toPx(), center)
    for (way in listOf(-1f, 1f)) {
        val tip = Offset(center.x + way * (size.width / 2 - line), center.y)
        drawLine(inks.quiet, Offset(center.x + way * 8.dp.toPx(), center.y), tip, line, StrokeCap.Round)
        drawLine(inks.quiet, tip, Offset(tip.x - way * head, tip.y - head), line, StrokeCap.Round)
        drawLine(inks.quiet, tip, Offset(tip.x - way * head, tip.y + head), line, StrokeCap.Round)
    }
}

/** Three books of a pile, the middle one drawn out of it. */
private fun DrawScope.drawLifted(inks: Inks) {
    val high = 4.5.dp.toPx()
    val step = (size.height - high) / 2
    val out = 6.dp.toPx()
    for (book in 0..2) drawRoundRect(
        if (book == 1) inks.main.color else inks.quiet, Offset(if (book == 1) out else 0f, step * book), Size(size.width - out, high),
        CornerRadius(1.dp.toPx()), alpha = if (book == 1 || inks.eink) 1f else 0.6f
    )
}

/** A quiet remark, not wider than one reads comfortably. */
@Composable
internal fun Remark(text: String, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Start) {
    Text(text, modifier, style = MaterialTheme.typography.bodyMedium, color = LocalInks.current.quiet, textAlign = align)
}

/** One of a few choices side by side; `pad` is the room beside the words of each. The strip of look/Parts.kt, which grows into the room there is. */
@Composable
internal fun Choices(
    options: List<String>, chosen: Int, modifier: Modifier = Modifier, pad: Dp = 16.dp, choose: (Int) -> Unit,
) {
    val inks = LocalInks.current
    val shape = RoundedCornerShape(24.dp)
    val pill = RoundedCornerShape(20.dp)
    Row(
        modifier.ground(shape) { if (eink) room else floor.copy(alpha = if (dark) 0.8f else 1f) }.padding(4.dp),
        // Where there is more room than the words need, it lies between them.
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        options.forEachIndexed { index, name ->
            val on = index == chosen
            Box(
                Modifier
                    .height(40.dp)
                    // On e-ink the chosen one is turned over: white on black. On paper it is a white card, for a pale field on a pale strip is not seen.
                    .then(if (!on) Modifier else if (inks.eink) Modifier.background(inks.text, pill) else Modifier.ground(pill, edge = !inks.dark) { if (dark) well else shelf })
                    .clip(pill)
                    .clickable(role = Role.RadioButton) { choose(index) }
                    .semantics { selected = on }
                    .padding(horizontal = pad),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    name, style = MaterialTheme.typography.labelLarge, maxLines = 1, softWrap = false,
                    color = if (!on) inks.quiet else if (inks.eink) inks.surface else inks.text
                )
            }
        }
    }
}
