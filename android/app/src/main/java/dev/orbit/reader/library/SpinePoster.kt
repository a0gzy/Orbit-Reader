package dev.orbit.reader.library

import android.graphics.Paint
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.mix
import dev.orbit.reader.stats.NBSP

// The cover of a book that has none: two flat fields in its colours with its name and its author. The PC draws the same one.

internal const val POSTER_WIDE = 200f
internal const val POSTER_HIGH = 300f

/** Its second colour: the light of its palette, turned down. */
internal fun posterLight(own: Night): Color = mix(own.rim, own.core, 0.18f)

/** The largest letters with which a title goes on a drawn cover; small ones may take more lines. */
internal fun posterTitle(words: List<String>, room: Float, width: (String) -> Float): Pair<Float, List<String>> {
    for (size in listOf(72f, 62f, 54f, 48f, 44f, 40f, 36f, 32f, 28f, 25f)) {
        val most = if (size >= 54f) 1 else if (size >= 44f) 2 else if (size >= 36f) 3 else if (size >= 30f) 4 else 5
        for (count in 1..most) wrapTitle(words, count, width)?.takeIf { it.em * size <= room && it.dear < 1.3f }?.let { return size to it.lines }
    }
    return 24f to shortenTitle(words, 6, room / 24f, width)
}

/** Two flat fields in the colours of the book with its name and its author, on a grid of 200 x 300. */
internal fun DrawScope.drawPoster(book: Book, own: Night, alpha: Float, c: Night, pens: SpinePens) {
    val letters = pens.letters.getValue(SpineFace.Narrow)
    val words = book.name.split(' ', NBSP[0]).filter { it.isNotEmpty() }.ifEmpty { listOf("") }
    val room = 170f
    val (size, lines) = posterTitle(words, room, letters.width)
    val step = size * 0.9f
    // The light field ends over the title, however long that is.
    val low = minOf(262f - (lines.size - 1) * step - size * 0.72f - 12f, 150f)
    if (c.eink) {
        drawRect(c.room, Offset.Zero, Size(POSTER_WIDE, POSTER_HIGH))
        drawLine(c.text, Offset(0f, low * 0.69f), Offset(POSTER_WIDE, low), 2f)
    } else {
        drawRect(mix(Color.Black, own.clothLit(1), alpha), Offset.Zero, Size(POSTER_WIDE, POSTER_HIGH))
        val path = pens.path
        path.rewind()
        path.moveTo(52f, 0f)
        path.lineTo(POSTER_WIDE, 0f)
        path.lineTo(POSTER_WIDE, low)
        path.lineTo(0f, low * 0.69f)
        path.close()
        drawPath(path, mix(Color.Black, posterLight(own), alpha))
    }
    lines.forEachIndexed { at, line -> drawUpright(line, 15f, 262f - (lines.size - 1 - at) * step, size, if (c.eink) c.text else own.title, pens.narrow, Paint.Align.LEFT) }
    val by = shortenTitle(book.author.split(' ').filter { it.isNotEmpty() }.ifEmpty { listOf("") }, 1, room / 13f, pens.smallLetters.width).joinToString("")
    drawUpright(by, 16f, 286f, 13f, if (c.eink) c.text else own.text, pens.plain, Paint.Align.LEFT)
}
