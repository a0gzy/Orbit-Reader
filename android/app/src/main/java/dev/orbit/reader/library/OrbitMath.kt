package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.ChapterName
import dev.orbit.reader.stats.ChapterScale
import dev.orbit.reader.stats.names
import dev.orbit.reader.stats.place
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.readingMinutes
import dev.orbit.reader.stats.words
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.round

// The orbit of the open book in numbers. A share is a part of the book, 0 to 1, and one turn of the circle is the whole book; lengths
// are dp. No Android here.

/** Nearer than this to the beginning of a chapter the lamp falls into it. */
private const val NOTCH = 7f

/** The place of the reader holds the lamp too: brought back there it is as if nobody had moved it. */
private const val HOME = 8f

/** The long tick at the top is the beginning, also for a finger that comes down so far to its left. */
private const val TOP = 10f
internal fun atTheTop(share: Float, length: Float): Boolean = (1f - share) * length < TOP

/** Behind the last word there is nothing to read from. */
private const val LAST = 0.97f

/** The way through a book: where its chapters lie on the circle, what they are called, and what is left from any place. */
@Immutable
internal class OrbitPath(val map: BookMap, percent: Float, way: Way) {
    private val scale = ChapterScale(map.words())
    val count: Int get() = scale.count
    val names: List<ChapterName> = map.names()
    /** The numbers by which a reader knows the chapters: in a series they often go on from volume to volume. 0 for a prologue in a book that counts by itself. */
    val numbers: IntArray = IntArray(names.size) { at -> names[at].number.let { own -> if (own.isEmpty()) 0 else own.takeWhile(Char::isDigit).toIntOrNull() ?: (at + 1) } }
    /** Words from the beginning of a chapter to the end of the book. */
    private val ahead = LongArray(count + 1).also { sum -> for (at in count - 1 downTo 0) sum[at] = sum[at + 1] + map.chapters[at].words.toLong() }

    /** Where the reader is. By words, as the ticks are: so the lamp stands exactly in its chapter. */
    val home: Float = when (way) {
        Way.Finished -> 1f
        Way.Reading -> scale.share(map.place)
        else -> 0f
    }
    private val told = when (way) {
        Way.Finished -> 1f
        Way.Reading -> percent.coerceIn(0f, 1f)
        else -> 0f
    }
    val chapter: Int get() = map.chapter.toInt().coerceIn(0, count - 1)

    fun start(chapter: Int): Float = scale.start(chapter)
    fun chapterAt(share: Float): Int = scale.chapter(scale.place(share))

    /** News may bring another text: a place from before must not lie outside of it. */
    fun share(spot: Spot): Float = scale.share(spot.chapter.coerceIn(0, count - 1) + spot.within.coerceIn(0f, 1f))

    fun spot(share: Float): Spot {
        val place = scale.place(share)
        val at = scale.chapter(place)
        return Spot(at, (place - at).coerceIn(0f, LAST))
    }

    /** Percent as they are told everywhere else; the core counts letters and the circle words, so between its ends and the reader it is stretched a little. */
    fun percent(share: Float): Int = progress(
        when {
            share <= 0f -> 0f
            share >= 1f -> 1f
            home <= 0f || home >= 1f -> share
            share <= home -> told * share / home
            else -> told + (1f - told) * (share - home) / (1f - home)
        }
    )

    /**
     * Where the lamp stays when a finger lets it go here; null for the place of the reader. `length` is the whole circle. `whole`: only at the
     * beginnings of chapters, on paper of electronic ink, which is not drawn anew for less.
     */
    fun rest(share: Float, length: Float, whole: Boolean = false): Spot? {
        if (abs(share - home) * length <= HOME) return null
        val under = chapterAt(share)
        val nearest = if (under + 1 < count && start(under + 1) - share < share - start(under)) under + 1 else under
        return if (whole || abs(start(nearest) - share) * length < NOTCH) Spot(nearest) else spot(share)
    }

    /** The neighbour chapter by one step, null where there is none any more. Back leads to the beginning of the same chapter first. */
    fun step(from: Spot?, side: Int): Spot? {
        val chapter = (from?.chapter ?: chapter).coerceIn(0, count - 1)
        val inside = (from?.within ?: map.within) > 0f
        val to = if (side > 0) chapter + 1 else if (inside) chapter else chapter - 1
        return if (to in 0 until count) Spot(to) else null
    }

    /** Minutes of a whole chapter. */
    fun minutes(chapter: Int): Int = readingMinutes(map.chapters[chapter].words.toLong(), map.wordsPerMinute)
    val minutes: Int get() = readingMinutes(ahead[0], map.wordsPerMinute)

    /** Minutes to the end of the chapter and to the end of the book; from the place of the reader when there is no other. */
    fun left(spot: Spot?): Pair<Int, Int> {
        val at = (spot?.chapter ?: map.chapter.toInt()).coerceIn(0, count - 1)
        val words = Math.round(map.chapters[at].words.toDouble() * (1f - (spot?.within ?: map.within).coerceIn(0f, 1f)))
        return readingMinutes(words, map.wordsPerMinute) to readingMinutes(words + ahead[at + 1], map.wordsPerMinute)
    }

    /** The number and the name of a chapter, apart; a prologue has only a name, some chapters only a number. */
    fun name(chapter: Int): ChapterName = names[chapter.coerceIn(names.indices)]

    /** Both in one line: "Глава 12. Сто двенадцать ступеней". */
    fun title(chapter: Int): String = name(chapter).let { (number, name) ->
        when {
            number.isEmpty() -> name
            name.isEmpty() -> t("app.library.sky.chapter", "n" to number)
            else -> t("app.library.sky.chapter.named", "n" to number, "name" to name)
        }
    }
}

