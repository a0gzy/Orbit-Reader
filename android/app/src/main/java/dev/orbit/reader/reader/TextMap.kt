package dev.orbit.reader.reader

/**
 * Where Russian words may be broken, by the classic syllable rules (vowel,
 * consonant and the letters "й ь ъ"). Android has hyphenation patterns only
 * for some languages and some devices ship none at all, so the reader does
 * not depend on them.
 *
 * Returns UTF-16 indices of `text`; a break is allowed before each of them.
 */
fun russianBreaks(text: String): IntArray {
    val found = ArrayList<Int>()
    val classes = CharArray(48)
    var index = 0
    while (index < text.length) {
        if (letterClass(text[index]) == NONE) {
            index++
            continue
        }
        val start = index
        while (index < text.length && letterClass(text[index]) != NONE) index++
        val length = index - start
        // Short words are never broken; absurdly long runs are not words.
        if (length < 5 || length > classes.size) continue
        for (i in 0 until length) classes[i] = letterClass(text[start + i])
        for (at in 2..length - 2) {
            if (breakable(classes, length, at) &&
                hasVowel(classes, 0, at) && hasVowel(classes, at, length)
            ) {
                found.add(start + at)
            }
        }
    }
    return found.toIntArray()
}

private const val NONE = ' '
private const val VOWEL = 'g'
private const val CONSONANT = 's'
private const val SIGN = 'x'

private fun letterClass(char: Char): Char = when (char.lowercaseChar()) {
    'а', 'е', 'ё', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я' -> VOWEL
    'й', 'ь', 'ъ' -> SIGN
    in 'б'..'щ' -> CONSONANT
    else -> NONE
}

private fun hasVowel(classes: CharArray, from: Int, to: Int): Boolean {
    for (i in from until to) if (classes[i] == VOWEL) return true
    return false
}

/** Whether a word with these letter classes may be broken before `at`. */
private fun breakable(c: CharArray, n: Int, at: Int): Boolean {
    fun cls(i: Int): Char = if (i in 0 until n) c[i] else NONE
    val before = cls(at - 1)
    val here = cls(at)
    val after = cls(at + 1)
    return when {
        // "й ь ъ" close a syllable: боль-шой, дей-ствие.
        before == SIGN -> after != NONE
        // Two vowels in a row: по-этому.
        before == VOWEL && here == VOWEL -> after != NONE
        // vowel consonant | consonant vowel: сес-тра is avoided, кас-са kept.
        cls(at - 2) == VOWEL && before == CONSONANT && here == CONSONANT && after == VOWEL -> true
        // consonant vowel | consonant vowel: мо-ло-ко.
        cls(at - 2) == CONSONANT && before == VOWEL && here == CONSONANT && after == VOWEL -> true
        // vowel consonant | consonant consonant vowel: сес-тра.
        cls(at - 2) == VOWEL && before == CONSONANT && here == CONSONANT &&
            after == CONSONANT && cls(at + 2) == VOWEL -> true
        // vowel consonant consonant | consonant consonant vowel.
        cls(at - 3) == VOWEL && cls(at - 2) == CONSONANT && before == CONSONANT &&
            here == CONSONANT && after == CONSONANT && cls(at + 2) == VOWEL -> true
        else -> false
    }
}

private const val SOFT_HYPHEN = '­'

/**
 * Name changes and collapsed paragraph separators in the displayed text, and
 * the way between positions in the original and in the replaced text. A
 * position inside a replaced word maps to the start of the word.
 */
class Replacement(original: String, rules: List<Pair<String, String>>) {
    private val origStart: IntArray
    private val origEnd: IntArray
    private val replStart: IntArray
    private val replEnd: IntArray
    val text: String
    val paragraphStarts: IntArray

    init {
        val found = ArrayList<Triple<Int, Int, String>>()
        // Keep one newline. Positions in the removed blank rows follow the next paragraph.
        for (match in PARAGRAPH_BREAK.findAll(original)) {
            found += Triple(match.range.first + 1, match.range.last + 1, "")
        }
        for ((from, to) in rules) {
            if (from.isEmpty()) continue
            var at = original.indexOf(from)
            while (at >= 0) {
                val end = at + from.length
                val before = if (at > 0) original[at - 1] else ' '
                val after = if (end < original.length) original[end] else ' '
                if (!before.isLetterOrDigit() && !after.isLetterOrDigit()) found += Triple(at, end, to)
                at = original.indexOf(from, end)
            }
        }
        // Earlier first; at one place the longer rule wins; overlaps are dropped.
        found.sortWith(compareBy<Triple<Int, Int, String>> { it.first }.thenByDescending { it.second })
        val kept = ArrayList<Triple<Int, Int, String>>()
        for (match in found) if (kept.isEmpty() || match.first >= kept.last().second) kept += match
        origStart = IntArray(kept.size)
        origEnd = IntArray(kept.size)
        replStart = IntArray(kept.size)
        replEnd = IntArray(kept.size)
        val paragraphs = ArrayList<Int>()
        val out = StringBuilder(original.length)
        var from = 0
        kept.forEachIndexed { i, (start, end, to) ->
            out.append(original, from, start)
            origStart[i] = start
            origEnd[i] = end
            replStart[i] = out.length
            if (to.isEmpty() && original[end - 1] == '\n') paragraphs += out.length
            out.append(to)
            replEnd[i] = out.length
            from = end
        }
        out.append(original, from, original.length)
        text = if (kept.isEmpty()) original else out.toString()
        paragraphStarts = paragraphs.toIntArray()
    }

