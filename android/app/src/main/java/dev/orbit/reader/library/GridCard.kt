package dev.orbit.reader.library

import android.graphics.Paint
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box as Stacked
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.progress
import kotlin.math.roundToInt

// One book of the grid: its cover, and under it its number and state, its name and its author.

/** What stands under a cover beside its number, in words as long as there is room for them. `inside`: behind the number, "Книга 2 не начата". */
internal fun cardWords(book: Book, inside: Boolean = false): String =
    if (book.way == Way.Reading || book.way == Way.Finished && book.stars > 0) "" else stateOf(book, inside)

/** One book of the grid: its cover, its number and state, its name and its author. */
@Composable
internal fun CoverCard(
    cell: CoverCell, open: Boolean, comes: Boolean, art: SpineArt, grid: GridState, left: Float, top: Float, state: ShelfState, hands: Hands, letters: Float,
) {
    val look = LocalLook.current
    val density = LocalDensity.current
    val book = cell.book
    val card = grid.plan.card
    val touch = remember { MutableInteractionSource() }
    val pressed by touch.collectIsPressedAsState()
    val lift = remember { Animatable(0f) }
    LaunchedEffect(pressed) { if (look.still) lift.snapTo(0f) else lift.animateTo(if (pressed) 1f else 0f, answering()) }
    // The mark of the open book goes over to another one together with the light.
    val mark = remember { Animatable(if (open) 1f else 0f) }
    LaunchedEffect(open) { (if (open) 1f else 0f).let { if (look.still) mark.snapTo(it) else mark.animateTo(it, turning()) } }
    val wide = (card * density.density).roundToInt()
    ArtInUse(art)
    remember(art, wide) { art.recallCover(wide) }
    LaunchedEffect(art, wide) {
        art.bringCover(wide, look.still)
        // For the way back into the shelf.
        art.bringStrip(density.density, still = true)
    }
    val layers = LocalLayers.current
    fun hang() {
        hands.lift(book)
        // Said once in a lifetime, with the first book that is pressed here.
        if (state.tellOnce()) layers.say(t("app.library.note.hung"))
    }
    val said = remember(book, open) { spoken(book).let { if (open) t("ui.list", "a" to it, "b" to t("app.library.book.open")) else it } }
    Stacked(
        Modifier
            .graphicsLayer {
                val (x, y, here) = grid.place(cell)
                translationX = (left + x) * density.density
                translationY = y * density.density
                alpha = here * ((state.spread - 0.6f) / 0.4f).coerceIn(0f, 1f)
                compositingStrategy = CompositingStrategy.ModulateAlpha
            }
            .size(card.dp, (card * 1.5f + 8f + 72f * letters).dp)
            .combinedClickable(
                touch, null, onLongClickLabel = t("app.library.book.menu.spoken"), onLongClick = {
                    val seat = grid.seat(cell, left, top)
                    state.openMenu(book, Rect(Offset(seat.left, seat.top) * density.density, Size(seat.front, seat.high) * density.density))
                },
                onClickLabel = if (open) t("ui.read") else t("app.library.book.hang.spoken")
            ) { if (open) (if (book.here) hands.read(book, null) else hands.fetch(book, false)) else hang() }
            .semantics { contentDescription = said }
    ) {
        Spacer(
            Modifier.size(card.dp, (card * 1.5f).dp).drawBehind {
                val c = look.now
                // Until everybody has landed the covers are drawn on their way.
                if (state.spread < 1f || state.inTheAir(book.id)) return@drawBehind
                val dp = density.density
                withTransform({ scale(dp, dp, Offset.Zero); translate(0f, -4f * lift.value) }) {
                    val high = card * 1.5f
                    if (!c.eink) drawCardShadow(card, high, c.dark, lift.value)
                    val light = if (!c.dark || c.eink) 1f else if (book.way == Way.Cloud) between(0.5f, 0.8f, lift.value) else between(0.9f, 1f, maxOf(mark.value, lift.value)) * art.veil
                    drawFront(art, 0f, card, high, light, c)
                    if (mark.value > 0f) drawOpenMark(card, high, mark.value, book.here, c)
                }
            }
        )
        Stacked(Modifier.offset(0.dp, (card * 1.5f + 8f).dp).width(card.dp)) { CardText(book, comes, { mark.value }, card, art.pens, letters) }
    }
}

/** The room around the covers of a row: its words are as high as the longest name in it asks for. */
internal fun cardAir(letters: Float, width: (String) -> Float) = CardAir(arc = 22f, name = 42f + 6f * (letters - 1f)) { book, card ->
    val name = cardTitle(book.name, card, letters, width)
    8f + letters * (17f + 2f + name.size * 1.17f * name.lines + if (name.author && book.author.isNotEmpty()) 17.5f else 0f) + 12f
}

/** The name of a book under its cover as it is written there: its letters, its lines, and whether there is room for the author below. */
internal class CardName(val size: Float, val text: String, val author: Boolean) {
    val lines: Int get() = text.count { it == '\n' } + 1
}

/** Letters are drawn a hair wider than they are measured, and a line may not break once more for that. */
private const val HAIR = 0.985f

