package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.CacheDrawScope
import androidx.compose.ui.draw.DrawResult
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.look.CoverMeasure
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.roundToInt

/** The end of a spine in the colour the book has in the charts. */
private val END = 8.dp
/** Around the cover and the words of a lifted book. */
private val CARD_AIR = 14.dp
/** The room beside a large pile for its measure. */
private val PAPER = 36.dp

/** How the pile lies in its width, and what its books tell. */
private class PileRoom(
    /** Width of a lifted book; the others are a little shorter. */
    val wide: Dp,
    /** Large letters in a small width: the numbers go under the title. */
    val narrow: Boolean,
    /** Time, or words, of the whole period. */
    val total: Double,
    /** A single book lies straight and has no share. */
    val alone: Boolean,
    val byWords: Boolean,
) {
    // Books of a real pile are not equally long and nobody lays them exactly on each other.
    private fun hash(book: ReportBook) = spineHash(book.id + book.title)
    fun shift(book: ReportBook): Dp = if (alone) 0.dp else 5.dp * (hash(book) % 6)
    fun length(book: ReportBook): Dp = wide - if (alone) 0.dp else 25.dp + (if (narrow) 0.dp else 5.dp) * (hash(book) / 7 % 3)

    fun amount(book: ReportBook): String = if (byWords) shortWords(book.words.toLong()) else duration(book.seconds)
    fun share(book: ReportBook): String? = if (alone) null else percent(book.amount(byWords) / total.coerceAtLeast(1.0))
}

private fun ReportBook.amount(byWords: Boolean): Double = if (byWords) words.toDouble() else seconds

/**
 * Books lying on each other, the longest read at the bottom. A tap lifts one out: it turns its cover to the reader and
 * lights its days in the chart above. `large` is the pile of everything ever read, with the height it would have on
 * paper; otherwise it is the list of a period.
 */
