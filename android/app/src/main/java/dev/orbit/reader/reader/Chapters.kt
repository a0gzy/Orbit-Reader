package dev.orbit.reader.reader

import dev.orbit.reader.core.Outline

// Places in a book are counted in its files, and people count in chapters as the contents have them. Mostly that is the same; but a long chapter
// may have been cut into several files, and in FB2 every scene and every note is one. The core says which of them go on. No Android here.

/** The chapters of a book and the files they lie in. `lengths`: characters of every file. */
internal class Chapters(lengths: IntArray, goesOn: (Int) -> Boolean) {
    private val size = lengths.size
    /** The first file of every chapter, and behind the last of them the number of all files. */
    private val first = ((0 until size).filter { it == 0 || !goesOn(it) } + size).toIntArray()
    /** Characters of the book before every file, and behind the last of them all of it. */
    private val starts = LongArray(size + 1).also { for (file in 0 until size) it[file + 1] = it[file] + lengths[file] }

    val count: Int get() = first.size - 1

    /** The chapter a file belongs to; behind the end of the book it is the last one. */
    fun of(file: Int): Int = if (count == 0) 0 else first.binarySearch(file.coerceIn(0, size - 1)).let { if (it >= 0) it else -it - 2 }

    /** The files of a chapter; without chapters there are none. */
    fun files(chapter: Int): IntRange = if (count == 0) IntRange.EMPTY else chapter.coerceIn(0, count - 1).let { first[it] until first[it + 1] }

    /** Characters of a chapter. */
    fun length(chapter: Int): Int = files(chapter).let { if (it.isEmpty()) 0 else (starts[it.last + 1] - starts[it.first]).toInt() }

    /** Characters between the beginning of its chapter and a place. */
    fun before(file: Int, offset: Int): Int = if (count == 0) 0 else (starts[file.coerceIn(0, size - 1)] - starts[first[of(file)]]).toInt() + offset

    /** The file so many characters into the book, and the characters before the place there. */
    fun at(from: Long): Pair<Int, Int> {
        if (count == 0) return 0 to 0
        var file = starts.binarySearch(from.coerceAtLeast(0), 0, size).let { if (it >= 0) it else -it - 2 }
        // Behind files without a word, should there ever be one.
        while (file + 1 < size && starts[file + 1] <= from) file++
        return file to (from - starts[file]).coerceIn(0, starts[file + 1] - starts[file]).toInt()
    }

    /** The same so many characters into a chapter; its end is not yet the next one. */
    fun place(chapter: Int, into: Int): Pair<Int, Int> {
        val files = files(chapter)
        if (files.isEmpty()) return 0 to 0
        val (file, offset) = at(starts[files.first] + into)
        return if (file > files.last) files.last to (starts[files.last + 1] - starts[files.last]).toInt() else file to offset
    }

    /** The part of the book, 0 to 1, that the chapter of a file takes. */
    fun span(file: Int): ClosedFloatingPointRange<Float> {
        val files = files(of(file))
        val whole = starts[size].coerceAtLeast(1).toFloat()
        return if (files.isEmpty()) 0f..0f else starts[files.first] / whole..starts[files.last + 1] / whole
    }
}

internal fun chaptersOf(outline: Outline): Chapters = Chapters(IntArray(outline.chapters.size) { outline.chapters[it].length.toInt() }) { outline.chapters[it].goesOn }

// ---- The first words of a file

/**
 * Openings of chapter headings that are not in the table of contents. The word alone is none: "Книга лежала на столе." and "Том молчал." are
 * sentences. A number has to follow, or a word for one, and behind it a sign or nothing.
 */
private val HEADING = Regex(
    "^(?:(?:глава|часть|книга|том|chapter|part)\\s+(?:\\d{1,4}|[ivxlc]{1,7})(?![\\p{L}\\d]).*" +
        "|(?:глава|часть|книга|том)\\s+(?:(?:двадцать|тридцать|сорок|пятьдесят|шестьдесят|семьдесят|восемьдесят|девяносто|сто)\\s+)?" +
        "(?:перв|втор|трет|четв[её]рт|пят|шест|седьм|восьм|девят|десят|\\p{L}{2,9}надцат|двадцат|тридцат|сороков|\\p{L}{3,7}десят|девяност|сот|последн)(?:ая|ья|ый|ий|ой)(?:\\s*[.,:–—-].*)?" +
        "|(?:chapter|part)\\s+(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|\\p{L}{3,6}teen|twenty|thirty)(?![\\p{L}\\d]).*" +
        "|(?:пролог|эпилог|интерлюдия|послесловие|предисловие|prologue|epilogue|interlude)(?:\\s*[.:–—-].*)?)$",
    RegexOption.IGNORE_CASE
)

/** Whether the first line of a file is the heading of a chapter by its words. */
internal fun saysChapter(line: String): Boolean = line.length <= 120 && HEADING.matches(line)

private val BLANKS = Regex("\\s+")

/**
 * Whether a line says the title of a chapter: the same words, fewer of them, or a name behind it, "Глава 5. Лёд". It does not when it only begins
 * with the title, as "19 октября" begins with the number of the note 1, and "Лёд трещал всю ночь" with the name of its chapter.
 */
internal fun saysTitle(line: String, title: String): Boolean {
    val own = line.trim().replace(BLANKS, " ")
    val known = title.trim().replace(BLANKS, " ")
    if (own.isEmpty() || known.isEmpty()) return false
    if (known.startsWith(own, ignoreCase = true)) return true
    if (!own.startsWith(known, ignoreCase = true)) return false
    val rest = own.substring(known.length)
    val next = rest.trimStart().firstOrNull() ?: return true
    return !next.isLetterOrDigit() || rest[0] == ' ' && next.isUpperCase()
}
