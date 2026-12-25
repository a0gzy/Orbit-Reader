package dev.orbit.reader.stats

import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.roundToInt

// Arithmetic of the page of a book: where its chapters lie, what they are called, when it ends.
// No Android here.

/** Finds a value between growing edges: 2.5 is the middle between the third and the fourth. */
private fun placeBetween(edges: FloatArray, value: Float): Float {
    val last = edges.size - 1
    if (value <= edges[0]) return 0f
    if (value >= edges[last]) return last.toFloat()
    var low = 0
    var high = last
    while (high - low > 1) {
        val middle = (low + high) ushr 1
        if (edges[middle] <= value) low = middle else high = middle
    }
    return low + (value - edges[low]) / (edges[high] - edges[low])
}

/** The other way round: 2.5 gives the value in the middle between the third and the fourth edge. */
private fun valueBetween(edges: FloatArray, place: Float): Float {
    val index = place.toInt().coerceIn(0, edges.size - 2)
    return edges[index] + (edges[index + 1] - edges[index]) * (place - index).coerceIn(0f, 1f)
}

/**
 * Where the chapters lie in the book, by words. A place is counted in chapters: 11.4 is two fifths
 * into the twelfth; a share is the part of the whole book before it, as the orbit shows it.
 */
internal class ChapterScale(words: List<Int>) {
    val count: Int = words.size
    private val starts = FloatArray(count + 1)

    init {
        // A chapter that is only a picture has no words, but a finger must be able to point at it.
        val sum = words.sumOf { max(it, 1).toLong() }.toDouble()
        var before = 0L
        for (index in 0 until count) {
            starts[index] = (before / sum).toFloat()
            before += max(words[index], 1)
        }
        starts[count] = 1f
    }

    fun chapter(place: Float): Int = place.toInt().coerceIn(0, count - 1)
    fun start(chapter: Int): Float = starts[chapter]
    fun share(place: Float): Float = valueBetween(starts, place)
    fun place(share: Float): Float = placeBetween(starts, share)
}

/**
 * The wide row of the map: chapters with room for their numbers. When all of them fit into `room`,
 * the row is the whole map. Otherwise it is longer than the screen and moves under the finger, and
 * the chosen place stands at the same x in both rows. That is right by construction: the row is
 * pushed by `x(place) - share(place) * room`, which is 0 at the beginning of the book, `length - room`
 * at its end, and only grows in between, because no chapter is narrower here than in the small row.
 * The ends are given to the middles of the first and the last chapter, so that both are seen whole;
 * that moves the place by less than half a chapter.
 */
internal class ChapterRow(
    private val scale: ChapterScale, words: List<Int>, val room: Float, least: Float, usual: Float, most: Float,
) {
    /** The whole book is seen at once. */
    val whole: Boolean = scale.count * least <= room
    private val edges = FloatArray(scale.count + 1)
    private val pushes = FloatArray(scale.count + 1)
    val length: Float get() = edges[scale.count]

    init {
        val widths = if (whole) chapterWidths(words, room, least) else {
            val typical = words.filter { it > 0 }.sorted().let { if (it.isEmpty()) 1 else it[it.size / 2] }
            FloatArray(scale.count) { index ->
                val small = (scale.start(index + 1) - scale.start(index)) * room
                max((words[index].toFloat() / typical * usual).coerceIn(least, most), small + 1f)
            }
        }
        for (index in widths.indices) {
            edges[index + 1] = edges[index] + widths[index]
            pushes[index + 1] = if (whole) 0f else edges[index + 1] - scale.start(index + 1) * room
        }
    }

    fun left(chapter: Int): Float = edges[chapter]
    fun x(place: Float): Float = valueBetween(edges, place)
    /** How far the row is pushed to the left while `place` is chosen. */
    fun push(place: Float): Float {
        if (whole) return 0f
        return valueBetween(pushes, ((place - 0.5f) * scale.count / (scale.count - 1)).coerceIn(0f, scale.count.toFloat()))
    }
    fun placeAt(x: Float): Float = placeBetween(edges, x)
    /** The place that is chosen when the row is pushed so far. */
    fun placeFor(push: Float): Float = if (whole) 0.5f else placeBetween(pushes, push) * (scale.count - 1) / scale.count + 0.5f
}

