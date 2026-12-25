package dev.orbit.reader.stats

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.say.t

// What opens in place when a piece of a chart is chosen: a band behind the piece runs down into a panel, and the two are
// one shape. A day of a week or a month and a month of a year open alike.

/**
 * The band of the chosen piece, open at its foot, where the panel begins. Both let the light of the page through, so they
 * must not lie on each other; but under the first and the last piece the round corner of the panel is filled, or the two
 * would not be one shape. Kept between two frames for these corners.
 */
internal class Band {
    private val corners = Path()
    private var made = Size.Zero

    /** `through`: the band comes in from a chart above. */
    fun DrawScope.draw(left: Float, width: Float, inks: Inks, top: Float = 0f, through: Boolean = false) {
        val round = CornerRadius(minOf(TOUCH_ROUND.toPx(), width / 2))
        val foot = size.height
        val deep = PANEL_ROUND.toPx()
        val from = if (through) -round.x else top
        if (inks.eink) {
            val line = 1.5.dp.toPx()
            clipRect(top = 0f, bottom = foot + deep) {
                drawRoundRect(inks.text, Offset(left + line / 2, from + line / 2), Size(width - line, foot + deep * 3), round, Stroke(line))
            }
            return
        }
        clipRect(top = 0f, bottom = foot) { drawRoundRect(inks.band, Offset(left, from), Size(width, foot - from + deep), round) }
        if (left >= deep && left + width <= size.width - deep) return
        if (made != size) {
            made = size
            corners.rewind()
            corners.moveTo(0f, foot)
            corners.lineTo(deep, foot)
            corners.arcTo(Rect(0f, foot, deep * 2, foot + deep * 2), -90f, -90f, false)
            corners.close()
            corners.moveTo(size.width, foot)
            corners.lineTo(size.width - deep, foot)
            corners.arcTo(Rect(size.width - deep * 2, foot, size.width, foot + deep * 2), -90f, 90f, false)
            corners.close()
        }
        clipRect(left, foot, left + width, foot + deep) { drawPath(corners, inks.band) }
    }
}

/** The left edge of the chosen piece gliding to its neighbour, null while none is chosen; a first choice does not come from somewhere else. */
@Composable
internal fun rememberGlide(key: Any?, to: Float?): () -> Float {
    val still = LocalInks.current.eink
    val left = remember(key) { Animatable(to ?: -1f) }
    LaunchedEffect(left, to) {
        if (to == null) left.snapTo(-1f)
        else if (still || left.value < 0f) left.snapTo(to)
        else left.animateTo(to, following())
    }
    // Until the first frame has put it there, it is where it belongs, not at the edge.
    return { if (left.value >= 0f) left.value else to ?: 0f }
}

/** Comes out from under the chart above it and goes back there. */
@Composable
internal fun Unfold(open: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val still = LocalInks.current.eink
    AnimatedVisibility(
        open, modifier,
        enter = if (still) EnterTransition.None else expandVertically(changing(), Alignment.Top) + fadeIn(changing()),
        exit = if (still) ExitTransition.None else shrinkVertically(changing(), Alignment.Top) + fadeOut(changing()),
    ) { content() }
}

/** What a panel is about: in full, shorter for a narrow screen, and the widest short title that may come to stand in the same place. */
internal class PanelTitle(val whole: String, val short: String = whole, val widest: String = short)

/** Hardly any day and any month has a longer line of numbers. */
private fun longAmounts() = amounts(24 * 3600.0 + 1200, 555_555)

/**
 * The panel itself: what it is, how much was read, the way inside, and the books. It has the same height whatever is
 * chosen, so nothing below it jumps while a finger runs over the chart.
 */
