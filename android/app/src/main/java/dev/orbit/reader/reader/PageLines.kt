package dev.orbit.reader.reader

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.stats.NBSP
import kotlin.math.abs

// The lines above and below the page that is read: where one is, how late it is, how much is left. They are always there, so they are quiet:
// one colour of the paper, small letters, and the numbers a little stronger than the words. At the very foot lies the way through the book as a
// thin line with a small lamp on it: the arc of the menu, seen from the side.

/** What the foot of the page tells. Minutes are null when nobody knows them yet. */
@Immutable
internal data class Foot(
    val battery: Int?, val clock: String, val chapterLeft: Int?, val bookLeft: Int?,
    /** The page of the chapter that is seen, and how many there are; on two pages beside each other also that of the right one. */
    val page: Int?, val second: Int?, val pages: Int, val percent: String,
)

@Composable
private fun footLetters(): TextStyle = sayLetters(12.5f, FontWeight.Medium)

/** "1 ч 51 мин", "7 мин", and "меньше минуты" at the end of a chapter. */
internal fun leftOf(minutes: Int): String = when {
    minutes <= 0 -> "меньше минуты"
    minutes >= 60 -> "${minutes / 60}${NBSP}ч" + if (minutes % 60 == 0) "" else "$NBSP${minutes % 60}${NBSP}мин"
    else -> "$minutes${NBSP}мин"
}

/** What is told about the chapter, from the longest way to say it to the shortest. Numbers stand between asterisks. */
internal fun chapterTold(left: Int?, page: Int?, pages: Int): List<String> {
    val where = page?.let { "*$it* из$NBSP$pages" }
    val time = left?.let { "*${leftOf(it)}*" }
    return listOf(
        listOfNotNull(time?.let { "$it до${NBSP}конца главы" }, where).joinToString(", "),
        listOfNotNull(time?.let { "глава $it" }, where).joinToString(", "),
        listOfNotNull(time, where).joinToString(", "),
        where ?: time.orEmpty(),
    )
}

internal fun bookTold(left: Int?, page: Int? = null, pages: Int = 0): List<String> {
    val where = page?.let { "*$it* из$NBSP$pages" }
    val time = left?.let { "*${leftOf(it)}*" }
    return listOf(
        listOfNotNull(time?.let { "$it до${NBSP}конца книги" }, where).joinToString(", "),
        listOfNotNull(time?.let { "книга $it" }, where).joinToString(", "),
        where.orEmpty(),
    )
}

private fun numbered(text: String): AnnotatedString = buildAnnotatedString {
    text.split('*').forEachIndexed { at, part -> if (at % 2 == 1) withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(part) } else append(part) }
}

/** The name of the book or the section over the page. */
@Composable
internal fun HeadLine(words: String, colour: Color, modifier: Modifier = Modifier) =
    BasicText(words, modifier, footLetters().copy(color = colour), maxLines = 1, overflow = TextOverflow.Ellipsis)

/**
 * The foot of one page, or of two beside each other with a `gutter` between them: the clock at the left, then the chapter, the book, the percent at
 * the right. What does not fit is said shorter, and the time of the book goes first.
 */
