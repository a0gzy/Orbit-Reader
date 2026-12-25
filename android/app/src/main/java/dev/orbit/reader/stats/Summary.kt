package dev.orbit.reader.stats

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.say.sentence
import dev.orbit.reader.say.t

// The period in figures and in words. The dial and the ring hold the largest number themselves, over columns and over
// the pile it stands here.

/** The book that is lit, with what was read of it in this period. */
internal fun litBook(state: StatsState, answer: Answer): ReportBook? = state.lit?.let { id -> answer.report.books.firstOrNull { it.id == id } }

/**
 * The time of the period, large, and against the one before. While a book is lit, both tell about the book, in its
 * light: whatever is chosen on a page, the largest figures are about it.
 */
@Composable
internal fun Summary(state: StatsState, overview: Overview, answer: Answer, size: Int) {
    val report = answer.report
    val book = litBook(state, answer)
    val color = if (book == null || LocalInks.current.eink) LocalInks.current.large else LocalBookInks.current.of(book.id).glow
    Column(Modifier.fillMaxWidth()) {
        Headline(state) {
            if (state.byWords) BigWords((book?.words ?: report.words).toLong(), size, color)
            else BigTime(book?.seconds ?: report.seconds, size, color)
        }
        LitLine(book, state) { Facts(againstText(state, overview, answer) ?: amountText(state, answer, null)) }
    }
}

/** The largest figures of the page, and at the end of their line the switch to words, for it changes them and all that is below. */
@Composable
private fun Headline(state: StatsState, figures: @Composable () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { figures() }
        Spacer(Modifier.width(12.dp))
        UnitSwitch(state.byWords, show = state::showWords)
    }
}

/** Everything ever read, over the pile of it. The pile tells the time of a book itself, so nothing changes here when one is lit. */
@Composable
internal fun Total(state: StatsState, overview: Overview, size: Int) {
    val all = overview.all
    val words = all.words.toLong()
    Column(Modifier.fillMaxWidth()) {
        Headline(state) { if (state.byWords) BigWords(words, size) else BigTime(all.seconds, size) }
        val shelf = if (overview.begun > 0) shelfText(overview.begun, overview.finished) else null
        Facts(listOf(otherText(state.byWords, all.seconds, words, toldSpeed(all.seconds, all.wordsPerMinute)), shelf).joinTold())
    }
}

/** What the figure and the large number leave unsaid, about the lit book too. */
@Composable
internal fun Details(state: StatsState, overview: Overview, answer: Answer, align: TextAlign = TextAlign.Start) {
    val report = answer.report
    val span = answer.span
    val book = litBook(state, answer)
    val (first, _) = boundsOf(span, answer.date)
    val against = againstText(state, overview, answer).takeIf { book == null }
    val inFigure = span == Span.Day || span == Span.Year
    // Nobody knows about the days before the counting began: they are not days without reading.
    val unknown = daysBetween(first, overview.since).coerceAtLeast(0)
    val days = maxOf(report.days.toInt() - unknown, report.activeDays.toInt())
    val active = if (span == Span.Day) "" else remember(answer, book, days) {
        if (book == null) activeText(report.activeDays.toInt(), days, report.seconds) else activeText(daysOf(book.id, answer), days, book.seconds)
    }
    Column(Modifier.fillMaxWidth()) {
        if (inFigure && against != null) Facts(against, Modifier.fillMaxWidth(), align = align)
        // The ring counts the words itself.
        val told = listOf(amountText(state, answer, book).takeIf { if (inFigure) span == Span.Day else against != null || book != null }, active).joinTold()
        if (told.isNotEmpty()) Facts(told, Modifier.fillMaxWidth(), align = align)
        if (first < overview.knownSince) {
            Spacer(Modifier.height(4.dp))
            Remark(t("app.stats.counted.since", "date" to dayMonth(overview.since, overview.today)), Modifier.fillMaxWidth(), align)
        }
    }
}

/**
 * Words that give their place to the lit book and the cross that puts it out; the page below does not move. They stand at the top of it, close
 * under the figures they explain. A figure that has the name of the book in its middle needs only the way back under it.
 */
