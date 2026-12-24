package dev.orbit.reader.stats

import android.graphics.Bitmap
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.library.Book
import dev.orbit.reader.library.POSTER_HIGH
import dev.orbit.reader.library.POSTER_WIDE
import dev.orbit.reader.library.Way
import dev.orbit.reader.library.drawPoster
import dev.orbit.reader.library.rememberSpinePens
import dev.orbit.reader.library.thumbnail
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.coverFilter
import kotlin.math.ceil
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// Covers of all sizes: read once, kept while they are needed, and drawn for a book that has none.

/** The latest covers in 12 MB, by file and width: under a finger that runs over the days the same few come and go, they must not flash. */
private val covers = object : LruCache<String, Bitmap>(12 shl 20) {
    override fun sizeOf(key: String, value: Bitmap) = value.byteCount
}

/** A cover just large enough for a place `width` pixels wide. Halved step by step: at one stroke its letters would come out jagged. */
private fun shrunk(path: String, width: Int): Bitmap? {
    var picture = thumbnail(path) ?: return null
    fun scale() = maxOf(width.toFloat() / picture.width, width * 1.5f / picture.height)
    while (scale() < 0.5f) picture = Bitmap.createScaledBitmap(picture, picture.width / 2, picture.height / 2, true)
    val last = scale()
    if (last >= 1f) return picture
    return Bitmap.createScaledBitmap(picture, ceil(picture.width * last).toInt(), ceil(picture.height * last).toInt(), true)
}

/** A cover as it is read. While one is `expected` its place is kept; when there is none, a drawn one takes it. */
@Immutable
internal class Cover(val picture: ImageBitmap?, val expected: Boolean)

@Composable
internal fun rememberCover(path: String?, width: Dp): Cover {
    val pixels = with(LocalDensity.current) { width.roundToPx() }
    val key = "$pixels $path"
    // Bound to the file: the same place shows another book as soon as another day is chosen.
    var cover by remember(key) { mutableStateOf(Cover(covers[key]?.asImageBitmap(), path != null)) }
    LaunchedEffect(key) {
        if (path == null || cover.picture != null) return@LaunchedEffect
        val picture = withContext(Dispatchers.IO) { runCatching { shrunk(path, pixels) }.getOrNull() }
        if (picture != null) covers.put(key, picture)
        cover = Cover(picture?.asImageBitmap(), picture != null)
    }
    return cover
}

/** The cover of a book, half as high again as it is wide. */
@Composable
internal fun BookCover(book: ReportBook, width: Dp, modifier: Modifier = Modifier, shape: Shape = RoundedCornerShape(3.dp)) {
    val inks = LocalInks.current
    val cover = rememberCover(book.coverPath, width)
    Box(
        modifier
            .size(width, width * 1.5f)
            .clip(shape)
            // White on white: only a frame shows that this is a cover.
            .then(if (inks.eink) Modifier.border(1.dp, inks.text, shape) else Modifier)
            .clearAndSetSemantics { }
    ) {
        if (cover.picture != null) Image(cover.picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, colorFilter = coverFilter(inks.eink))
        else if (!cover.expected) DrawnCover(remember(book) { bareBook(book.id, book.title, book.author, book.series, book.number) }, Modifier.fillMaxSize())
    }
}

/** A small cover and beside it its spine in the colour the book has in the charts: the legend of every figure. */
@Composable
internal fun SpineCover(book: ReportBook, width: Dp, modifier: Modifier = Modifier) {
    val ink = LocalBookInks.current.of(book.id)
    Row(modifier) {
        Canvas(Modifier.size(SPINE, width * 1.5f).clip(RoundedCornerShape(topStart = 2.dp, bottomStart = 2.dp))) {
            drawBlock(Rect(0f, 0f, size.width, size.height), ink.ink, 0f)
        }
        BookCover(book, width, shape = RoundedCornerShape(topEnd = 3.dp, bottomEnd = 3.dp))
    }
}

internal val SPINE = 5.dp

/** What a drawn cover has to know of a book. */
internal fun bareBook(id: String, title: String, author: String, series: String, number: String): Book =
    Book(id, title, author, series, number, coverPath = null, Way.Unread, 0f, 0, false, 0, card = null, file = null)

internal val BookReport.bare: Book get() = bareBook(id, title, author, series, number)

/**
 * The cover of a book that has no picture: the one the shelf draws for it, so a book looks the same wherever it is seen. `of` is the book whose
 * colours it takes, for a file that is on the shelf under another id; `light` is how much of it is seen.
 */
@Composable
internal fun DrawnCover(book: Book, modifier: Modifier = Modifier, of: String = book.id, light: Float = 1f) {
    val look = LocalLook.current
    val own = LocalTints.current.of(of).night
    val pens = rememberSpinePens()
    Spacer(modifier.drawBehind {
        withTransform({ scale(size.width / POSTER_WIDE, size.height / POSTER_HIGH, Offset.Zero) }) { drawPoster(book, own, light, look.now, pens) }
    })
}
