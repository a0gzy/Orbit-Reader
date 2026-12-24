package dev.orbit.reader.library

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import dev.orbit.reader.look.Night

/** A drawn cover: `light` is how much of it is seen, the colours are those of this frame. */
internal typealias Poster = DrawScope.(light: Float, c: Night) -> Unit

/**
 * The cover of a book that has none, the same one as on the shelf: a book that flies up does not change it on its way. `needed`: false for one that
 * has a picture, then nothing is made.
 */
@Composable
internal fun rememberPoster(book: Book, own: Night, needed: Boolean): Poster {
    val pens = rememberSpinePens()
    return remember(needed, book, own, pens) {
        if (needed) ({ light, c -> withTransform({ scale(size.width / POSTER_WIDE, size.height / POSTER_HIGH, Offset.Zero) }) { drawPoster(book, own, light, c, pens) } }) else ({ _, _ -> })
    }
}