@Composable
internal fun BookPile(
    books: List<ReportBook>,
    /** Time of the whole period, or its words, for the shares. */
    total: Double,
    lit: String?,
    /** A tap on a book; on the lit one, too. */
    onLit: (String) -> Unit,
    onOpen: (String) -> Unit,
    large: Boolean,
    modifier: Modifier = Modifier,
    /** How many books more than at first lie there with their titles; the page keeps it, so that it is as long as it was when one comes back to it. */
    more: Int = 0, onMore: () -> Unit = {},
    /** Says that a book can be taken out, until it was done once. */
    hint: Boolean = false,
    byWords: Boolean = false,
) {
    if (books.isEmpty()) return
    val inks = LocalInks.current
    val order = remember(books, byWords) { books.sortedByDescending { it.amount(byWords) } }
    val first = if (large) 12 else 7
    val limit = first + more
    // A bundle of one or two thin books would take as much room as the books themselves.
    val top = if (order.size <= limit + 2) order else order.take(limit)
    // A lit book from the bundle lies on top of the pile, wherever it was lit.
    val raised = order.drop(top.size).firstOrNull { it.id == lit }
    val shown = remember(top, raised) { top + listOfNotNull(raised) }
    val rest = order.drop(top.size) - setOfNotNull(raised)
    val anyLit = shown.any { it.id == lit }
    val words = remember(books) { books.sumOf { it.words.toLong() } }
    // Less than a finger of paper is not worth a measure.
    val paper = large && paperMillimetres(words) >= 10
    val fall = remember { Animatable(if (inks.eink) 1f else 0f) }
    LaunchedEffect(fall) { fall.animateTo(1f, tween(400, easing = LinearEasing)) }

    BoxWithConstraints(modifier.fillMaxWidth()) {
        val scale = LocalDensity.current.fontScale
        val narrow = maxWidth / scale < 270.dp
        val marked = paper && !narrow
        val wide = if (marked) maxWidth - PAPER else maxWidth
        val room = remember(wide, narrow, total, shown.size, byWords) { PileRoom(wide, narrow, total, alone = shown.size == 1, byWords) }
        // Large letters: a long title takes two lines, and the numbers stand under it. Of a few books each is thick enough
        // for its numbers to stand over each other.
        val long = narrow && shown.any { it.name.length > 17 }
        val least = (if (long) 58.dp else if (narrow) 40.dp else if (shown.size <= 3) 42.dp else 20.dp) * scale + 16.dp
        val most = maxOf(if (large) 108.dp else 84.dp, least)
        val heights = remember(shown, least, large, byWords) {
            // Few books are thick, many are thin: the pile stays about as high as a screen has room for. What comes out
            // of the bundle is thin, or all the others would grow when it is opened.
            val head = shown.take(first + 2)
            val each = least * (if (narrow) 1.15f else if (!large) 1.25f else if (head.size <= 6) 1.75f else 1.5f)
            val thick = spineHeights(head.map { it.amount(byWords) }, each.value * head.size, least.value, most.value)
            (thick + List(shown.size - head.size) { least.value }).map { it.dp }
        }
        val colours = LocalBookInks.current
        val density = LocalDensity.current
        val measurer = rememberTextMeasurer(64)
        val small = MaterialTheme.typography.labelMedium
        val texts = remember(shown, heights, room, inks, colours, density, measurer, small) {
            SpineWriter(density, measurer, inks, colours, room, small).write(shown, heights)
        }
        Column {
            Column(
                if (marked) Modifier.paperMark(paperHeight(words)) else Modifier,
                Arrangement.spacedBy(if (inks.eink) (-1).dp else 2.dp)
            ) {
                if (rest.isNotEmpty()) PileRest(rest, byWords, onMore)
                for (index in shown.indices.reversed()) {
                    val book = shown[index]
                    // From the bottom up, each a little later than the one it falls on.
                    val late = index.toFloat() / shown.size * 0.5f
                    val falling = Modifier.graphicsLayer {
                        val part = Out.transform(((fall.value - late) / 0.5f).coerceIn(0f, 1f))
                        translationY = -28.dp.toPx() * (1 - part)
                        alpha = part
                    }
                    Spine(
                        book, heights[index], room, texts[index], lifted = book.id == lit, dimmed = anyLit && book.id != lit,
                        lift = { onLit(book.id) }, open = { onOpen(book.id) }, falling
                    )
                }
            }
            val fact = if (large) paperText(words) else null
            if (fact != null) Facts(fact, Modifier.padding(top = 12.dp))
            if (hint) Hint(t("app.charts.pile.hint"), Modifier.padding(top = 12.dp), tap = true)
        }
    }
}

/** Beside the pile the measure of the same words on paper, as on a drawing of a carpenter. */
@Composable
private fun Modifier.paperMark(height: String): Modifier {
    val inks = LocalInks.current
    val measurer = rememberTextMeasurer(1)
    val style = axisStyle()
    val text = remember(measurer, style, height) { measurer.measure(height, style, maxLines = 1) }
    return drawWithCache {
        val line = 1.dp.toPx()
        val tick = 5.dp.toPx()
        val x = size.width - text.size.width / 2f
        val half = text.size.height / 2f + tick
        val low = size.height - line / 2
        val color = if (inks.eink) inks.text else inks.quiet
        onDrawBehind {
            drawLine(color, Offset(x - tick, line / 2), Offset(x + tick, line / 2), line)
            drawLine(color, Offset(x - tick, low), Offset(x + tick, low), line)
            drawLine(color, Offset(x, 0f), Offset(x, center.y - half), line)
            drawLine(color, Offset(x, center.y + half), Offset(x, size.height), line)
            drawText(text, inks.text, Offset(size.width - text.size.width, center.y - text.size.height / 2f))
        }
    }.padding(end = PAPER)
}