/** As large as it goes without losing anything: smaller letters and up to four lines, before the end of a very long name is left out. */
internal fun cardTitle(name: String, card: Float, letters: Float, width: (String) -> Float): CardName {
    val words = name.split(' ', NBSP[0]).filter { it.isNotEmpty() }.ifEmpty { listOf("") }
    for ((size, most) in listOf((if (card > 125f) 17f else 16f) to 2, 14.5f to 3, 13.5f to 4, 12.5f to 4)) for (lines in 1..most) {
        val set = wrapTitle(words, lines, width) ?: break
        if (set.em * size * letters <= card * HAIR) return CardName(size, set.lines.joinToString("\n"), author = lines == 1)
    }
    // One endless word gets still smaller ones, everything else rather keeps those that are easy to read and leaves out its end.
    val endless = words.maxOf(width) * 12.5f * letters > card * HAIR
    if (endless) for (lines in 1..4) {
        val set = wrapTitle(words, lines, width) ?: break
        if (set.em * 11.5f * letters <= card * HAIR) return CardName(11.5f, set.lines.joinToString("\n"), author = lines == 1)
    }
    val size = if (endless) 11.5f else 13.5f
    return CardName(size, shortenTitle(words, 4, card * HAIR / (size * letters), width).joinToString("\n"), author = false)
}

/** `mark`: how much this is the open book. */
@Composable
private fun CardText(book: Book, comes: Boolean, mark: () -> Float, card: Float, pens: SpinePens, letters: Float) = Column {
    // While its file is on its way nothing else is told: beside the number there would be no room for it.
    val volume = if (comes || book.series.isEmpty() || book.number.isEmpty()) "" else t("app.library.book.volume", "n" to book.number)
    val words = if (comes) t("app.library.book.coming") else cardWords(book, inside = volume.isNotEmpty())
    // Its number and its state side by side, or only the sign of the state.
    val room = card / letters - (if (volume.isEmpty()) 0f else pens.smallLetters.width(volume) * 13f + 7f) - if (book.liked) 19f else 0f
    val tells = words.isNotEmpty() && pens.smallLetters.width(words) * 13f <= room
    Row(Modifier.width(card.dp).height((17f * letters).dp), verticalAlignment = Alignment.CenterVertically) {
        if (volume.isNotEmpty()) Words(volume, sayLetters(13f), Modifier.padding(end = 7.dp), maxLines = 1, softWrap = false) { quiet }
        if (tells) Words(words, sayLetters(13f), maxLines = 1, softWrap = false) { quiet }
        else CardMark(book, pens, letters.coerceAtMost(1.15f))
        if (book.liked) Sign(Signs.HEART, Modifier.padding(start = 6.dp), size = 13.dp, line = 1.4f, filled = true) { soft }
    }
    val name = remember(book.name, card, letters) { cardTitle(book.name, card, letters, pens.letters.getValue(SpineFace.Serif).width) }
    // Its lines are broken already.
    val letterOf = titleLetters(name.size, FontWeight.Medium, name.size * 1.17f)
    Words(name.text, letterOf, Modifier.padding(top = 2.dp), maxLines = name.lines, softWrap = false, overflow = TextOverflow.Visible) { mix(text, title, mark()) }
    if (name.author && book.author.isNotEmpty()) Words(book.author, sayLetters(12.5f, FontWeight.Medium), Modifier.padding(top = 1.dp), maxLines = 1) { quiet }
}

/** The percent or the sign of a state, beginning at the left edge. */
@Composable
private fun CardMark(book: Book, pens: SpinePens, scale: Float) {
    val look = LocalLook.current
    val size = 16.5f * scale
    val percent = t("ui.percent", "n" to progress(book.percent))
    val narrow = pens.letters.getValue(SpineFace.Narrow)
    val wide = when {
        book.way == Way.Reading -> narrow.width(percent) * size
        book.way == Way.Finished && book.stars > 0 -> narrow.width("${book.stars}") * size + size * 0.78f + 2f
        book.way == Way.Unread -> size * 0.64f
        else -> size
    }
    Spacer(Modifier.size(wide.dp, (17f * scale).dp).drawBehind {
        inDp {
            val c = look.now
            if (book.way == Way.Reading) drawUpright(percent, 0f, 8.5f * scale + narrow.cap * size / 2, size, c.lamp, pens.narrow, Paint.Align.LEFT)
            else drawMark(book, wide / 2, 8.5f * scale, size, c, pens)
        }
    })
}

/** The open book has a ring as in the sky, and on it a small lamp that says what the next press does. `mark`: how much of them is there. */
private fun DrawScope.drawOpenMark(wide: Float, high: Float, mark: Float, here: Boolean, c: Night) {
    val out = 1.5f + 2f * mark
    drawRoundRect(if (c.eink) c.text else c.lamp, Offset(-out, -out), Size(wide + out * 2, high + out * 2), CornerRadius(out + 2f), alpha = mark, style = Stroke(if (c.eink) 3f else 1.6f))
    // Titles stand at the head or at the foot of a cover, so there it would hide a letter; and on a phone the next cover is near.
    val small = wide < 130f
    val at = Offset(wide + if (small) 1f else out, high * 0.7f)
    val r = (if (small) 9f else 11f) * (0.55f + 0.45f * mark)
    drawCircle(if (c.eink) c.room else c.landTop, r + 2.5f, at, alpha = mark)
    drawCircle(c.lamp, r, at, alpha = mark)
    drawSign(if (here) Signs.ARROW else Signs.FETCH, c.ink.copy(alpha = mark), at, r * 1.25f, 3f)
}

/** Under a cover that lies on the ground there is a little darkness. */
private fun DrawScope.drawCardShadow(wide: Float, high: Float, dark: Boolean, lift: Float) {
    val steps = 6
    val far = (if (dark) 9f else 8f) + 5f * lift
    for (step in steps downTo 1) {
        // By day it lies under the cover and not around it.
        val out = far * step / steps - if (dark) 0f else 2f
        drawRoundRect(Color.Black, Offset(-out, -out + 5f), Size(wide + out * 2, high + out * 2), CornerRadius(out.coerceAtLeast(0f) + 2f), alpha = (if (dark) 0.42f else 0.13f) / steps)
    }
}
