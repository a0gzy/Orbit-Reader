package dev.orbit.reader.library

import androidx.compose.runtime.Immutable
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.data.inClouds
import dev.orbit.reader.data.kindOf
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.many
import dev.orbit.reader.say.sentence
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.ChapterName
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.roughDuration

// What the sky says about its books. Plain words, no Android here.

/** A strong number with the quiet words that belong to it: "17 мин" "до конца главы". */
@Immutable
internal data class Fact(val figure: String, val about: String)

/**
 * What stands under the name of the open book: where one is in it, and what is left from there. `left`: the numbers run along with the lamp. `chapter`: the one
 * that `line` tells of, its number apart from its name.
 */
@Immutable
internal data class Told(val line: String, val facts: List<Fact> = emptyList(), val left: Boolean = false, val chapter: ChapterName? = null)

internal fun span(minutes: Int): String = duration(minutes * 60.0)

/** Things that stand one after the other in a line: "a, b, c". */
internal fun listed(parts: List<String>): String = parts.reduceOrNull { before, next -> t("ui.list", "a" to before, "b" to next) }.orEmpty()

/** The same for things that have commas themselves: "a; b; c". */
internal fun joined(parts: List<String>): String = parts.reduceOrNull { before, next -> t("app.library.list", "a" to before, "b" to next) }.orEmpty()

/** "34 главы": the number stands large and its word small beside it. Where a language has no space between them all of it is the number. */
private fun factOf(words: String): Fact {
    val space = words.indexOfFirst { it == ' ' || it == NBSP[0] }
    return if (space < 0) Fact(words, "") else Fact(words.take(space), words.drop(space + 1))
}

/** `spot`: the lamp was taken there. Without a `path` its chapters are still being read. */
internal fun toldOf(book: Book, path: OrbitPath?, spot: Spot?): Told {
    if (!book.here) {
        val file = book.file?.let { Fact(sizeOf(it), kindOf(it.name)) }
        return Told(t("app.library.sky.cloud", "in" to inClouds(book.file?.clouds.orEmpty())), listOfNotNull(file))
    }
    if (book.way == Way.Reading && path == null) return Told("")
    if (book.fixedPages) {
        val line = when {
            path != null && (spot != null || book.way == Way.Reading) -> sentence(t("ui.page", "n" to ((spot?.chapter ?: path.chapter) + 1)))
            book.way == Way.Unread -> t("app.library.sky.unread")
            else -> t("app.library.book.finished")
        }
        return Told(line, listOf(factOf(many("ui.page.count", book.chapters))))
    }
    if (path == null || spot == null && book.way != Way.Reading) {
        val chapters = path?.run { numbers.count { it > 0 }.takeIf { it > 0 } ?: count } ?: book.chapters
        val long = if (chapters > 0) factOf(many("ui.chapters", chapters)) else null
        val hours = path?.let { Fact(roughDuration(it.minutes), t("app.library.sky.hours.unit")) }
        return Told(if (book.way == Way.Unread) t("app.library.sky.unread") else t("app.library.book.finished"), listOfNotNull(long, hours))
    }
    val (chapter, whole) = path.left(spot)
    val all = Fact(span(whole), t("ui.to.book"))
    val at = spot?.chapter ?: path.chapter
    // In the last chapter both would be the same.
    return Told(path.title(at), if (chapter < whole) listOf(Fact(span(chapter), t("ui.to.chapter")), all) else listOf(all), left = true, path.name(at))
}

/** What the lamp button does; `short` where there is hardly room for one word, `coming` while the book is on its way out of Dropbox. */
internal fun actOf(book: Book, away: Boolean, short: Boolean = false, coming: Boolean = false): String = when {
    coming -> t("app.library.sky.coming.button")
    !book.here -> t("ui.download")
    short -> if (away) t("app.library.sky.here.button.short") else t("ui.read")
    away -> t("app.library.sky.here.button")
    book.way == Way.Unread -> t("ui.begin")
    book.way == Way.Finished -> t("ui.again")
    else -> t("ui.go.on")
}

/** The way back to the place of the reader. To nought or to a hundred percent nobody returns. */
internal fun backOf(book: Book, percent: Int): String = when {
    book.way == Way.Unread -> t("app.library.sky.beginning.button")
    book.way == Way.Finished || percent == 0 -> t("app.library.sky.back.button")
    else -> t("ui.return", "percent" to t("ui.percent", "n" to percent))
}

/** How far a book is: a neighbour in the sky, or one that stands on the shelf. `inside`: after other words, where nothing begins with a large letter. */
internal fun stateOf(book: Book, inside: Boolean = false): String = when (book.way) {
    Way.Unread -> if (inside) t("ui.state.unread") else t("app.library.book.unread")
    Way.Reading -> t("ui.percent", "n" to progress(book.percent))
    Way.Finished -> if (inside) t("ui.state.finished") else t("app.library.book.finished")
    Way.Cloud -> inClouds(book.file?.clouds.orEmpty()).let { if (inside) it else sentence(it) }
}

/** What stands above the name of a neighbour: its number, for a book on its own its author. */
internal fun rankOf(book: Book): String = if (book.number.isEmpty()) book.author else t("app.library.book.volume", "n" to book.number)

/** Author and series on two lines: where one is too short for both, a series would be torn from its number. Null when there is only one of them. */
internal fun originApart(book: Book): String? = if (book.author.isBlank() || book.inSeries.isEmpty()) null else book.author + "\n" + book.inSeries

/** The same for a chapter: its name begins on the second line, and the number on its own needs no dot. Null when it has only one of them, and where there is no chapter. */
internal fun chapterApart(chapter: ChapterName?): String? =
    if (chapter == null || chapter.number.isEmpty() || chapter.name.isEmpty()) null else t("app.library.sky.chapter", "n" to chapter.number) + "\n" + chapter.name

/** A book for those who hear the page. */
internal fun saidOf(book: Book): String =
    listed(listOfNotNull(if (book.number.isEmpty()) null else rankOf(book), book.name, stateOf(book, inside = true)))

/** "2,4 МБ", also of the smallest file. */
internal fun sizeOf(file: RemoteBook): String = t("app.library.size.mb", "n" to decimal((file.size.toDouble() / 1_000_000).coerceAtLeast(0.1)))