/** One book of the pile; lifted it is as high as its card. */
@Composable
private fun Spine(
    book: ReportBook, height: Dp, room: PileRoom, text: SpineText, lifted: Boolean, dimmed: Boolean,
    lift: () -> Unit, open: () -> Unit, modifier: Modifier,
) {
    val still = LocalInks.current.eink
    val ink = LocalBookInks.current.of(book.id)
    // Large enough for the card; the strip on the back takes its part of the same picture.
    val cover = rememberCover(book.coverPath, 104.dp)
    val up by animateFloatAsState(if (lifted) 1f else 0f, if (still) snap() else changing(), label = "lift")
    val dim by animateFloatAsState(if (dimmed) 1f else 0f, if (still) snap() else changing(), label = "dim")
    val opened by remember { derivedStateOf { up > 0f } }
    val out by remember { derivedStateOf { up == 1f } }
    // The card of a book that lies low comes out below the edge of the screen: then the page follows it. Only after a tap
    // here: one that comes back finds the page where it stood, and one that taps the ribbon goes on looking at the days.
    val view = remember { BringIntoViewRequester() }
    var tapped by remember { mutableStateOf(false) }
    LaunchedEffect(out) {
        if (out && tapped) view.bringIntoView()
        tapped = false
    }
    val told = if (room.byWords) words(book.words.toLong()) else room.amount(book)
    val said = saidTogether(listOf(book.title, book.author, told, room.share(book).orEmpty(), if (book.onShelf) "" else t("ui.state.gone")))
    val label = if (lifted) t("app.charts.pile.down.spoken") else t("app.charts.pile.lift.spoken")
    val silent = remember { MutableInteractionSource() }
    Layout(
        content = {
            SpineBack(book, ink, cover, height, room, text)
            if (opened) SpineCard(book, ink, room, open)
        },
        modifier
            .graphicsLayer {
                // On e-ink a grey is a cloud of dots; there the frame of the lifted book has to do.
                if (!still) alpha = 1 - 0.55f * dim
                // The card is as high as it will be from the start and comes out from under the next book.
                clip = up > 0f
            }
            .bringIntoViewRequester(view)
            .semantics { contentDescription = said; selected = lifted }
            .clickable(silent, null, role = Role.Button, onClickLabel = label) {
                tapped = !lifted
                lift()
            }
    ) { measurables, constraints ->
        val back = measurables[0].measure(Constraints.fixed(room.length(book).roundToPx(), height.roundToPx()))
        val card = measurables.getOrNull(1)?.measure(Constraints.fixedWidth(room.wide.roundToPx()))
        val high = if (card == null) back.height else back.height + ((card.height - back.height) * up).roundToInt()
        layout(constraints.maxWidth, high) {
            back.placeWithLayer((room.shift(book).roundToPx() * (1 - up)).roundToInt(), 0) { alpha = 1 - (up * 2.5f).coerceAtMost(1f) }
            card?.placeWithLayer(0, 0) { alpha = ((up - 0.15f) / 0.6f).coerceIn(0f, 1f) }
        }
    }
}

// ---- The back.

/** Where the numbers stand on a spine: beside the title, or under it when the book is thick, or when large letters leave no room beside. */
private enum class SpineAside { Row, Under }

/** What is written on a spine, measured once; `note` says of a book that is gone why it is so pale. */
private class SpineText(
    val volume: TextLayoutResult?, val title: TextLayoutResult, val note: TextLayoutResult?, val time: TextLayoutResult, val share: TextLayoutResult?,
    val aside: SpineAside, val size: Float,
)

/** The room of a share with the air before it. The shares of a pile stand under each other, so each has at least that of "10 %". */
private fun Density.shareRoom(share: TextLayoutResult): Int = share.size.width.coerceAtLeast(28.sp.roundToPx()) + 7.dp.roundToPx()

/** Whether a title is written out: neither cut off nor broken inside a word. */
private fun TextLayoutResult.whole(): Boolean {
    val text = layoutInput.text.text
    val broken = (0 until lineCount - 1).any { line -> text[getLineEnd(line) - 1].let { !it.isWhitespace() && it !in "-–—/" } }
    return !broken && !hasVisualOverflow && !isLineEllipsized(lineCount - 1)
}

/** From this thickness on the numbers stand under the title, as on a book of the shelf that lies on its side. */
private const val THICK = 58f
/** The line of the numbers with the air around both. */
private const val UNDER = 31f

