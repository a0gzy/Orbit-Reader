package dev.orbit.reader.reader

import androidx.compose.runtime.Immutable
import dev.orbit.reader.core.Outline
import dev.orbit.reader.say.t
import dev.orbit.reader.settings.decimalTold
import dev.orbit.reader.stats.ChapterName
import dev.orbit.reader.stats.chapterNames
import dev.orbit.reader.stats.duration
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt

// What the strip knows about the open book, and what a finger on it means. No Android here.

/**
 * The chapters of the book: how long they are, what they are called, and which place has which percent. A place is counted in chapters:
 * 11.4 is two fifths into the twelfth. For every file of the book: `files` are characters, as the reader counts his way; `words` are what a
 * chapter is wide and how long it takes, null as long as nobody has counted them; `numbers` are those of the contents, see [chapterNames]; one
 * that `goesOn` belongs to the chapter before it.
 */
@Immutable
internal class StripBook(files: IntArray, words: IntArray?, titles: List<String>, numbers: List<Int> = emptyList(), goesOn: (Int) -> Boolean = { false }) {
    private val chapters = Chapters(files, goesOn)
    val count: Int = chapters.count
    private val lengths = IntArray(count) { chapters.length(it) }
    private val counted = words?.takeIf { it.size == files.size }?.let { all -> IntArray(count) { chapter -> chapters.files(chapter).sumOf { all[it] } } }
    val names: List<ChapterName> = List(count) { chapters.files(it).first }.let { first -> chapterNames(first.map { titles[it] }, first.mapNotNull(numbers::getOrNull)) }
    /** How wide the chapters are against each other. */
    val widths: IntArray = counted ?: lengths

    private val starts = LongArray(count + 1).also { for (chapter in 0 until count) it[chapter + 1] = it[chapter] + lengths[chapter] }
    /** Words from the beginning of a chapter to the end of the book. */
    private val ahead = LongArray(count + 1).also { if (counted != null) for (chapter in count - 1 downTo 0) it[chapter] = it[chapter + 1] + counted[chapter] }
    /** The numbers of the chapters as the book counts them; -1 for one without, or with a number of two parts. */
    val numbers: IntArray = IntArray(count) { names[it].number.toIntOrNull() ?: -1 }

    fun chapter(place: Float): Int = place.toInt().coerceIn(0, (count - 1).coerceAtLeast(0))
    private fun within(place: Float): Float = (place - chapter(place)).coerceIn(0f, 1f)

    /** The place so many characters into a file. */
    fun place(file: Int, offset: Int): Float {
        val at = chapters.of(file)
        val length = lengths.getOrElse(at) { 0 }
        return at + if (length <= 0) 0f else (chapters.before(file, offset).toFloat() / length).coerceIn(0f, LAST)
    }
    /** The file a place lies in, and the characters before it there. */
    fun spot(place: Float): Pair<Int, Int> = if (count == 0) 0 to 0 else chapter(place).let { chapters.place(it, (within(place) * lengths[it]).roundToInt()) }

    /** The part of the book before a place, 0 to 1. */
    fun share(place: Float): Float {
        if (count == 0) return 0f
        val chapter = chapter(place)
        return ((starts[chapter] + within(place).toDouble() * lengths[chapter]) / starts[count].coerceAtLeast(1)).toFloat()
    }

    /** Minutes from a place to the end of its chapter and to the end of the book; null as long as nobody knows. */
    fun minutesLeft(place: Float, wordsPerMinute: Int): Pair<Int, Int>? {
        if (counted == null || wordsPerMinute <= 0) return null
        val chapter = chapter(place)
        val here = (counted[chapter] * (1 - within(place)).toDouble()).toLong()
        return (here / wordsPerMinute).toInt() to ((here + ahead[chapter + 1]) / wordsPerMinute).toInt()
    }

    /** Minutes a whole chapter takes; 0 for one that is only a picture, and as long as nobody knows. */
    fun minutes(chapter: Int, wordsPerMinute: Int): Int =
        if (counted == null || wordsPerMinute <= 0 || counted[chapter] <= 0) 0 else ((counted[chapter] + wordsPerMinute - 1) / wordsPerMinute)

    /** The number of a chapter with its name: "Глава 12. Сто двенадцать ступеней". */
    fun title(chapter: Int): String = names.getOrNull(chapter)?.let { (number, name) ->
        if (number.isEmpty()) name else if (name.isEmpty()) t("app.reader.chapter.number", "n" to number) else t("app.reader.chapter.number.name", "n" to number, "name" to name)
    }.orEmpty()
}

internal fun stripBook(outline: Outline, words: List<UInt>?): StripBook = StripBook(
    IntArray(outline.chapters.size) { outline.chapters[it].length.toInt() }, words?.let { all -> IntArray(all.size) { all[it].toInt() } }, outline.chapters.map { it.title },
    outline.chapters.map { it.number.toInt() },
) { outline.chapters[it].goesOn }