@Composable
internal fun LitLine(book: ReportBook?, state: StatsState, named: Boolean = false, words: @Composable () -> Unit) {
    val density = LocalDensity.current
    var high by remember { mutableIntStateOf(0) }
    // Never lower than what may come to stand here, or than the words that stood here.
    val least = maxOf(if (named) 48.dp else 40.dp, if (book == null) 0.dp else with(density) { high.toDp() })
    Box(Modifier.heightIn(min = least), contentAlignment = if (named) Alignment.Center else Alignment.TopStart) {
        when {
            book == null -> Box(Modifier.onSizeChanged { high = it.height }) { words() }
            named -> AllBooks { state.light(null) }
            else -> LitBook(book, { state.light(null) })
        }
    }
}

/** On how many days of the period this book was read. */
private fun daysOf(id: String, answer: Answer): Int {
    val report = answer.report
    // The bars of a year are months.
    if (answer.span == Span.Year) return answer.year?.days?.get(id).orEmpty().count { it.seconds >= 60 }
    val index = report.books.indexOfFirst { it.id == id }
    return report.bars.count { (it.books.getOrNull(index) ?: 0.0) >= 60 }
}

/** Whether every day of the period before was counted: against another one could only say, wrongly, that little or nothing was read. */
private fun knownBefore(overview: Overview, answer: Answer): Boolean =
    boundsOf(answer.span, shift(answer.span, answer.date, -1)).first >= overview.knownSince

/** The week before, which stands pale behind the columns; null when there is nothing to compare with. */
internal fun weekBefore(overview: Overview, answer: Answer): ReadingReport? =
    answer.before?.takeIf { it.seconds >= 60 && knownBefore(overview, answer) }

/** Against the period before; null when there was none, or when nobody knows about it. */
private fun againstText(state: StatsState, overview: Overview, answer: Answer): String? {
    val report = answer.report
    val span = answer.span
    if (span == Span.All || !knownBefore(overview, answer)) return null
    val current = isCurrent(span, answer.date, overview.today)
    if (span == Span.Day && report.previousSeconds < 60) return null
    val told = if (state.byWords) comparison(span, current, report.words.toLong(), report.previousWords.toLong(), report.hasEarlier)
    else comparison(span, current, report.seconds, report.previousSeconds, report.hasEarlier)
    return told?.let(::sentence)
}

/** Time while the figures show words, words while they show time; of one book, if it is named. */
private fun amountText(state: StatsState, answer: Answer, book: ReportBook?): String {
    val seconds = book?.seconds ?: answer.report.seconds
    val words = (book?.words ?: answer.report.words).toLong()
    return otherText(state.byWords, seconds, words, toldSpeed(seconds, if (book == null) answer.report.wordsPerMinute else speedOf(seconds, words)))
}

private fun List<String?>.joinTold(): String = filterNotNull().filter { it.isNotEmpty() }.sentences()

/** A period without reading: why, and where to go from here. */
@Composable
internal fun NothingRead(state: StatsState, overview: Overview, answer: Answer) {
    val span = answer.span
    val (first, last) = boundsOf(span, answer.date)
    val current = isCurrent(span, answer.date, overview.today)
    val since = dayMonth(overview.since, overview.today)
    val unknown = last < overview.knownSince
    // Under a figure the words stand in the middle, as it does.
    val middle = span == Span.Day || span == Span.Year
    val align = if (middle) TextAlign.Center else TextAlign.Start
    Column(Modifier.fillMaxWidth(), horizontalAlignment = if (middle) Alignment.CenterHorizontally else Alignment.Start) {
        // The figure says it already, where there is one.
        if (!middle) {
            Text(if (unknown) t("app.stats.empty.uncounted") else if (current) t("app.stats.empty.now") else t("app.stats.empty"), style = figureStyle(34))
            Spacer(Modifier.height(4.dp))
        }
        // Of a past period the heading, or the figure, has said all there is to say.
        when {
            unknown -> Remark(t("app.stats.empty.uncounted.how", "date" to since, "span" to t("ui.span.all")), align = align)
            current -> Facts(
                when {
                    span == Span.Day -> t("app.stats.empty.day.how")
                    // The columns below are those of the week before.
                    weekBefore(overview, answer) != null -> t("app.stats.empty.week.how", "column" to COLUMN_SIGN)
                    else -> t("app.stats.empty.how")
                },
                align = align
            )
        }
        // Nothing here is no reason to stop.
        val near = remember(overview, first, unknown) { if (unknown) overview.since else overview.lastRead(first) }
        val to = if (unknown) span else Span.Day
        if (near != null) Link(if (unknown) t("app.stats.empty.first.button") else t("app.stats.empty.last.button", "date" to dayMonth(near, overview.today))) {
            state.enter(to, anchor(to, near, overview.today))
        }
    }
}