/**
 * Sizes and numbers of lines to try for a title on a back so thick, the best first. The largest letters win, and of two sizes that
 * hardly differ the one that needs fewer lines. The thickness is given in letters of the size the reader has set.
 */
internal fun titleSizes(tall: Float, under: Boolean, narrow: Boolean): List<Pair<Float, Int>> {
    // So large are the letters then that rather smaller ones are taken than a word broken.
    if (narrow) return listOf(18f to 1, 16.5f to 1) + if (tall >= 60) listOf(16.5f to 2, 14.5f to 2, 12.5f to 2) else listOf(14.5f to 1)
    val room = if (under) tall - UNDER else tall - 9f
    val least = 15f
    val tries = (1..3).flatMap { lines ->
        val size = (room / (lines * 1.17f)).coerceAtMost(if (lines == 1) 27f else if (lines == 2) 23f else 19f)
        listOf(1f, 0.9f, 0.81f, 0.73f).map { size * it to lines }.filter { it.first >= least }
    }
    val last = tries.maxOfOrNull { it.second } ?: 1
    return tries.sortedByDescending { (size, lines) -> size * (1.12f - 0.12f * lines) } + (least to last)
}

/** A long title at the bottom of the pile makes the others smaller, but not smaller than this. */
private const val SMALLEST_CAP = 17f

/** Writes the backs of a pile: no title is larger than that of a book that was read longer. */
private class SpineWriter(
    private val density: Density, private val measurer: TextMeasurer, private val inks: Inks, private val colours: BookInks, private val room: PileRoom,
    small: TextStyle,
) {
    private val numbers = small.copy(fontWeight = FontWeight.Bold)
    /** At the end of a back the time stands alone, in the letters of all large numbers; under a title it is a part of the small line. */
    private val figures = figureLetters(19.5f).copy(lineHeight = TextUnit.Unspecified)

    fun write(books: List<ReportBook>, heights: List<Dp>): List<SpineText> {
        fun all(shares: Boolean): List<SpineText>? {
            var cap = Float.MAX_VALUE
            return books.mapIndexed { index, book -> (write(book, heights[index], cap, shares) ?: return null).also { cap = it.size.coerceIn(SMALLEST_CAP, cap) } }
        }
        // A share here and none there would make one ask why: they stand at the end of all thin backs or of none.
        return all(shares = true) ?: all(shares = false).orEmpty()
    }

    /** The time under a title in smaller letters, where it would run over the end of the back. */
    private fun within(book: ReportBook, time: TextLayoutResult, color: Color, room: Int): TextLayoutResult =
        if (time.size.width <= room) time
        else measurer.measure(this.room.amount(book), numbers.smaller(room * 0.98f / time.size.width, density).copy(color = color), maxLines = 1, softWrap = false)

    /** Null when a title, that would be seen as a whole, has to give way to the share beside it. */
    private fun write(book: ReportBook, height: Dp, cap: Float, shares: Boolean): SpineText? = with(density) {
        val ink = colours.of(book.id)
        val on = if (book.onShelf || inks.eink) ink.on else if (inks.dark) mix(ink.on, inks.surface, 0.3f) else inks.text
        // What matters less is written lighter, not paler: on the odd cloth a pale letter could not be read.
        fun small(text: String, weight: FontWeight = FontWeight.Bold) = measurer.measure(text, numbers.copy(color = on, fontWeight = weight), maxLines = 1, softWrap = false)
        val tall = height.value / fontScale
        val under = room.narrow || tall >= THICK
        val time = if (under) small(room.amount(book)) else measurer.measure(room.amount(book), figures.copy(color = on), maxLines = 1, softWrap = false)
        val whole = (room.length(book) - spineLeft(book, height, room, inks.eink) - 12.dp).roundToPx()
        val sizes = titleSizes(tall, under, room.narrow).map { (size, lines) -> minOf(size, cap) to lines }.distinct()
        // The number of the volume is a figure as on the shelf: large, narrow and lit.
        fun volume(size: Float) = if (book.number.isEmpty()) null
        else measurer.measure(book.number, figureLetters(size * 1.28f).copy(color = if (book.onShelf) ink.shine else on), maxLines = 1, softWrap = false)
        fun title(size: Float, lines: Int, wide: Int) = measurer.measure(
            book.name, titleLetters(size, FontWeight.Medium, size * 1.17f).copy(color = on), TextOverflow.Ellipsis, softWrap = lines > 1, maxLines = lines,
            constraints = Constraints(maxWidth = wide.coerceAtLeast(1))
        )
        fun beside(volume: TextLayoutResult?) = if (volume == null) 0 else volume.size.width + 9.dp.roundToPx()
        val share = if (under || shares) room.share(book)?.let { small(it, FontWeight.Medium) } else null
        if (under) {
            for ((index, step) in sizes.withIndex()) {
                val (size, lines) = step
                val volume = volume(size)
                val room = whole - beside(volume)
                val written = title(size, lines, room)
                val fits = share == null || time.size.width + 10.dp.roundToPx() + share.size.width <= room
                // The last one is taken in any case, cut off or not.
                if (index == sizes.lastIndex || written.whole()) return SpineText(volume, written, null, within(book, time, on, room), share.takeIf { fits }, SpineAside.Under, size)
            }
        }
        val free = whole - time.size.width - 10.dp.roundToPx()
        val column = if (share != null) shareRoom(share) else 0
        /** The largest letters in which the title is seen as a whole in this width. */
        fun best(wide: Int): SpineText? = sizes.firstNotNullOfOrNull { (size, lines) ->
            val volume = volume(size)
            val written = title(size, lines, wide - beside(volume))
            SpineText(volume, written, null, time, share, SpineAside.Row, size).takeIf { written.whole() }
        }
        val alone = best(free)
        if (alone == null) {
            // Cut off anyway, it is cut a little earlier.
            val (size, lines) = sizes.last()
            val volume = volume(size)
            return SpineText(volume, title(size, lines, free - column - beside(volume)), null, time, share, SpineAside.Row, size)
        }
        val text = (if (column == 0) alone else best(free - column)) ?: return null
        // For the share a title may become a little smaller, but not lose its place in the pile.
        if (text.title.lineCount != alone.title.lineCount || text.size < alone.size * 0.8f) return null
        if (book.onShelf) return text
        val note = small(t("app.charts.pile.gone.short"), FontWeight.Medium)
        val wide = beside(text.volume) + (0 until text.title.lineCount).maxOf { text.title.getLineRight(it) }
        SpineText(text.volume, text.title, note.takeIf { wide + it.size.width + 24.dp.roundToPx() < free - column }, time, share, SpineAside.Row, text.size)
    }
}

