package dev.orbit.reader.stats

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.say.t

/** With fewer days of reading in a year its ring says nothing that the columns do not say. */
private const val RING_DAYS = 7

/** As large as the ring of a phone: beside a month it is a map, not the picture itself. */
private val RING_SIDE = 372.dp

/**
 * The ring of the year beside a week or a month: where this period lies in it, and the way to every other one. It is the ring of the page of
 * the year, only smaller, and it can do the same: a day under the finger tells about itself in the middle, a name of a month leads there. Its
 * day is its own; the columns have another one.
 */
@Composable
internal fun YearBeside(
    library: OrbitLibrary, state: StatsState, overview: Overview, answer: Answer, openDay: (Int) -> Unit, openMonth: (Int) -> Unit, openYear: (Int) -> Unit,
) {
    val number = answer.date / 10000
    if (overview.counted < RING_DAYS) return
    val loaded by produceState(state.yearOf(number), number, overview, answer.sample) {
        value = state.yearOf(number) ?: loadAnswer(library, Span.Year, number * 10000 + 101, overview.today, answer.sample).also { state.keepYear(number, it) }
    }
    val year = loaded?.takeIf { it.date / 10000 == number && it.sample == answer.sample }
    if (year != null && year.report.activeDays.toInt() < RING_DAYS) return
    var day by rememberSaveable(number) { mutableStateOf<Int?>(null) }
    Section(t("app.charts.year", "year" to number), aside = { Link(t("app.charts.year.whole.button")) { openYear(number) } }) {
        // The place is kept until the year is there, so that nothing below it jumps.
        Box(Modifier.fillMaxWidth().heightIn(min = RING_SIDE), contentAlignment = Alignment.TopCenter) {
            if (year != null) YearRing(
                year.report, overview.since, overview.today, state.lit, state.lit?.let { year.year?.days?.get(it).orEmpty() }, state.byWords, day, { day = it }, openDay, openMonth,
                Modifier.widthIn(max = RING_SIDE), dayBooks = remember(year) { year.year?.let { books -> year.report.byDay.map { books.top[it.date.toInt()] } } },
                mark = answer.report.to.toInt()
            )
        }
    }
}
