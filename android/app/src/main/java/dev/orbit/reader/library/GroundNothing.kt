package dev.orbit.reader.library

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box as Stacked
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t

// A shelf that shows no book: because nothing fits, or because there is none yet.

/** Why there is nothing to be seen, and what somebody can do about it. */
enum class Unseen {
    Search, Favorites, Filters;

    internal val title: String
        get() = when (this) {
            Search -> t("app.library.nothing.search")
            Favorites -> t("ui.no.favorites")
            Filters -> t("app.library.nothing.filter")
        }
    internal val words: String
        get() = when (this) {
            Search -> t("app.library.nothing.search.how")
            Favorites -> t("app.library.nothing.favorites.how")
            Filters -> t("app.library.nothing.filter.how")
        }
}

/**
 * What hides the books: words that were typed count more than a group, and a group more than the filters. `liked`: whether there is any favourite
 * at all, also one that a filter hides.
 */
fun unseenBecause(query: String, group: ShelfGroup, liked: Boolean = false): Unseen =
    if (query.isNotBlank()) Unseen.Search else if (group == ShelfGroup.FAVORITES && !liked) Unseen.Favorites else Unseen.Filters

/** Words for a shelf that shows no book, and the way out. */
@Composable
internal fun NothingFits(why: Unseen, left: Float, top: Float, wide: Float, high: Float, showAll: () -> Unit) = Column(
    Modifier.offset(left.dp, top.dp).size(wide.dp, high.dp).padding(horizontal = 24.dp), Arrangement.Center, Alignment.CenterHorizontally
) {
    Words(why.title, titleLetters(if (wide < 560f) 23f else 28f, FontWeight.Normal), Modifier.padding(bottom = 4.dp), TextAlign.Center, maxLines = 2) { title }
    // On a low shelf with large letters the way out is needed more than the reason.
    if (high >= 68f * LocalDensity.current.fontScale + 62f) Words(why.words, sayLetters(15f, FontWeight.Medium), align = TextAlign.Center, maxLines = 3) { quiet }
    Spacer(Modifier.height(12.dp))
    SoftButton(t("app.library.tools.show.all"), action = showAll)
}

/** Heights of the books that will stand here, as parts of the tallest. */
private val PROMISED = floatArrayOf(0.88f, 0.97f, 0.91f, 1f, 0.87f, 0.94f, 0.9f)

/** Not a single book yet: outlines show where they will stand. A press on them does the same as the button in the sky. */
@Composable
internal fun PromisedBooks(frame: Frame, state: ShelfState, add: () -> Unit) {
    val look = LocalLook.current
    val count = if (frame.shelf.width < 600f) 5 else 7
    val wide = if (frame.tall > 160f) 58f else SPINE_LEAST
    val whole = count * wide + (count - 1) * ROW_GAP
    val left = frame.shelf.left + (frame.shelf.width - whole) / 2
    Stacked(
        Modifier
            .offset(left.dp, (frame.floor - frame.tall).dp)
            .size(whole.dp, (frame.tall + SIGNS + NAMES).dp)
            .graphicsLayer { alpha = state.risen(frame.x, frame) }
            .clip(RoundedCornerShape(6.dp))
            .clickable(role = Role.Button, onClick = add)
            .semantics { contentDescription = t("ui.add") },
        contentAlignment = Alignment.BottomCenter
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val c = look.now
            val line = 1.3.dp.toPx()
            val dashes = Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 5.dp.toPx())))
            for (at in 0 until count) {
                val high = frame.tall * PROMISED[at] * density
                val left = at * (wide + ROW_GAP) * density
                drawRect(c.faint(0.42f), Offset(left + line, frame.tall * density - high + line), Size(wide * density - 2 * line, high - 2 * line), style = dashes)
            }
        }
        // On a small phone the lower end of this place lies under the edge of the screen.
        val under = (frame.floor + SIGNS + NAMES - (frame.height - frame.edges.bottom)).coerceAtLeast(0f)
        Words(t("app.library.shelf.promised"), sayLetters(15f), Modifier.padding(bottom = maxOf(14f, 4f + under).dp), maxLines = 1) { quiet }
    }
}