/** The strip of the cover on a back; on a narrow pile the words need the room more than the picture. */
private fun stripWidth(book: ReportBook, height: Dp, room: PileRoom): Dp {
    if (book.coverPath == null) return 0.dp
    val widest = if (room.narrow) 56.dp else if (room.length(book) < 330.dp) 66.dp else 84.dp
    return (height * 0.6f + 16.dp).coerceIn(38.dp, widest)
}

/** How far the cloth covers the strip along the slant, against the thickness of the book. */
private const val SLANT = 0.3f

/** Where the words of a back begin: a little before the end of the strip, for the slant gives them room at the foot. */
private fun spineLeft(book: ReportBook, height: Dp, room: PileRoom, eink: Boolean): Dp =
    if (eink) 26.dp else END + 10.dp + stripWidth(book, height, room).let { if (it > 0.dp) it - height * SLANT / 4 else it }

/** The back of a book: an end in the colour of its columns, a strip of the cover, the light on the edge of the cloth, the title and the time. */
@Composable
private fun SpineBack(book: ReportBook, ink: BookInk, cover: Cover, height: Dp, room: PileRoom, text: SpineText) {
    val inks = LocalInks.current
    val measure = LocalTints.current.of(book.id).measure
    val left = spineLeft(book, height, room, inks.eink)
    val strip = if (cover.expected) stripWidth(book, height, room) else 0.dp
    Spacer(
        Modifier.clearAndSetSemantics { }.drawWithCache {
            if (inks.eink) paperSpine(inks, ink, book.onShelf, left.toPx(), text)
            else clothSpine(inks, ink, book.onShelf, cover.picture, measure, strip.toPx(), left.toPx(), text)
        }
    )
}