/** Widths by `words`, none under `least`, together exactly `room`. */
internal fun chapterWidths(words: List<Int>, room: Float, least: Float): FloatArray {
    val widths = FloatArray(words.size)
    var free = room
    var sum = words.sumOf { max(it, 1).toLong() }.toFloat()
    var narrow = true
    // The short ones first: what they take beyond their share is missing for the long ones.
    for (index in words.indices.sortedBy { words[it] }) {
        val own = max(words[index], 1)
        val width = free * own / sum
        if (width >= least) narrow = false
        if (narrow) {
            widths[index] = least
            free -= least
            sum -= own
        } else {
            widths[index] = width
        }
    }
    return widths
}

/** What a chapter is called: its number, empty when it has none, and its name, empty when it is only a number. */
internal data class ChapterName(val number: String, val name: String)

private val NUMBERED = Regex(
    "^(?:(?:том|книга|часть|volume|part)\\s*\\d+(?!\\d)\\s*[.,:–—-]*\\s*)?" +
        "(?:(?:глав[аы]|гл\\.|chapter)\\s*№?\\s*(\\d{1,4}(?:[.–—-]\\d{1,4})?|[IVXLC]{1,7})(?![\\p{L}\\d])|(\\d{1,4})(?=\\s*(?:[.:)–—-]|$)))" +
        "\\s*[.:)–—-]*\\s*(.*)$",
    RegexOption.IGNORE_CASE
)
private val BLANKS = Regex("\\s+")

/**
 * Numbers and names of all chapters. A book mostly counts them itself, "Глава 12. Имя": then its own
 * numbers count, or a prologue would shift them all by one against the page. Otherwise they are counted here, everywhere alike: `numbers` says
 * which chapter each one is in the contents, 0 for what is none, a title page or the name of a part. Without them all are counted.
 */
internal fun chapterNames(titles: List<String>, numbers: List<Int> = emptyList()): List<ChapterName> {
    val counted = if (numbers.size == titles.size && numbers.any { it > 0 }) numbers else List(titles.size) { it + 1 }
    val clean = titles.map { it.trim().replace(BLANKS, " ") }
    val own = clean.mapIndexed { index, title ->
        if (counted[index] == 0) null else NUMBERED.find(title)?.let { ChapterName(it.groupValues[1].ifEmpty { it.groupValues[2] }, it.groupValues[3]) }
    }
    if (own.count { it != null } * 2 >= counted.count { it > 0 } && own.any { it != null }) {
        return clean.mapIndexed { index, title -> own[index] ?: ChapterName("", title) }
    }
    return clean.mapIndexed { index, title -> ChapterName(if (counted[index] > 0) "${counted[index]}" else "", title) }
}

internal fun BookMap.names(): List<ChapterName> = chapterNames(chapters.map { it.title }, chapters.map { it.number.toInt() })

/** Characters of the book before a place in one of its chapters: the book may be divided anew before somebody gets there, its text stays. */
internal fun BookMap.before(chapter: Int, within: Float = 0f): Long {
    val from = chapters.getOrNull(chapter)?.start?.toLong() ?: return 0
    val to = chapters.getOrNull(chapter + 1)?.start?.toLong() ?: length.toLong()
    return from + ((to - from).coerceAtLeast(0) * within.coerceIn(0f, 1f).toDouble()).toLong()
}

/** How many chapters there are: where the book counts them itself, its cover and its notes are none. */
internal fun chapterCount(names: List<ChapterName>): Int = names.count { it.number.isNotEmpty() }.takeIf { it > 0 } ?: names.size

