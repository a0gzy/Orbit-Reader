package dev.orbit.reader.stats

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.say.t

// The first lines of the page: where one is, the neighbour periods, and the switch to the others.

@Composable
internal fun Header(state: StatsState, overview: Overview?, today: Int, space: Space, back: () -> Unit) {
    if (overview?.dated != true) {
        TopLine(t("ui.nav.stats"), back) {
            if (overview != null && !state.sample) Link(t("app.stats.example.button"), Modifier.padding(start = 12.dp)) { state.showExample(true) }
        }
        return
    }
    val date = if (state.date == 0) today else state.date
    val name = periodName(state.span, date, today)
    val move = rememberMove(state, today)
    val title: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier.padding(start = 6.dp)) {
            PageTitle(name.title)
            val detail = if (state.span == Span.All) t("app.stats.title.all.under", "date" to dayMonth(overview.since, today)) else name.detail
            if (detail.isNotEmpty()) {
                Text(detail, style = MaterialTheme.typography.bodySmall, color = LocalInks.current.quiet, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
    }
    val steps: @Composable () -> Unit = {
        if (state.span != Span.All) {
            Step(-1, t("app.stats.earlier.spoken"), action = move(-1))
            Step(1, t("app.stats.later.spoken"), action = move(1))
        }
    }
    if (space.wide) {
        Row(Modifier.fillMaxWidth().heightIn(min = PAGE_HEAD), verticalAlignment = Alignment.CenterVertically) {
            BackButton(back)
            title(Modifier.weight(1f))
            // Beside the switch and not after the name: they stay under the finger while the names change.
            steps()
            Spacer(Modifier.width(12.dp))
            SpanSwitch(state, today)
        }
        return
    }
    Row(Modifier.fillMaxWidth().padding(top = 2.dp).heightIn(min = 62.dp), verticalAlignment = Alignment.CenterVertically) {
        BackButton(back)
        title(Modifier.weight(1f))
        Row(Modifier.offset(x = 13.dp)) { steps() }
    }
    // The switch grows into the room there is, up to the edge of a small phone.
    val phone = space.room == Room.Phone
    SpanSwitch(state, today, if (!phone) 20.dp else if (space.width >= 385.dp) 14.dp else 10.dp, short = phone, side = if (phone) space.side else 0.dp)
}

/** `side`: the margin of the page, over which a switch with large letters runs out to the edge of the screen. */
@Composable
private fun SpanSwitch(state: StatsState, today: Int, pad: Dp = 17.dp, short: Boolean = false, side: Dp = 0.dp) {
    // "Today" would be a lie over the hours of another day.
    val day = if (state.span == Span.Day && state.date != 0 && state.date != today) t("ui.span.this.day") else t("ui.span.day")
    val scroll = rememberScrollState()
    // Large letters do not fit side by side: the chosen period is brought into sight.
    LaunchedEffect(state.span, scroll.maxValue) {
        if (scroll.maxValue in 1..<Int.MAX_VALUE) scroll.scrollTo(scroll.maxValue * state.span.ordinal / Span.entries.lastIndex)
    }
    Choices(
        listOf(day, t("ui.span.week"), t("ui.span.month"), t("ui.span.year"), if (short) t("app.stats.span.all.short") else t("ui.span.all")),
        state.span.ordinal,
        // What scrolls is cut at its edge, and half of the outline would be missing there on e-ink.
        (if (side > 0.dp) Modifier.bleed(side) else Modifier).horizontalScroll(scroll).padding(horizontal = maxOf(side, 1.dp)),
        pad = pad,
    ) { index ->
        val span = Span.entries[index]
        // The second tap on the chosen span leads back to now, "today" always does.
        val date = if (span == Span.Day || span == state.span) 0 else counted(span, state.date, state.overview?.since ?: 0, today)
        if (span != state.span || date != state.date) state.choose(span, date)
    }
}

/**
 * A year opens in its first month and a month in its first week. When days were
 * not counted yet there, the period in which the counting began is shown instead.
 */
private fun counted(span: Span, date: Int, since: Int, today: Int): Int =
    if (date != 0 && since != 0 && boundsOf(span, date).second < since) anchor(span, since, today) else date

/** The step to a neighbour period, or null when there is nothing in that direction. */
@Composable
internal fun rememberMove(state: StatsState, today: Int): (Int) -> (() -> Unit)? {
    val date = if (state.date == 0) today else state.date
    // Known from the first day ever counted, so the arrows do not wait for the report.
    val first = state.overview?.since ?: today
    return { direction ->
        val possible = when {
            state.span == Span.All -> false
            direction < 0 -> boundsOf(state.span, date).first > first
            // Up to now, even if nothing was read since: one came from there.
            else -> !isCurrent(state.span, date, today)
        }
        if (!possible) null
        else {
            { state.turn(anchor(state.span, shift(state.span, date, direction), today)) }
        }
    }
}
