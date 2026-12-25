package dev.orbit.reader.library

import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.inClouds
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.say.t

// How the shelf and its groups are called, and where their names stand: under the floor, or on a very small screen turned before the first book,
// like the cards between the books of a library.

internal const val NAME_LETTERS = 17.5f
internal const val NOTE_LETTERS = 13f

/** Room for a turned name before its books, and its letters. */
internal const val ASIDE = 20f
private const val ASIDE_LETTERS = 15.5f
private const val ASIDE_LEAST = 12f

/** What a shelf is called that is not divided into groups. `all`: every book stands there, nothing was chosen from them; where a name would only take room from the books, this one can go. */
@Immutable
data class ShelfName(val words: String, val all: Boolean)

private fun allBooks() = ShelfName(t("ui.books.all"), all = true)
private fun onlyCloud(where: Collection<CloudKind>) = ShelfName(t("app.library.shelf.cloud", "in" to inClouds(where)), all = false)

/** What a shelf is called that is not divided, as far as one sees it from its books. Whoever knows what was chosen asks [shelfName]. */
internal fun wholeName(shelf: Shelf): ShelfName = if (shelf.books.isNotEmpty() && shelf.books.all { it.way == Way.Cloud }) onlyCloud(shelf.counts.where) else allBooks()

/**
 * What a shelf is called that is not divided into groups: "Все книги", or what was chosen from them, so that nobody misses the others: "Избранное",
 * "Прочитанные", "Читаю, прочитанные". `shows`: whether books are shown that are not begun, that are being read, that are finished.
 */
internal fun shelfName(group: ShelfGroup, shows: List<Boolean>, onlyCloud: Boolean, where: Collection<CloudKind> = listOf(CloudKind.DROPBOX)): ShelfName {
    if (onlyCloud) return onlyCloud(where)
    val liked = if (group == ShelfGroup.FAVORITES) listOf(groupWords(group)) else emptyList()
    val some = if (shows.all { it }) emptyList() else KINDS.indices.filter { shows[it] }
    val words = liked + some.mapIndexed { at, kind -> kindWords(kind, inside = at > 0 || liked.isNotEmpty()) }
    return if (words.isEmpty()) allBooks() else ShelfName(listed(words), all = false)
}

/** The name of the shelf as it is set now: for `name` of [Ground] and [CoverGrid]. */
fun shelfName(settings: Settings, onlyCloud: Boolean, where: Collection<CloudKind>): ShelfName = shelfName(settings.shelfGroup, KINDS.map(settings::shows), onlyCloud, where)

/** Names of the groups. One that began further left stays in sight as long as there is a book of its group. */
@Composable
internal fun GroupNames(frame: Frame, state: ShelfState, pens: SpinePens, letters: Float) {
    val look = LocalLook.current
    val scale = letters.coerceAtMost(1.25f)
    val turned = frame.tools.height <= 0f
    Canvas(Modifier.fillMaxSize()) {
        val c = look.steps
        inDp {
            val edge = state.origin(frame)
            for (label in state.row.labels) {
                val now = label.now(state.share, state.hand)
                val from = edge + now.x - state.roll.at
                val to = from + now.wide
                val here = now.here * state.risen(from, frame) * (1f - state.spread * 4f)
                if (here <= 0f || to < frame.shelf.left || from > frame.shelf.right) continue
                fun seen(colour: Color) = colour.copy(alpha = colour.alpha * here)
                if (turned) {
                    if (!label.all) drawAside(label.name, from, frame, seen(if (c.dark && !c.eink) c.name else c.text), pens)
                } else drawBelow(label, from, to, edge, now.wide, frame, scale, ::seen, c, pens)
            }
        }
    }
}

/** Under the floor: the name, how many books, and a thin line to the end of the group. */
private fun DrawScope.drawBelow(label: RowLabel, from: Float, to: Float, edge: Float, wide: Float, frame: Frame, scale: Float, seen: (Color) -> Color, c: Night, pens: SpinePens) {
    val narrow = pens.letters.getValue(SpineFace.Narrow)
    val base = frame.floor + SIGNS + NAMES / 2 + narrow.cap * NAME_LETTERS * scale / 2
    val long = pens.nameWidth(label.name, NAME_LETTERS * scale)
    val left = maxOf(from, minOf(edge, to - long))
    val name = if (long <= wide + 1f) label.name else cutOff(label.name, wide / (NAME_LETTERS * scale), narrow.width)
    drawName(name, left, base, NAME_LETTERS * scale, seen(if (c.dark && !c.eink) c.name else c.text), pens)
    var end = left + long
    val note = pens.smallLetters.width(label.note) * NOTE_LETTERS * scale
    if (label.note.isNotEmpty() && end + 10f + note <= to) {
        drawUpright(label.note, end + 10f, base - 0.5f, NOTE_LETTERS * scale, seen(c.quiet), pens.small, Paint.Align.LEFT)
        end += 10f + note
    }
    if (label.line && to - end > 40f) drawLine(seen(c.faint(0.2f)), Offset(end + 12f, base - 5f), Offset(to, base - 5f), 1.2f)
}

/** Before the books: the name turned as their titles are. A long one gets smaller letters before it loses its end. */
private fun DrawScope.drawAside(name: String, from: Float, frame: Frame, ink: Color, pens: SpinePens) {
    val width = pens.letters.getValue(SpineFace.Narrow).width
    val base = from + ASIDE - 6f
    val foot = frame.floor - 1f
    val room = frame.tall * 0.96f
    val stars = starsIn(name)
    if (stars == 0) {
        val size = (room / width(name)).coerceIn(ASIDE_LEAST, ASIDE_LETTERS)
        return drawTurned(cutOff(name, room / size, width), base, foot, size, ink, pens.narrow)
    }
    val star = ASIDE_LETTERS * 0.86f
    for (at in 0 until stars) drawSign(Signs.STAR, ink, Offset(base - ASIDE_LETTERS * 0.33f, foot - star * (at + 0.45f)), star, 1.4f, filled = true)
}

/** A text that ends with an ellipsis where it would be too long, without half of a word when there is a whole one before it. */
internal fun cutOff(text: String, room: Float, width: (String) -> Float): String {
    if (width(text) <= room) return text
    return shortenTitle(text.split(' ').filter { it.isNotEmpty() }, 1, room, width).firstOrNull().orEmpty()
}
