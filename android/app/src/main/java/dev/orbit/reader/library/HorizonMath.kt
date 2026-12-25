package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.hourRange
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToInt

// Today on the edge of the ground: its hours from midnight to midnight, what was read, what is told about it, and the dial of the goal. No Android here.

/** Where an hour lies on the horizon, in dp of the window. */
internal fun Bow.x(hour: Float): Float = left + (right - left) * (hour / 24f).coerceIn(0f, 1f)

/** Height of a piece of reading on the line; so wide it is at least, that two minutes are seen too. */
internal const val PIECE = 4f

internal fun Bow.span(piece: Piece): Pair<Float, Float> {
    val from = x(piece.from)
    val to = x(piece.to)
    val short = (PIECE * 1.4f - (to - from)).coerceAtLeast(0f) / 2
    return from - short to to + short
}

/** The place of now; the lamp stays whole at midnight. */
internal fun Bow.now(hour: Float): Float = x(hour).coerceIn(left + 9f, right - 9f)

/** Something that lies on the horizon and can be asked about: a piece of today by its hour and its book, for news may give it another number, or the lamp of [NOW]. */
@Immutable
internal data class Mark(val from: Float, val book: String)

internal val NOW = Mark(-1f, "")

internal val Piece.mark: Mark get() = Mark(from, book)

internal fun Today.pieceOf(mark: Mark?): Piece? = if (mark == null) null else pieces.firstOrNull { it.mark == mark }

/** What lies near a place of the horizon, null for nothing. A finger is not exact, so the nearest one counts. */
internal fun Bow.markAt(today: Today, hour: Float, x: Float, reach: Float = 22f): Mark? {
    var best: Mark? = null
    var least = reach
    for (piece in today.pieces) {
        val (from, to) = span(piece)
        val far = maxOf(from - x, x - to).coerceAtLeast(0f)
        if (far < least) {
            least = far
            best = piece.mark
        }
    }
    // A piece that ends just now lies beside the lamp and is meant rather than it.
    return if (abs(x - now(hour)) < least - 4f) NOW else best
}

/** "19–20 ч": the core counts by hours, more exact would be a lie. */
private fun hoursOf(piece: Piece): String {
    val from = floor(piece.from + 0.001f).toInt()
    val to = ceil(piece.to - 0.001f).toInt().coerceAtLeast(from + 1)
    return hourRange(from, to - from)
}

/** "19–20 ч, 20 мин" */
internal fun whenRead(piece: Piece): String = t("ui.list", "a" to hoursOf(piece), "b" to duration(piece.seconds))

/** "19:50" */
internal fun clockText(hour: Float): String = (hour * 60).roundToInt().coerceIn(0, 1440).let { "${it / 60}:${(it % 60).toString().padStart(2, '0')}" }

/** What is left of the goal. */
internal fun goalText(today: Today): String {
    val left = today.goal - today.minutes
    return when {
        today.goal <= 0 -> t("app.library.goal.none")
        left <= 0 -> t("app.library.goal.reached")
        else -> t("app.library.goal.left", "time" to span(left))
    }
}

/** What the horizon answers: when and for how long, and what. `book`: a press on it brings this one to the sky. */
@Immutable
internal class Answer(val mark: Mark, val about: String, val name: String, val book: Book?)

/** Null when the piece that was asked about is not there any more. `open`: the book that hangs in the sky already. */
internal fun answerOf(today: Today, mark: Mark, hour: Float, open: String?, find: (String) -> Book?): Answer? {
    if (mark == NOW) return Answer(mark, t("app.library.today.now", "time" to clockText(hour)), goalText(today), null)
    val piece = today.pieceOf(mark) ?: return null
    val book = find(piece.book)
    return Answer(mark, whenRead(piece), book?.name ?: t("app.library.today.gone"), book?.takeIf { it.id != open })
}

/** The whole horizon for those who hear the page: when what was read, and for how long. */
internal fun dayInWords(today: Today, hour: Float, nameOf: (String) -> String?): String {
    val pieces = today.pieces.sortedBy { it.from }.map { piece ->
        val (hours, time) = hoursOf(piece) to duration(piece.seconds)
        nameOf(piece.book)?.let { t("app.library.today.piece.spoken", "hours" to hours, "title" to it, "time" to time) } ?: t("app.library.today.piece.gone.spoken", "hours" to hours, "time" to time)
    }
    return if (pieces.isEmpty()) t("app.library.today.none.spoken", "time" to clockText(hour)) else t("app.library.today.spoken", "pieces" to joined(pieces), "time" to clockText(hour))
}

/** What stands over the horizon about today: the minutes always, the word "Сегодня" when `named`, the goal when `aimed`. `size` is that of all letters, as a part of the usual one. */
@Immutable
internal data class TodayTold(val named: Boolean, val aimed: Boolean, val size: Float = 1f)

/**
 * As much about today as has `room`. All widths are those in usual letters: of the word, of the minutes with the sign behind them, and of the goal. Of a goal that
 * is reached goes how large it was, otherwise the word: the horizon itself is today.
 */
internal fun toldToday(room: Float, word: Float, minutes: Float, aim: Float, done: Boolean): TodayTold {
    val goal = aim > 0f
    val next = if (done) listOf(TodayTold(true, false)) else listOf(TodayTold(false, goal), TodayTold(false, goal, 0.9f))
    for (told in listOf(TodayTold(true, goal)) + next + TodayTold(true, false) + TodayTold(false, false)) {
        if ((minutes + (if (told.named) word else 0f) + (if (told.aimed) aim else 0f)) * told.size <= room) return told
    }
    return TodayTold(named = false, aimed = false, size = (room / minutes).coerceIn(0.6f, 1f))
}

// The dial of the goal: minutes along a circle that is open below.

internal const val MOST_GOAL = 180
internal const val LEAST_GOAL = 5

/** Degrees from the top to both ends. */
internal const val DIAL = 130f

internal fun dialAngle(minutes: Float): Float = (minutes / MOST_GOAL).coerceIn(0f, 1f) * 2 * DIAL - DIAL

/** Whole steps of five minutes under a point of the circle, `share` of a turn from the top; the gap below belongs to its nearer end. */
internal fun dialMinutes(share: Float): Int {
    val degrees = (share - if (share > 0.5f) 1f else 0f) * 360f
    return (((degrees + DIAL) / (2 * DIAL) * MOST_GOAL / 5f).roundToInt() * 5).coerceIn(LEAST_GOAL, MOST_GOAL)
}

/** One step more or less; a goal that was set elsewhere, 42 minutes for example, goes to the next round one. */
internal fun goalStep(minutes: Int, more: Boolean): Int = (if (more) minutes / 5 * 5 + 5 else (minutes + 4) / 5 * 5 - 5).coerceIn(LEAST_GOAL, maxOf(MOST_GOAL, minutes))