/** Chapters whose number is round, every `step`th: by the numbers of the book, not by their places in it. */
internal fun roundChapters(names: List<ChapterName>, step: Int): List<Int> =
    names.indices.filter { index -> names[index].number.toIntOrNull()?.let { it > 0 && it % step == 0 } == true }

/** Words between the place of the reader and the start of this chapter; 0 for what lies behind. */
internal fun BookMap.wordsUntil(target: Int): Long {
    val here = chapter.toInt()
    if (target <= here) return 0
    return wordsLeftHere() + (here + 1 until target).sumOf { chapters[it].words.toLong() }
}

/** What is left of the open chapter. */
internal fun BookMap.wordsLeftHere(): Long =
    (chapters[chapter.toInt()].words.toDouble() * (1 - within.coerceIn(0f, 1f))).roundToLongSafe()

internal fun BookMap.wordsLeft(): Long = wordsUntil(chapters.size)

/** The place of the reader, in chapters. */
internal val BookMap.place: Float get() = chapter.toInt() + within.coerceIn(0f, 1f)

private fun Double.roundToLongSafe(): Long = if (isNaN()) 0 else Math.round(this)

/** Minutes for so many words, rounded up; 0 when nobody knows the speed. */
internal fun readingMinutes(words: Long, wordsPerMinute: Int): Int =
    if (wordsPerMinute <= 0) 0 else ceil(words / wordsPerMinute.toDouble()).toInt()

// The orbit.

/**
 * Which chapters get a tick on a circle of this length: every first number of them, so that the ticks
 * stand at least `apart` from each other; every second number of them gets a long one.
 */
internal fun chapterTicks(chapters: Int, length: Float, apart: Float): Pair<Int, Int> {
    val step = listOf(1, 5, 10, 50, 100, 500).firstOrNull { length * it / chapters >= apart } ?: 1000
    return step to if (step < 10) 10 else step * 5
}

/** What stands around the middle of the orbit and must not be covered by the percent; all from the middle. */
internal class OrbitRoom(
    /** The circle, and where the ticks outside of it end. */
    val ring: Float, val ticks: Float,
    /** Half of the cover. */
    val coverWidth: Float, val coverHeight: Float,
    /** Half of the place there is. */
    val width: Float, val height: Float,
)

/**
 * The middle of a label for the lamp on the ring at (`x`, `y`): the nearest place where it touches neither
 * the ring, the cover, the lamp nor the edges; null when there is none. `gaps` are the distances it may
 * have from the lamp, the best first: a closer one counts when the label would stand far away otherwise.
 * `halfWidth` and `halfHeight` are half of the label.
 */
internal fun percentPlace(
    room: OrbitRoom, x: Float, y: Float, gaps: List<Float>, halfWidth: Float, halfHeight: Float, step: Float,
): Pair<Float, Float>? {
    var far: Pair<Float, Float>? = null
    for (gap in gaps) {
        val (place, distance) = nearestPercentPlace(room, x, y, gap, halfWidth, halfHeight, step) ?: continue
        if (distance < gap * 1.35f) return place
        far = far ?: place
    }
    return far
}

/**
 * How high the figures of the narrow letters are seen, in parts of their size. The line they stand in is nearly twice as high; if its air
 * counted as a part of the label, half of all lamps would find no place for theirs.
 */
internal const val FIGURE_HIGH = 0.66f

/** The percent beside its lamp: the middle of its figures, and what part of the largest letters they have. */
internal class PercentSpot(val x: Float, val y: Float, val part: Float)

/** The first one is taken nearly always: only beside an almost square cover there is less room than that. */
private val PERCENT_PARTS = listOf(1f, 0.92f, 0.84f, 0.76f, 0.68f, 0.6f)

/**
 * As large as it has room near its lamp, or where it stands nearest to it when there is no such room; `wide` and `high` are the figures in their
 * largest letters, everything else as for [percentPlace].
 */
