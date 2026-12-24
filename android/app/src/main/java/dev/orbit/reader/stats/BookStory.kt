package dev.orbit.reader.stats

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookReport

/** Under the large figures of a book what they leave out, and what is missing in them. */
@Composable
internal fun BookStory(
    book: BookReport,
    /** The length of the book in words, 0 when nobody knows it, and whether its text is here. */
    length: Long, mapped: Boolean,
    today: Int, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Start,
) {
    val told = bookStory(book, today)
    val notes = bookNotes(book, length, mapped)
    if (told.isEmpty() && notes.isEmpty()) return
    Column(modifier.widthIn(max = 560.dp), Arrangement.spacedBy(8.dp), if (align == TextAlign.Center) Alignment.CenterHorizontally else Alignment.Start) {
        if (told.isNotEmpty()) Facts(told, align = align)
        for (note in notes) Remark(note, align = align)
    }
}

/** The day with the most reading of a book, and the way to it. */
@Composable
internal fun BestDay(book: BookReport, today: Int, show: (Int) -> Unit) {
    // The best of one or two days is not a record worth naming.
    val best = book.bestDay?.takeIf { book.activeDays > 2u } ?: return
    Link("Больше всего ${dayMonth(best.date.toInt(), today)}, ${duration(best.seconds)}") { show(best.date.toInt()) }
}

/** "Читаете с 15 декабря, прочитано *45 753 слова*": the time and the speed stand above it already, see [bookFacts]. The numbers are between asterisks. */
internal fun bookStory(book: BookReport, today: Int): String {
    if (book.seconds < 60) return ""
    val words = "*${words(book.words.toLong())}*"
    val first = book.firstDay?.toInt()
    val last = book.lastDay?.toInt()
    // With reading from before the days were counted nobody knows when it began, and in one day there is no "from" and "to".
    if (book.undatedSeconds >= 60 || first == null || last == null || first == last) return "Всего $words"
    if (!book.finished) return "Читаете с${NBSP}${dayMonth(first, today)}, прочитано $words"
    return "Прочитана за *${days(daysBetween(first, last) + 1)}*, с${NBSP}${dayMonth(first, today)} по${NBSP}${dayMonth(last, today)}, всего $words"
}

/** What the numbers do not say by themselves: what is missing in them, and why. `mapped`: the text of the book is here, and with it its chapters. */
internal fun bookNotes(book: BookReport, length: Long, mapped: Boolean): List<String> = buildList {
    val dated = book.activeDays > 0u
    if (book.undatedSeconds >= 60) add(
        when {
            dated -> "Ещё до${NBSP}учёта по${NBSP}дням вы${NBSP}читали её ${duration(book.undatedSeconds)}, на${NBSP}графиках этого времени нет."
            book.finished -> "Дни тогда ещё не${NBSP}считались, поэтому графиков нет."
            else -> "Дни тогда ещё не${NBSP}считались. Графики появятся, когда вы продолжите."
        }
    )
    // Far fewer words were counted than lie before the place in the book.
    if (length > 0 && book.seconds >= 60 && book.words.toDouble() / length < book.percent - 0.12) {
        val before = if (book.finished) "В${NBSP}книге" else "До вашего места"
        add("$before ${words((length * book.percent.toDouble()).toLong())}, остальные прочитаны не в${NBSP}Orbit или пролистаны.")
    }
    // The place came from Moon+ Reader or from the contents, nobody measured the time.
    if (book.seconds < 60 && book.percent > 0f) add("Сколько времени ушло на${NBSP}эту книгу, здесь не записано.")
    if (length == 0L && !mapped) add("Текста книги на${NBSP}этом устройстве нет, поэтому карты глав и${NBSP}прогноза здесь не будет.")
}