/** One place after the comma, as the foot of the page and the file for the other devices show it. */
internal fun exactPercent(share: Float): String = (share.coerceIn(0f, 1f) * 100f).let {
    // Never more than was read, as with the whole ones: 34,0 % at the foot and 33 % on the horizon would be two places.
    t("ui.percent", "n" to decimalTold(if (it >= 99.95f) 100f else floor(it * 10f) / 10f, 1))
}

/** Whole percents under the lamp; 100 only at the very end. */
internal fun wholePercent(share: Float): Int = (share.coerceIn(0f, 1f) * 100f).let { if (it >= 99.95f) 100 else it.toInt() }

/** "17 мин", "7 ч 14 мин", "<1 мин". */
internal fun minutesShort(minutes: Int): String = if (minutes <= 0) t("app.reader.minute.less.short") else duration(minutes * 60.0)

/** As wide as any of them: that much room is kept, and nothing moves while they run under a finger. */
internal fun longestTime(): String = t("ui.hm", "h" to 88, "m" to 88)

/** Facts in one line, "Вы здесь, 34,2 %". One that nobody knows is left out. */
internal fun listed(vararg facts: String?): String =
    facts.filterNotNull().filter { it.isNotEmpty() }.reduceOrNull { before, fact -> t("ui.list", "a" to before, "b" to fact) }.orEmpty()

/** "Вернуться на 34 %", and where there is no room for so much "34 %". Between two places of the same whole percent the exact one says more. */
internal fun wayBackWords(back: Float, here: Float, whole: Boolean = true): String {
    val percent = if (wholePercent(back) == wholePercent(here)) exactPercent(back) else t("ui.percent", "n" to wholePercent(back))
    return if (whole) t("app.reader.back.to.button", "percent" to percent) else percent
}

/** What a finger on the book points at. */
internal enum class What {
    /** The beginning of a chapter. */
    Chapter,
    /** A bookmark. */
    Mark,
    /** The place where the reader is: nothing happens there. */
    Here,
    /** The place before the last jump. */
    Back,
    /** Exactly the place under the finger. */
    Place,
}

@Immutable
internal data class Aim(val what: What, val place: Float, /** Which of the bookmarks. */ val mark: Int = -1) {
    /** The finger is on the book itself and not on one of the things that stand there: a lamp that is pulled is seen right under it. */
    val free get() = what == What.Chapter || what == What.Place

    /** From the other one the finger just went on, along the book or on the same thing: there is no step between them. */
    fun follows(other: Aim): Boolean = if (free) other.free else what == other.what && mark == other.mark
}

/** How near a finger has to be to a flag, to the ring at the old place and to the lamp: pressed from above, and while it pulls the lamp past them. */
private const val PRESSED = 11f
private const val PASSED = 6f
private const val GRIP = 15f

/** The beginning of a chapter is a notch, at most so wide: a finger that lifts there means it. */
private const val NOTCH = 16f

/** A finger so far over the line has left the book: the lamp goes home, and nothing happens when it is lifted there. */
private const val GONE = 150f

/** A chapter narrower than this, before the glass opens it, is one of hundreds: nobody aims at a place inside of it. */
private const val TIGHT = 8f

/**
 * What a finger means that is at `s` along the book and `up` over the line. One that only presses means the thing it sees there: a flag,
 * the ring, the lamp, a chapter. One that `pulls` the lamp means places, and there are notches on its way: beginnings of chapters, bookmarks,
 * the place it came from (`here`) and the one before (`back`).
 */
internal fun aimAt(ranks: Ranks, s: Float, up: Float, pulls: Boolean, here: Float, back: Float?, marks: FloatArray): Aim {
    if (up > GONE) return Aim(What.Here, here)
    val at = s.coerceIn(0f, ranks.width - 0.01f)
    val home = abs(ranks.s(here) - at)
    if (if (pulls) home <= PASSED else home <= GRIP && up > ranks.highAt(ranks.s(here)) - 8f) return Aim(What.Here, here)
    if (pulls || up > ranks.measures.lies) {
        val reach = if (pulls) PASSED else PRESSED
        var flag = -1
        var near = reach
        for (mark in marks.indices) {
            val away = abs(ranks.s(marks[mark]) - at)
            if (away > near || flag >= 0 && away == near) continue
            near = away
            flag = mark
        }
        if (back != null) abs(ranks.s(back) - at).let { if (it <= reach && (flag < 0 || it < near)) return Aim(What.Back, back) }
        if (flag >= 0) return Aim(What.Mark, marks[flag], flag)
    }
    val chapter = ranks.chapterAt(at)
    val wide = ranks.wide(chapter)
    val notch = minOf(NOTCH, wide * 0.5f)
    // What lies behind the notch is the whole chapter: every place of it can be reached.
    val within = if (wide <= notch) 0f else ((at - ranks.from(chapter) - notch) / (wide - notch)).coerceIn(0f, LAST)
    return when {
        ranks.width / ranks.count < TIGHT || !pulls && wide < ranks.measures.broad || within <= 0f -> Aim(What.Chapter, chapter.toFloat())
        else -> Aim(What.Place, chapter + within)
    }
}
