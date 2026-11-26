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
 * The text as it is laid out, and the way back to the text of the core.
 *
 * The core counts positions in characters (Unicode code points). Android
 * layouts count UTF-16 units of the displayed string, which also carries the
 * soft hyphens added here. Every position crossing the border between the two
 * goes through this class.
 */
class TextMap(val original: String, hyphenate: Boolean) {
    /** Indices in `original` (UTF-16) that got a soft hyphen in front. */
    private val inserts: IntArray = if (hyphenate) russianBreaks(original) else IntArray(0)
    private val plain = original.none { it.isSurrogate() }

    val display: String = if (inserts.isEmpty()) {
        original
    } else {
        val out = StringBuilder(original.length + inserts.size)
        var from = 0
        for (at in inserts) {
            out.append(original, from, at).append(SOFT_HYPHEN)
            from = at
        }
        out.append(original, from, original.length).toString()
    }

    /** Length of the original text in characters. */
    val chars: Int = if (plain) original.length else original.codePointCount(0, original.length)

    private fun insertsUpTo(index: Int): Int {
        // Number of inserts placed at an original index <= `index`.
        var low = 0
        var high = inserts.size
        while (low < high) {
            val middle = (low + high) ushr 1
            if (inserts[middle] <= index) low = middle + 1 else high = middle
        }
        return low
    }

    /** Offset in characters of the core -> index in the displayed string. */
    fun toDisplay(chars: Int): Int {
        val unit = if (plain) chars.coerceIn(0, original.length)
        else original.offsetByCodePoints(0, chars.coerceIn(0, this.chars))
        return unit + insertsUpTo(unit)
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
        val unit = (display - low).coerceIn(0, original.length)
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
