package dev.orbit.reader.reader

/**
 * Words of `text` between two UTF-16 indices, counted as the core counts
 * them (`statistics::words`): runs of non-space characters, a lone picture
 * placeholder (U+FFFC) is not a word.
 */
fun countWords(text: CharSequence, from: Int = 0, to: Int = text.length): Int {
    var words = 0
    var inWord = false
    var onlyPicture = true
    val end = to.coerceAtMost(text.length)
    var i = from.coerceAtLeast(0)
    while (i < end) {
        val c = text[i]
        if (c.isWhitespace()) {
            if (inWord && !onlyPicture) words++
            inWord = false
            onlyPicture = true
        } else {
            inWord = true
            if (c != '\uFFFC') onlyPicture = false
        }
        i++
    }
    if (inWord && !onlyPicture) words++
    return words
}