internal fun percentSpot(room: OrbitRoom, x: Float, y: Float, gaps: List<Float>, wide: Float, high: Float, step: Float): PercentSpot? {
    var best: PercentSpot? = null
    var least = Float.MAX_VALUE
    for (part in PERCENT_PARTS) {
        val (u, v) = percentPlace(room, x, y, gaps, wide * part / 2, high * part / 2, step) ?: continue
        val far = hypot((abs(u - x) - wide * part / 2).coerceAtLeast(0f), (abs(v - y) - high * part / 2).coerceAtLeast(0f))
        if (far <= gaps[0] * 2.1f) return PercentSpot(u, v, part)
        if (far < least) {
            least = far
            best = PercentSpot(u, v, part)
        }
    }
    return best
}

private fun nearestPercentPlace(
    room: OrbitRoom, x: Float, y: Float, dot: Float, halfWidth: Float, halfHeight: Float, step: Float,
): Pair<Pair<Float, Float>, Float>? {
    var best: Pair<Pair<Float, Float>, Float>? = null
    var least = Float.MAX_VALUE
    // Farther away it would not belong to the lamp any more.
    val reach = ((max(halfWidth, halfHeight) + dot * 3) / step).toInt()
    for (row in -reach..reach) {
        val v = y + row * step
        if (abs(v) + halfHeight > room.height) continue
        for (column in -reach..reach) {
            val u = x + column * step
            if (abs(u) + halfWidth > room.width) continue
            if (abs(u) - halfWidth < room.coverWidth && abs(v) - halfHeight < room.coverHeight) continue
            // Distances of the nearest and the farthest point of the label from the middle.
            val far = hypot(abs(u) + halfWidth, abs(v) + halfHeight)
            val near = hypot((abs(u) - halfWidth).coerceAtLeast(0f), (abs(v) - halfHeight).coerceAtLeast(0f))
            if (far > room.ring && near < room.ticks) continue
            val gapX = (abs(u - x) - halfWidth).coerceAtLeast(0f)
            val gapY = (abs(v - y) - halfHeight).coerceAtLeast(0f)
            val gap = hypot(gapX, gapY)
            if (gap < dot) continue
            // Beside the lamp it reads better than above or below.
            val cost = gap + abs(v - y) * 0.35f + abs(u - x) * 0.05f
            if (cost < least) {
                least = cost
                best = (u to v) to gap
            }
        }
    }
    return best
}

// The forecast.

private val PACE_STOPS = listOf(5, 10, 15, 20, 25, 30, 40, 50, 60, 90, 120, 150, 180, 240)

/** The marks of the slider in minutes a day; the present tempo always lies between the first and the last. */
internal fun paceStops(own: Float): List<Int> = buildList {
    if (own > 0 && own < PACE_STOPS.first()) add((own / 2).roundToInt().coerceAtLeast(1))
    addAll(PACE_STOPS)
    if (own > PACE_STOPS.last()) add(ceil(own / 60).toInt() * 60 + 60)
}

/** Where so many minutes stand on the slider: 2.5 is the middle between the third and the fourth mark. */
internal fun paceToStop(stops: List<Int>, minutes: Float): Float {
    val next = stops.indexOfFirst { it >= minutes }
    return when {
        next < 0 -> stops.lastIndex.toFloat()
        next == 0 -> 0f
        else -> next - 1 + (minutes - stops[next - 1]) / (stops[next] - stops[next - 1])
    }
}

/** Whole minutes at a place of the slider, in steps of five from one hour on. */
internal fun stopToPace(stops: List<Int>, at: Float): Int {
    val index = at.toInt().coerceIn(0, stops.size - 2)
    val minutes = stops[index] + (stops[index + 1] - stops[index]) * (at - index).coerceIn(0f, 1f)
    return if (minutes <= 60f) minutes.roundToInt() else (minutes / 5).roundToInt() * 5
}