@Composable
internal fun OpenPanel(
    title: PanelTitle, detail: String,
    /** The words of the way inside, and the way itself: null when there is nothing. */
    action: String, open: (() -> Unit)?,
    books: List<ReportBook>, about: (String) -> Unit,
    /** Between the head and the books. */
    middle: (@Composable () -> Unit)? = null,
) {
    val inks = LocalInks.current
    val shape = RoundedCornerShape(PANEL_ROUND)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(if (inks.eink) inks.surface else inks.band)
            .then(if (inks.eink) Modifier.border(1.5.dp, inks.text, shape) else Modifier)
            .padding(bottom = 12.dp)
    ) {
        BoxWithConstraints(
            Modifier
                .fillMaxWidth()
                .then(if (open == null) Modifier else Modifier.clickable(onClickLabel = action, role = Role.Button, onClick = open))
                .padding(start = 16.dp, end = 14.dp, top = 12.dp)
        ) { PanelHead(title, detail, action.takeIf { open != null }, linkWidth(action), maxWidth, middle) }
        Spacer(Modifier.height(8.dp))
        // Two lines of a name and one of its time.
        val row = 62.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
        Row(Modifier.fillMaxWidth().height(row).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            val shown = books.take(2)
            for (book in shown) SmallBook(book, shown.map { it.name }, Modifier.weight(1f)) { about(book.id) }
            // The others are inside.
            if (books.size > 2) Row(
                Modifier.fillMaxHeight().clip(RoundedCornerShape(TOUCH_ROUND)).clickable(enabled = open != null, role = Role.Button) { open?.invoke() }
                    .padding(horizontal = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) { LinkWords(t("app.stats.books.more.button", "n" to books.size - 2)) }
        }
    }
}

/** How much room [LinkWords] take with these words, and the air before them. */
@Composable
private fun linkWidth(words: String): Dp {
    val measurer = rememberTextMeasurer(1)
    val style = MaterialTheme.typography.labelLarge
    return with(LocalDensity.current) { measurer.measure(words, style, softWrap = false).size.width.toDp() } + 30.dp
}

/**
 * The title with the way inside at the end of its line; where even the short title has no room beside it, the way goes
 * below. Numbers have a line of their own: cut off they would be other numbers. `action` is null when nothing is inside.
 */
@Composable
private fun PanelHead(title: PanelTitle, detail: String, action: String?, link: Dp, width: Dp, middle: (@Composable () -> Unit)?) {
    val inks = LocalInks.current
    val measurer = rememberTextMeasurer(4)
    val heading = MaterialTheme.typography.titleSmall
    val numbers = MaterialTheme.typography.bodyMedium
    val room = with(LocalDensity.current) { width.roundToPx() to (width - link).roundToPx() }
    fun wide(text: String, style: TextStyle) = measurer.measure(text, style, softWrap = false).size.width
    // Not by the title that stands here now: the height may not change under a running finger.
    val beside = wide(title.widest, heading) <= room.second
    val lines = if (wide(longAmounts(), numbers) <= room.first) 1 else 2
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            val fits = wide(title.whole, heading) <= if (beside) room.second else room.first
            Text(if (fits) title.whole else title.short, Modifier.weight(1f), style = heading, color = inks.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (beside && action != null) LinkWords(action)
        }
        Text(detail, style = numbers, color = inks.quiet, minLines = lines, maxLines = lines)
        if (middle != null) {
            Spacer(Modifier.height(12.dp))
            middle()
        }
        if (!beside) Row(Modifier.height(48.dp), verticalAlignment = Alignment.CenterVertically) { if (action != null) LinkWords(action) }
    }
}

@Composable
private fun SmallBook(book: ReportBook, row: List<String>, modifier: Modifier, open: () -> Unit) {
    val time = MaterialTheme.typography.labelMedium
    Row(
        modifier
            .fillMaxHeight()
            .clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(onClickLabel = t("ui.about"), role = Role.Button, onClick = open)
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        SpineCover(book, 31.dp)
        Column(Modifier.padding(start = 10.dp)) {
            Name(book.name, bookStyle(16), row = row)
            // Large letters shrink here rather than cut the time off.
            Text(
                duration(book.seconds), style = time, color = LocalInks.current.quiet, maxLines = 1, softWrap = false,
                autoSize = TextAutoSize.StepBased(minFontSize = 8.sp, maxFontSize = time.fontSize)
            )
        }
    }
}