private fun CacheDrawScope.dashes(): PathEffect = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 4.dp.toPx()))

/** On e-ink a frame, and the pattern the book has in the charts. */
private fun CacheDrawScope.paperSpine(inks: Inks, ink: BookInk, here: Boolean, left: Float, text: SpineText): DrawResult {
    val frame = Stroke(1.dp.toPx(), pathEffect = if (here) null else dashes())
    return onDrawBehind {
        drawRect(inks.surface)
        drawBlock(Rect(0f, 0f, 18.dp.toPx(), size.height), ink.ink, 0f)
        drawRect(inks.text, style = frame)
        drawWords(text, left)
    }
}

private fun CacheDrawScope.clothSpine(
    inks: Inks, ink: BookInk, here: Boolean, cover: ImageBitmap?, measure: CoverMeasure?, strip: Float, left: Float, text: SpineText,
): DrawResult {
    val end = END.toPx()
    val whole = Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, size), CornerRadius(PIECE_ROUND.toPx()))) }
    // A book that is no longer on the shelf is only a shadow of itself; on paper its words are dark then.
    fun body(cloth: Color) = if (here) cloth else mix(inks.surface, cloth, if (inks.dark) 0.35f else 0.2f)
    // The lamp stands on the left.
    val cloth = Brush.horizontalGradient(0f to body(ink.deep), 0.28f to body(ink.deep), 1f to body(ink.foot))
    val slant = size.height * SLANT
    val picture = Path().apply {
        moveTo(end, 0f)
        lineTo(end + strip, 0f)
        lineTo(end + strip - slant, size.height)
        lineTo(end, size.height)
        close()
    }
    val frame = Stroke(1.dp.toPx(), pathEffect = dashes())
    val hair = 1.dp.toPx()
    val edge = 1.5.dp.toPx()
    val veil = (measure?.veil(false) ?: 1f) * if (here) 0.9f else 0.62f
    return onDrawBehind {
        clipPath(whole) {
            drawRect(cloth)
            if (strip > 0f) {
                if (cover == null) drawPath(picture, ink.bar, alpha = 0.3f)
                else clipPath(picture) { drawCover(cover, measure, end, strip, veil) }
                drawLine(ink.shine, Offset(end + strip, 0f), Offset(end + strip - slant, size.height), edge, alpha = 0.75f)
            }
            drawRect(ink.bar, Offset.Zero, Size(end, size.height))
            // The upper edge catches the light, the lower one lies in the shadow of the pile.
            drawRect(ink.on, Offset.Zero, Size(size.width, hair), alpha = 0.12f)
            drawRect(Color.Black, Offset(0f, size.height - edge), Size(size.width, edge), alpha = 0.16f)
        }
        if (!here) drawPath(whole, ink.bar, style = frame)
        drawWords(text, left)
    }
}

/**
 * The busiest part of a cover in the form of the strip, the same as on the spine that stands on the shelf. On most covers the title
 * stands below: pieces of its letters are no picture.
 */
private fun DrawScope.drawCover(cover: ImageBitmap, measure: CoverMeasure?, left: Float, wide: Float, alpha: Float) {
    val (x, y, share) = if (measure == null) Triple(0.08f, 0.08f, 0.84f) else Triple(measure.left, measure.top, measure.size)
    val across = minOf(share * cover.width, cover.height * 0.6f * wide / size.height)
    val down = across * size.height / wide
    fun from(middle: Float, long: Float, all: Int) = (middle - long / 2).coerceIn(0f, (all - long).coerceAtLeast(0f))
    val top = from((y + share / 2) * cover.height, down, cover.height).coerceAtMost((0.74f * cover.height - down).coerceAtLeast(0f))
    val corner = IntOffset(from((x + share / 2) * cover.width, across, cover.width).roundToInt(), top.roundToInt())
    val seen = IntSize(across.roundToInt().coerceIn(1, cover.width - corner.x), down.roundToInt().coerceIn(1, cover.height - corner.y))
    drawImage(cover, corner, seen, IntOffset(left.roundToInt(), 0), IntSize(wide.roundToInt(), size.height.roundToInt()), alpha = alpha)
}