/** The path of the open book, null when there is no text of it here. */
internal fun pathOf(sky: Sky?): OrbitPath? = sky?.map?.takeIf { it.chapters.isNotEmpty() && sky.book.here }?.let { OrbitPath(it, sky.book.percent, sky.book.way) }

/** From one place of the circle to another the short way round, also over the top; negative against the clock. */
internal fun apart(from: Float, to: Float): Float = (to - from).let { it - round(it) }

/** The share under a point seen from the middle of the circle: 0 at the top, then clockwise. */
internal fun shareUnder(dx: Float, dy: Float): Float = ((kotlin.math.atan2(dx, -dy) / (2 * PI)) + 1).toFloat() % 1f

/**
 * Where a finger that holds the lamp leads it. `held`: how far beside the finger it was taken. The way begins and ends at the top: over it
 * the book neither begins anew nor ends.
 */
internal fun ledTo(before: Float, under: Float, held: Float): Float = (under + held).let { to ->
    when {
        to - before < -0.5f -> 1f
        to - before > 0.5f -> 0f
        else -> to.coerceIn(0f, 1f)
    }
}

/** Every so many chapters get a tick, a longer and a long one, as on a ruler: the smallest steps that leave room between two. */
internal fun tickSteps(chapters: Int, length: Float): IntArray =
    RULERS.firstOrNull { length * it[0] / chapters.coerceAtLeast(1) >= LEAST } ?: RULERS.last()

private const val LEAST = 11f
private val RULERS = listOf(intArrayOf(1, 5, 10), intArrayOf(5, 10, 50), intArrayOf(10, 50, 100), intArrayOf(50, 100, 500), intArrayOf(100, 500, 1000), intArrayOf(500, 1000, 5000))

/** A chapter on the ruler: how long its tick is and how bright, 0 for one that stands between two ticks. `number` is told beside the long ones. */
@Immutable
internal class OrbitTick(val share: Float, val length: Float, val light: Float, val number: Int)

/** All chapters with their ticks, the ones without a tick of their own too: those rise under a finger. */
internal fun orbitTicks(path: OrbitPath, length: Float): List<OrbitTick> {
    val (step, middle, long) = tickSteps(path.count, length)
    return List(path.count) { at ->
        val n = path.numbers[at]
        val whole = n > 0 && n % long == 0
        val (reach, light) = when {
            at == 0 || whole -> 9f to 0.95f
            n > 0 && n % middle == 0 -> 6f to 0.75f
            step == 1 || n > 0 && n % step == 0 -> 4f to 0.6f
            else -> 0f to 0f
        }
        OrbitTick(path.start(at), reach, light, if (whole) n else 0)
    }
}

/**
 * The middle of a label beside the lamp at (`x`, `y`): the nearest place where it touches neither the circle nor one of `blocks` and stays
 * inside of `bounds`; null when there is none. `gaps` are the distances it may have from the lamp, the best first: a closer one counts when
 * the label would stand far away otherwise. The ticks under it are left out, so they are no hindrance.
 */
internal fun labelPlace(frame: Frame, blocks: List<Box>, bounds: Box, x: Float, y: Float, halfWidth: Float, halfHeight: Float, gaps: List<Float>): Pair<Float, Float>? {
    var far: Pair<Float, Float>? = null
    for (gap in gaps) {
        val (place, distance) = nearestPlace(frame, blocks, bounds, x, y, halfWidth, halfHeight, gap) ?: continue
        if (distance < gap * 1.4f) return place
        far = far ?: place
    }
    return far
}

/** Letters of the percent: they grow with the orbit, for on a small one there is little room between it and the cover. */
internal val Frame.percentSize: Float get() = (r * if (scene == Scene.Wide) 0.21f else 0.19f).coerceIn(20f, 34f)

private const val GRAIN = 2f

/** So much farther away, in dp, the percent may stand if only it is not on the disc. */
private const val ON_DISC = 5f

private fun nearestPlace(frame: Frame, blocks: List<Box>, bounds: Box, x: Float, y: Float, w: Float, h: Float, gap: Float): Pair<Pair<Float, Float>, Float>? {
    var best: Pair<Pair<Float, Float>, Float>? = null
    var least = Float.MAX_VALUE
    val (inner, outer) = (frame.r - 6f).let { it * it } to (frame.r + 8f).let { it * it }
    // Farther away it would not belong to the lamp any more.
    val reach = ((maxOf(w, h) + gap * 3) / GRAIN).toInt()
    for (row in -reach..reach) for (column in -reach..reach) {
        val u = x + column * GRAIN
        val v = y + row * GRAIN
        if (u - w < bounds.left || u + w > bounds.right || v - h < bounds.top || v + h > bounds.bottom) continue
        val beside = hypot((abs(u - x) - w).coerceAtLeast(0f), (abs(v - y) - h).coerceAtLeast(0f))
        if (beside < gap) continue
        val (dx, dy) = abs(u - frame.x) to abs(v - frame.y)
        // Beside the lamp it reads better than above or below, and in the dark better than on the disc.
        val cost = beside + abs(v - y) * 0.35f + abs(u - x) * 0.05f + if (dx * dx + dy * dy < frame.r * frame.r) ON_DISC else 0f
        if (cost >= least) continue
        // The nearest and the farthest point of the label from the middle of the circle.
        val near = (dx - w).coerceAtLeast(0f).let { it * it } + (dy - h).coerceAtLeast(0f).let { it * it }
        if (near < outer && (dx + w) * (dx + w) + (dy + h) * (dy + h) > inner) continue
        if (blocks.any { u - w < it.right && u + w > it.left && v - h < it.bottom && v + h > it.top }) continue
        least = cost
        best = (u to v) to beside
    }
    return best
}
