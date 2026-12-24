package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.data.kindOf
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.plural
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.roughDuration
import java.util.Locale

// What the sky says about its books. Plain words, no Android here.

/** A strong number with the quiet words that belong to it: "17 мин" "до конца главы". */
@Immutable
internal data class Fact(val figure: String, val about: String)

/** What stands under the name of the open book: where one is in it, and what is left from there. `left`: the numbers run along with the lamp. */
@Immutable
internal data class Told(val line: String, val facts: List<Fact> = emptyList(), val left: Boolean = false)

internal fun span(minutes: Int): String = duration(minutes * 60.0)

/** `spot`: the lamp was taken there. Without a `path` its chapters are still being read. */
internal fun toldOf(book: Book, path: OrbitPath?, spot: Spot?): Told {
    if (!book.here) {
        val file = book.file?.let { Fact(size(it.size.toLong()), kindOf(it.name)) }
        return Told("Лежит в${NBSP}Dropbox", listOfNotNull(file))
    }
    if (book.way == Way.Reading && path == null) return Told("")
    if (path == null || spot == null && book.way != Way.Reading) {
        val chapters = path?.run { numbers.count { it > 0 }.takeIf { it > 0 } ?: count } ?: book.chapters
        val long = if (chapters > 0) Fact("$chapters", plural(chapters.toLong(), "глава", "главы", "глав")) else null
        val hours = path?.let { Fact(roughDuration(it.minutes), "чтения") }
        return Told(if (book.way == Way.Unread) "Ещё не${NBSP}начата" else "Прочитана", listOfNotNull(long, hours))
    }
    val (chapter, whole) = path.left(spot)
    val all = Fact(span(whole), "до${NBSP}конца книги")
    // In the last chapter both would be the same.
    return Told(path.title(spot?.chapter ?: path.chapter), if (chapter < whole) listOf(Fact(span(chapter), "до${NBSP}конца главы"), all) else listOf(all), left = true)
}

/** What the lamp button does; `short` where there is hardly room for one word, `coming` while the book is on its way out of Dropbox. */
internal fun actOf(book: Book, away: Boolean, short: Boolean = false, coming: Boolean = false): String = when {
    coming -> "Скачиваем…"
    !book.here -> "Скачать"
    short -> if (away) "Отсюда" else "Читать"
    away -> "Читать отсюда"
    book.way == Way.Unread -> "Начать читать"
    book.way == Way.Finished -> "Читать снова"
    else -> "Читать дальше"
}

/** The way back to the place of the reader. To nought or to a hundred percent nobody returns. */
internal fun backOf(book: Book, percent: Int): String = when {
    book.way == Way.Unread -> "В${NBSP}начало"
    book.way == Way.Finished || percent == 0 -> "Вернуться"
    else -> "Вернуться к$NBSP$percent$NBSP%"
}

/** How far a neighbour is. */
internal fun stateOf(book: Book): String = when (book.way) {
    Way.Unread -> "Не${NBSP}начата"
    Way.Reading -> "${progress(book.percent)}$NBSP%"
    Way.Finished -> "Прочитана"
    Way.Cloud -> "В${NBSP}Dropbox"
}

/** What stands above the name of a neighbour: its number, for a book on its own its author. */
internal fun rankOf(book: Book): String = if (book.number.isEmpty()) book.author else "Книга$NBSP${book.number}"

/** Author and series on two lines: where one is too short for both, a series would be torn from its number. Null when there is only one of them. */
internal fun originApart(book: Book): String? = if (book.author.isBlank() || book.series.isEmpty()) null else book.author + "\n" + book.origin.removePrefix("${book.author}. ")

private val NUMBERED = Regex("^(Глава$NBSP\\S+)\\. ")

/** The same for a chapter: its name begins on the second line, and the number on its own needs no dot. Null when it has only one of them. */
internal fun chapterApart(line: String): String? = if (NUMBERED.containsMatchIn(line)) line.replace(NUMBERED, "$1\n") else null

/** A book for those who hear the page. */
internal fun saidOf(book: Book): String =
    listOfNotNull(if (book.number.isEmpty()) null else rankOf(book), book.name, stateOf(book).replaceFirstChar(Char::lowercase)).joinToString(", ")

private fun size(bytes: Long): String = String.format(Locale.forLanguageTag("ru"), "%.1f", (bytes / 1_000_000.0).coerceAtLeast(0.1)).removeSuffix(",0") + "${NBSP}МБ"