    private fun last(starts: IntArray, at: Int): Int {
        var low = 0
        var high = starts.size
        while (low < high) {
            val middle = (low + high) ushr 1
            if (starts[middle] <= at) low = middle + 1 else high = middle
        }
        return low - 1
    }

    /** UTF-16 index in the original -> index in the replaced text. */
    fun toReplaced(at: Int): Int {
        val i = last(origStart, at)
        if (i < 0) return at
        return if (at < origEnd[i]) replStart[i] else at - origEnd[i] + replEnd[i]
    }

    /** UTF-16 index in the replaced text -> index in the original. */
    fun toOriginal(at: Int): Int {
        val i = last(replStart, at)
        if (i < 0) return at
        return if (at < replEnd[i]) origStart[i] else at - replEnd[i] + origEnd[i]
    }
}

private val PARAGRAPH_BREAK = Regex("""\n(?:[^\S\n]*\n)++""")

/**
 * The text as it is laid out, and the way back to the text of the core.
 *
 * The core counts positions in characters (Unicode code points). Android
 * layouts count UTF-16 units of the displayed string, which also carries the
 * soft hyphens added here and the replaced names. Every position crossing the
 * border between the two goes through this class.
 */
class TextMap(
    val original: String,
    hyphenate: Boolean,
    rules: List<Pair<String, String>> = emptyList(),
) {
    private val names = Replacement(original, rules)
    private val shown = names.text

    /** Indices in the replaced text (UTF-16) that got a soft hyphen in front. */
    private val inserts: IntArray = if (hyphenate) russianBreaks(shown) else IntArray(0)
    private val plain = original.none { it.isSurrogate() }

    val display: String = if (inserts.isEmpty()) {
        shown
    } else {
        val out = StringBuilder(shown.length + inserts.size)
        var from = 0
        for (at in inserts) {
            out.append(shown, from, at).append(SOFT_HYPHEN)
            from = at
        }
        out.append(shown, from, shown.length).toString()
    }

    /** Length of the original text in characters. */
    val chars: Int = if (plain) original.length else original.codePointCount(0, original.length)

    private val paragraphStarts = IntArray(names.paragraphStarts.size) { i ->
        val at = names.paragraphStarts[i]
        at + insertsUpTo(at)
    }

    /** A hard line break within a paragraph has no extra space. */
    fun paragraphEndsAt(end: Int): Boolean =
        end in 1 until display.length && display[end - 1] == '\n' && paragraphStarts.binarySearch(end) >= 0

    /** Copy the original words, with a single newline between nonempty lines. */
    fun selectedText(start: Int, end: Int): String {
        val from = unitOf(toChars(minOf(start, end)))
        val to = unitOf(toChars(maxOf(start, end)))
        return original.substring(from, to).replace('\uFFFC', ' ').lineSequence()
            .filter { it.isNotBlank() }.joinToString("\n").trim()
    }

    private fun insertsUpTo(index: Int): Int {
        // Number of inserts placed at a replaced-text index <= `index`.
        var low = 0
        var high = inserts.size
        while (low < high) {
            val middle = (low + high) ushr 1
            if (inserts[middle] <= index) low = middle + 1 else high = middle
        }
        return low
    }

    /** The place that was asked for last, in characters and in UTF-16 units: the next one mostly lies close behind it. */
    @Volatile
    private var asked = 0L

    private fun unitOf(chars: Int): Int {
        val last = asked
        val unit = original.offsetByCodePoints(last.toInt(), chars - (last ushr 32).toInt())
        asked = (chars.toLong() shl 32) or unit.toLong()
        return unit
    }

    /** Offset in characters of the core -> index in the displayed string. */
    fun toDisplay(chars: Int): Int {
        val unit = if (plain) chars.coerceIn(0, original.length) else unitOf(chars.coerceIn(0, this.chars))
        val replaced = names.toReplaced(unit)
        return replaced + insertsUpTo(replaced)
    }

    /** Index in the displayed string -> offset in characters of the core. */
    fun toChars(display: Int): Int {
        // The k-th insert sits at display index inserts[k] + k.
        var low = 0
        var high = inserts.size
        while (low < high) {
            val middle = (low + high) ushr 1
            if (inserts[middle] + middle < display) low = middle + 1 else high = middle
        }
        val replaced = (display - low).coerceIn(0, shown.length)
        val unit = names.toOriginal(replaced).coerceIn(0, original.length)
        return if (plain) unit else original.codePointCount(0, unit)
    }

    /** Whether the displayed string continues a word at `display`. */
    fun insideWord(display: Int): Boolean {
        if (display <= 0 || display >= this.display.length) return false
        val before = this.display[display - 1]
        return before == SOFT_HYPHEN ||
            (before.isLetter() && this.display[display].isLetter())
    }
}