/** Days until the end, counted from tomorrow, as the core counts them. */
internal fun daysToFinish(minutesLeft: Int, perDay: Float): Int =
    ceil(minutesLeft / perDay.coerceAtLeast(0.1f) - 0.001f).toInt().coerceIn(1, 36_500)

/** The days of the way through a book: `count` of them from the first to the last with reading, `wait` more up to the end, 0 when nobody knows. */
internal class WaySpan(val first: Int, count: Int, today: Int, wait: Int) {
    /** Days up to today. A pause is a part of the way, but a long one is drawn shorter than it was, or it would be all one sees. */
    val passed: Int = if (wait > 0) maxOf(count, (daysBetween(first, today) + 1).coerceAtMost(count * 3 + 17)) else count
    /** Days up to the end, 0 when that is too far to be drawn. */
    val ahead: Int = if (wait <= passed * 2 + 14) wait else 0
    /** The date at the right edge: the end, else today, else the last day of a book that is read. Not counted from the days drawn. */
    val last: Int = if (ahead > 0) addDays(today, ahead) else if (wait > 0) today else addDays(first, count - 1)
}

/** The tempo of somebody who has read on more than two days; 0 when nobody knows it yet, or it is less than a minute. */
internal fun steadyBookTempo(days: List<DayTotal>, today: Int): Float {
    val first = days.firstOrNull { it.seconds > 0 }?.date?.toInt() ?: return 0f
    return if (daysBetween(first, today) < 2) 0f else bookTempo(days, today).takeIf { it >= 1f } ?: 0f
}

private const val PACE_DAYS = 14

/**
 * Minutes per calendar day in the last two weeks, or since the first of `days` when that is later;
 * 0 without reading in that time. The core promises the end of a book by the same rule.
 */
internal fun bookTempo(days: List<DayTotal>, today: Int): Float {
    val first = days.firstOrNull { it.seconds > 0 }?.date?.toInt() ?: return 0f
    val from = max(first, addDays(today, 1 - PACE_DAYS))
    val seconds = days.sumOf { if (it.date.toInt() in from..today) it.seconds else 0.0 }
    return (seconds / 60 / (daysBetween(from, today) + 1).coerceAtLeast(1)).toFloat()
}

// The way through the book.

/** How much more or less than up to the place of the reader may be counted and still tell the way there. */
private const val HONEST = 0.04

/**
 * The share of the book before the first of `days` and by the end of each of them. Null when the counted
 * words do not lead to the place in the book: then it was begun elsewhere, leafed through or read twice,
 * and every line and every "chapters 7 to 9" would be invented.
 */
internal fun wayOf(days: List<DayTotal>, undated: Long, total: Long, share: Float): FloatArray? {
    if (total <= 0 || days.isEmpty()) return null
    val counted = undated + days.sumOf { it.words.toLong() }
    if (counted <= 0 || abs(counted.toDouble() / total - share) > HONEST) return null
    // The end lies exactly where the reader is, whatever little was counted too much or too little, and to the last digit:
    // 0.33999997 would be another percent than the one in the orbit.
    var sum = undated
    return FloatArray(days.size + 1) { if (it > 0) sum += days[it - 1].words.toLong(); (sum.toDouble() / counted * share).toFloat() }
}

/** Chapters between two shares of the book, first and last. */
internal fun ChapterScale.chaptersBetween(from: Float, to: Float): IntRange {
    val first = chapter(place(from) + 0.02f)
    return first..chapter(place(to) - 0.02f).coerceAtLeast(first)
}

/** "главы 7–9", "глава 7"; a chapter without a number is left out. */
internal fun chaptersInWords(names: List<ChapterName>, chapters: IntRange): String {
    val numbers = chapters.map { names[it].number }.filter { it.isNotEmpty() }
    return when {
        numbers.isEmpty() -> ""
        numbers.size == 1 -> t("app.charts.chapter.in", "n" to numbers[0])
        else -> t("app.charts.chapters.in", "from" to numbers.first(), "to" to numbers.last())
    }
}
