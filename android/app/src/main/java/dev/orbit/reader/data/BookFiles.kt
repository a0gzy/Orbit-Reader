package dev.orbit.reader.data

import dev.orbit.reader.say.t
import java.io.InputStream

// What the name of a file tells about the book in it. The core reads the files; here is only decided what is shown to it, and what it is called
// until it has answered. Plain words, no Android here.

/** Endings of files with a text. */
private val TEXTS = setOf("epub", "fb2", "txt", "md", "markdown", "pdf", "cbz", "htm", "html", "xhtml")
private const val ZIP = "zip"

/** What the ending of a name says, in small letters. */
private fun ending(name: String): String = name.substringAfterLast('.', "").lowercase()

/** A name without its last ending. */
private fun short(name: String): String = name.substringBeforeLast('.')

/** Whether a file is worth giving to the core: a book, or a zip file, for one may lie in it. */
internal fun isBookFile(name: String): Boolean = ending(name).let { it in TEXTS || it == ZIP }

/** Any archive may be a "photos.zip". Only a name like "book.fb2.zip" says that there is a book in it, for all others somebody has to look. */
internal fun isUncertain(name: String): Boolean = ending(name) == ZIP && ending(short(name)) !in TEXTS

/** "FB2" for "book.fb2" and for "book.fb2.zip". */
internal fun kindOf(name: String): String = (if (ending(name) == ZIP && !isUncertain(name)) ending(short(name)) else ending(name)).uppercase()

/**
 * The title of a book of which only the file is known, by the rule of the core: "Sea.txt", "Sea.txt.zip" and "Sea.zip" are "Sea", and where somebody wrote
 * "The_quiet_sea.txt" those are three words.
 */
internal fun titleOf(name: String): String {
    val bare = if (ending(name) == ZIP && !isUncertain(name)) short(short(name)) else short(name)
    if ('_' !in bare) return bare
    return bare.split('_').map(String::trim).filter(String::isNotEmpty).joinToString(" ").ifEmpty { bare }
}

/** The core reads no larger files, and an archive with a whole library in it would not even fit into the memory. */
internal const val LARGEST = 80_000_000L

internal fun tooLarge(): Nothing = throw IllegalStateException(t("app.charts.file.too.large.in"))

/** Everything a stream gives, `size` bytes as somebody says, but never more than [LARGEST]. */
internal fun readAll(input: InputStream, size: Long, most: Long = LARGEST): ByteArray {
    if (size > most) tooLarge()
    var bytes = ByteArray(if (size > 0) size.toInt() else minOf(1L shl 16, most).toInt())
    var filled = 0
    while (true) {
        if (filled < bytes.size) {
            val count = input.read(bytes, filled, bytes.size - filled)
            if (count < 0) break
            filled += count
            continue
        }
        // There may be more of it than was said.
        val next = input.read()
        if (next < 0) break
        if (filled >= most) tooLarge()
        bytes = bytes.copyOf(minOf(filled * 2L + 1, most).toInt())
        bytes[filled++] = next.toByte()
    }
    return if (filled == bytes.size) bytes else bytes.copyOf(filled)
}

/** Some apps hand over files without an ending: then the type of the file gives one. */
internal fun withEnding(name: String, type: String?): String {
    if (isBookFile(name)) return name
    val ending = when (type?.substringBefore(';')?.trim()?.lowercase()) {
        "application/epub+zip" -> "epub"
        "application/pdf" -> "pdf"
        "application/vnd.comicbook+zip", "application/x-cbz" -> "cbz"
        "text/html" -> "html"
        "application/xhtml+xml" -> "xhtml"
        "application/x-fictionbook+xml", "application/x-fictionbook", "application/fb2+xml", "application/fb2", "text/fb2+xml" -> "fb2"
        "application/fb2+zip", "application/x-fictionbook+zip", "application/x-zip-compressed-fb2" -> "fb2.zip"
        "application/zip", "application/x-zip", "application/x-zip-compressed" -> ZIP
        "text/markdown", "text/x-markdown" -> "md"
        "text/plain" -> "txt"
        else -> return name
    }
    return "$name.$ending"
}