private fun DrawScope.drawWords(text: SpineText, left: Float) {
    fun middle(words: TextLayoutResult) = (size.height - words.size.height) / 2f
    var x = left
    val time = text.time
    val share = text.share
    if (text.aside == SpineAside.Under) {
        // The letters have air of their own above and below: both lines stand closer than their boxes would.
        val tight = 2.dp.toPx()
        val high = text.title.size.height + time.size.height - tight
        val top = (size.height - high) / 2f
        text.volume?.let {
            // The figure stands on the line of the first words, or in the middle of two.
            val at = if (text.title.lineCount == 1) top + text.title.firstBaseline - it.firstBaseline else top + (text.title.size.height - it.size.height) / 2f
            drawText(it, topLeft = Offset(x, at))
            x += it.size.width + 9.dp.toPx()
        }
        drawText(text.title, topLeft = Offset(x, top))
        val under = top + text.title.size.height - tight
        drawText(time, topLeft = Offset(x, under))
        if (share != null) drawText(share, topLeft = Offset(x + time.size.width + 9.dp.toPx(), under))
        return
    }
    text.volume?.let {
        drawText(it, topLeft = Offset(x, if (text.title.lineCount == 1) middle(text.title) + text.title.firstBaseline - it.firstBaseline else middle(it)))
        x += it.size.width + 9.dp.toPx()
    }
    drawText(text.title, topLeft = Offset(x, middle(text.title)))
    // Everything on the back stands on one line, whatever letters it has; beside two lines the figures stand in the middle.
    val line = if (text.title.lineCount == 1) middle(text.title) + text.title.firstBaseline else (size.height + time.layoutInput.style.fontSize.toPx() * FIGURE_HIGH) / 2f
    fun stand(words: TextLayoutResult, x: Float) = drawText(words, topLeft = Offset(x, line - words.firstBaseline))
    val right = size.width - 12.dp.toPx()
    val edge = if (share == null) right else right - shareRoom(share)
    if (share != null) stand(share, right - share.size.width)
    stand(time, edge - time.size.width)
    text.note?.let { stand(it, edge - time.size.width - 14.dp.toPx() - it.size.width) }
}

// ---- The lifted book.

/** Its cover, its numbers and the way to its own page. */
@Composable
private fun SpineCard(book: ReportBook, ink: BookInk, room: PileRoom, open: () -> Unit) {
    val inks = LocalInks.current
    val cover = if (room.narrow) 84.dp else 104.dp
    val before = if (inks.eink) CARD_AIR else END + CARD_AIR
    val round = RoundedCornerShape(4.dp)
    Row(
        Modifier.fillMaxWidth().clip(round).drawWithCache {
            val light = Brush.horizontalGradient(listOf(ink.deep, mix(ink.deep, ink.foot, 0.6f)))
            onDrawBehind {
                if (inks.eink) {
                    drawRect(inks.surface)
                    drawRoundRect(inks.text, style = Stroke(2.dp.toPx()), cornerRadius = CornerRadius(4.dp.toPx()))
                } else {
                    drawRect(light)
                    drawRect(ink.bar, Offset.Zero, Size(END.toPx(), size.height))
                }
            }
        }.padding(start = before, end = CARD_AIR, top = CARD_AIR, bottom = CARD_AIR).height(IntrinsicSize.Min),
    ) {
        // The picture is there already, from the strip on the back.
        BookCover(book, cover, Modifier.clickable(onClickLabel = t("app.charts.book"), role = Role.Button, onClick = open), RoundedCornerShape(3.dp))
        Spacer(Modifier.width(CARD_AIR))
        CardWords(book, ink, room, room.wide - cover - before - CARD_AIR * 2, open, Modifier.fillMaxHeight())
    }
}