@Composable
internal fun FootLine(foot: Foot, colour: Color, page: Dp, gutter: Dp?, modifier: Modifier = Modifier) {
    val letters = footLetters()
    val measurer = rememberTextMeasurer(16)
    val density = LocalDensity.current
    fun wide(text: String): Dp = if (text.isEmpty()) 0.dp else with(density) { measurer.measure(numbered(text), letters, softWrap = false, maxLines = 1).size.width.toDp() }
    val ends = remember(foot.clock, foot.percent, foot.battery != null, letters, density) { (if (foot.battery != null) 30.dp else 0.dp) + wide(foot.clock) to wide(foot.percent) }
    @Composable
    fun Told(text: String) = BasicText(numbered(text), style = letters.copy(color = colour), maxLines = 1, softWrap = false)
    @Composable
    fun Clock() = Row(verticalAlignment = Alignment.CenterVertically) {
        if (foot.battery != null) {
            BatteryBadge(foot.battery, colour)
            Spacer(Modifier.width(6.dp))
        }
        Told(foot.clock)
    }
    if (gutter != null) {
        val chapter = remember(foot.chapterLeft, foot.page, foot.pages, page, ends) { chapterTold(foot.chapterLeft, foot.page, foot.pages).let { ways -> ways.firstOrNull { wide(it) + ends.first + 24.dp <= page } ?: ways.last() } }
        val book = remember(foot.bookLeft, foot.second, foot.pages, page, ends) { bookTold(foot.bookLeft, foot.second, foot.pages).let { ways -> ways.firstOrNull { wide(it) + ends.second + 24.dp <= page } ?: ways.last() } }
        Row(modifier.width(page * 2 + gutter), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.width(page), verticalAlignment = Alignment.CenterVertically) {
                Clock()
                Spacer(Modifier.weight(1f))
                Told(chapter)
                Spacer(Modifier.weight(1.4f))
            }
            Spacer(Modifier.width(gutter))
            Row(Modifier.width(page), verticalAlignment = Alignment.CenterVertically) {
                Spacer(Modifier.weight(1.4f))
                Told(book)
                Spacer(Modifier.weight(1f))
                Told(foot.percent)
            }
        }
        return
    }
    val (chapter, book) = remember(foot, page, ends) {
        val room = page - ends.first - ends.second
        val chapters = chapterTold(foot.chapterLeft, foot.page, foot.pages)
        val books = bookTold(foot.bookLeft).filter { it.isNotEmpty() }
        // Both, as long as they can be told in words; then only the chapter.
        val both = chapters.take(2).zip(books).firstOrNull { (one, other) -> wide(one) + wide(other) + 60.dp <= room }
        both ?: ((chapters.firstOrNull { wide(it) + 28.dp <= room } ?: chapters.last()) to "")
    }
    Row(modifier.width(page), verticalAlignment = Alignment.CenterVertically) {
        Clock()
        Spacer(Modifier.weight(1f))
        Told(chapter)
        Spacer(Modifier.weight(1f))
        if (book.isNotEmpty()) {
            Told(book)
            Spacer(Modifier.weight(1f))
        }
        Told(foot.percent)
    }
}

/**
 * The way through the book at the very foot of the page. `at`: the part of the book that is read; `from` and `to`: where the open chapter begins and
 * ends in it. Nothing to press: a press into the middle of the page raises the arc of all chapters.
 */
@Composable
internal fun BookLine(at: Float, from: Float, to: Float, paper: Color, colour: Color, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val c = look.goal
    val goal = at.coerceIn(0f, 1f)
    // A page further the lamp stands there together with the page: nothing is drawn once more for it. Only a jump through the book is seen as a way.
    val before = remember { floatArrayOf(goal) }
    val way = remember(goal) { (if (!look.still && abs(goal - before[0]) > 0.01f) Animatable(before[0]) else null).also { before[0] = goal } }
    LaunchedEffect(way) { way?.animateTo(goal, answering()) }
    // The one drop of colour on the page, if it can be seen on this paper.
    val lamp = if (!c.eink && contrast(c.lamp.toArgb(), paper.toArgb()) >= 2.2f) c.lamp else colour
    Canvas(modifier.height(6.dp)) {
        val y = size.height / 2
        val x = { share: Float -> size.width * share }
        drawLine(colour, Offset(0f, y), Offset(size.width, y), 1.dp.toPx(), alpha = if (c.eink) 0.5f else 0.26f)
        // The open chapter, never thinner than can be seen among hundreds of others.
        val wide = maxOf(x(to - from), 10.dp.toPx())
        val left = (x((from + to) / 2) - wide / 2).coerceIn(0f, (size.width - wide).coerceAtLeast(0f))
        drawLine(colour, Offset(left, y), Offset(left + wide, y), 2.dp.toPx(), StrokeCap.Round, alpha = if (c.eink) 1f else 0.62f)
        val dot = Offset(x(way?.value ?: goal).coerceIn(2.5.dp.toPx(), size.width - 2.5.dp.toPx()), y)
        drawCircle(paper, 4.dp.toPx(), dot)
        drawCircle(lamp, 2.6.dp.toPx(), dot)
    }
}