@Composable
private fun CardWords(book: ReportBook, ink: BookInk, room: PileRoom, wide: Dp, open: () -> Unit, modifier: Modifier) {
    val small = MaterialTheme.typography.bodySmall
    val state = when {
        !book.onShelf -> t("app.charts.pile.book.gone")
        progress(book.percent) == 100 -> t("app.charts.pile.book.finished")
        else -> t("app.charts.pile.book.part", "percent" to t("ui.percent", "n" to progress(book.percent)))
    }
    val series = bookName(book.title, book.series, book.number).place()
    Column(modifier.width(wide)) {
        Text(book.name, maxLines = 6, overflow = TextOverflow.Ellipsis, style = unbroken(listOf(book.name), bookStyle(21, ink.on), wide))
        if (book.author.isNotEmpty()) Text(book.author, style = small, color = ink.on, maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (series.isNotEmpty()) Text(series, style = small, color = ink.on, maxLines = 2, overflow = TextOverflow.Ellipsis)
        // A fixed room: the card asks its words how high they are before it lays them out.
        val count = book.words.toLong()
        val figures = if (room.byWords) wordsParts(count) else durationParts(book.seconds)
        Figures(figures, 38, 150.dp, Modifier.padding(top = 4.dp), color = ink.shine, quiet = ink.on)
        Text(if (room.byWords) duration(book.seconds) else words(count), style = small, color = ink.on)
        Spacer(Modifier.weight(1f))
        if (room.narrow) Text(state, style = small, color = ink.on)
        // The words end where the cover ends, the button reaches further.
        Row(Modifier.fillMaxWidth().offset(y = 14.dp), Arrangement.End, Alignment.CenterVertically) {
            if (!room.narrow) Text(state, Modifier.weight(1f), style = small, color = ink.on)
            Link(t("app.charts.book"), Modifier.padding(start = 8.dp), ink.shine, open)
        }
    }
}

// ---- The bundle.

/** What does not fit into the pile with a title: thin books on top of it, and how many they are. */
@Composable
private fun PileRest(rest: List<ReportBook>, byWords: Boolean, more: () -> Unit) {
    val inks = LocalInks.current
    val colours = LocalBookInks.current
    val thin = rest.take(14).asReversed()
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(role = Role.Button, onClickLabel = t("app.charts.pile.more.spoken"), onClick = more).heightIn(min = 48.dp),
        verticalAlignment = Alignment.Bottom
    ) {
        Spacer(
            Modifier.weight(1f).height((5.5.dp * thin.size).coerceAtLeast(30.dp)).drawWithCache {
                val step = size.height / thin.size
                val uneven = 5.dp.toPx()
                val areas = thin.mapIndexed { index, book ->
                    val hash = spineHash(book.id + book.title)
                    val right = size.width - uneven * (hash / 7 % 7)
                    Rect(uneven * (hash % 6), step * index, right, step * (index + 1) - 1.dp.toPx())
                }
                val line = Stroke(1.dp.toPx())
                val round = CornerRadius(1.5.dp.toPx())
                onDrawBehind {
                    areas.forEachIndexed { index, area ->
                        val ink = colours.of(thin[index].id)
                        if (inks.eink) return@forEachIndexed drawRect(inks.text, area.topLeft, area.size, style = line)
                        drawRoundRect(ink.deep, area.topLeft, area.size, round)
                        drawRect(ink.bar, area.topLeft, Size(END.toPx(), area.height))
                    }
                }
            }
        )
        Spacer(Modifier.width(14.dp))
        Column(Modifier.padding(bottom = 2.dp)) {
            Text(many("app.charts.pile.more", rest.size), style = MaterialTheme.typography.labelLarge, color = inks.link)
            val amount = if (byWords) shortWords(rest.sumOf { it.words.toLong() }) else duration(rest.sumOf { it.seconds })
            Text(amount, style = MaterialTheme.typography.labelMedium, color = inks.quiet)
        }
    }
}
