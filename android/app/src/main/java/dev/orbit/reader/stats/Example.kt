package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.say.t

// The invented year of reading: the core makes it when a query says `sample`. It is shown on every
// page of the statistics like real reading, so a band over all of them says that it is not.

/**
 * Stands over every page of the example. Its edge is striped like a barrier tape: nothing else in
 * the app looks like that, and the stripes hold on e-ink too. `modifier` keeps the words out of
 * the bars of the system, the ground goes under them.
 */
@Composable
internal fun ExampleBand(leave: () -> Unit, modifier: Modifier = Modifier) {
    val inks = LocalInks.current
    val ground = inks.night.shelf
    val stripe = if (inks.eink) inks.text else inks.main.color
    Column(Modifier.fillMaxWidth().background(ground).semantics { liveRegion = LiveRegionMode.Polite }) {
        BoxWithConstraints(modifier.fillMaxWidth()) {
            Row(Modifier.padding(horizontal = sideOf(roomFor(maxWidth))), verticalAlignment = Alignment.CenterVertically) {
                Text(t("app.stats.example.band"), Modifier.weight(1f).padding(end = 8.dp), style = MaterialTheme.typography.titleSmall, color = inks.text)
                Box(
                    Modifier
                        .clip(RoundedCornerShape(TOUCH_ROUND))
                        .clickable(role = Role.Button, onClick = leave)
                        .heightIn(min = 48.dp)
                        .padding(start = 10.dp),
                    contentAlignment = Alignment.Center
                ) { Text(t("app.stats.example.leave.button"), style = MaterialTheme.typography.labelLarge, color = inks.link) }
            }
        }
        Canvas(Modifier.fillMaxWidth().height(4.dp)) { tape(stripe) }
    }
}

private fun DrawScope.tape(color: Color) = clipRect {
    val wide = 6.dp.toPx()
    var x = -size.height
    while (x < size.width + size.height) {
        drawLine(color, Offset(x, size.height + wide), Offset(x + size.height + wide * 2, -wide), wide)
        x += wide * 2.6f
    }
}

/** One day of the small ring: how bright, and in the colour of which book. */
@Immutable
internal class RingDay(val week: Int, val row: Int, val level: Int, val book: String?)

/** The year as a ring for a small picture. */
internal fun ringDays(year: ReadingReport, books: YearBooks?): List<RingDay> {
    val first = year.byDay.firstOrNull()?.date?.toInt() ?: return emptyList()
    val offset = weekday(first)
    val scale = ringScale(year.byDay.map { it.seconds })
    return year.byDay.mapIndexed { index, day ->
        RingDay((index + offset) / 7, (index + offset) % 7, heatLevel(day.seconds, scale), books?.top?.get(day.date.toInt()))
    }
}

/** A year of reading as a small ring of colours, the picture that invites into the example. */
@Composable
internal fun SmallRing(days: List<RingDay>?, inks: BookInks, size: Dp, modifier: Modifier = Modifier) {
    val base = LocalInks.current
    val shown = remember(days) { Animatable(if (base.eink) 1f else 0f) }
    LaunchedEffect(days) { if (days != null) shown.animateTo(1f, arriving()) }
    // A layer of its own: hundreds of small arcs are drawn once and not again for every step of the scroll.
    Canvas(modifier.size(size).graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)) {
        val outer = this.size.width / 2
        val inner = outer * 0.52f
        val thick = (outer - inner) / 7
        val sweep = 360f / 53
        if (days == null) return@Canvas
        for (day in days) {
            val radius = inner + thick * (day.row + 0.5f)
            val from = -90f + day.week * sweep
            val part = shown.value * (days.size + 60) - (day.week * 7 + day.row)
            if (part <= 0) continue
            val color = when {
                base.eink -> base.text
                day.level == 0 -> base.heat[0]
                else -> inks.of(day.book).bar
            }
            val alpha = if (base.eink) (if (day.level == 0) 0.12f else 0.25f * day.level) else if (day.level == 0) 1f else 0.25f + 0.1875f * day.level
            drawArc(
                color, from + 0.6f, sweep - 1.2f, false, Offset(center.x - radius, center.y - radius), Size(radius * 2, radius * 2),
                alpha = alpha * (part / 60f).coerceAtMost(1f), style = Stroke(thick * 0.78f)
            )
        }
    }
}

/** The invented year with the colours of its books. */
@Immutable
internal class Invitation(val days: List<RingDay>, val hues: Map<String, HueChoice>)

/** Asks for the invented year once, and only where the invitation is shown. */
@Composable
private fun invitation(library: OrbitLibrary, state: StatsState, today: Int): Invitation? {
    val tints = LocalTints.current
    LaunchedEffect(library, today) {
        if (state.invitation != null) return@LaunchedEffect
        val year = loadAnswer(library, Span.Year, today, today, true)
        // When it is told about the reader's own books, they keep their colours.
        state.invitation = Invitation(ringDays(year.report, year.year), hueBooks(tints, booksToColour(year.report, emptyList())))
    }
    return state.invitation
}

/** The way into the example: what the page will look like after a year, as a small ring, and a link. */
@Composable
internal fun ExampleOffer(library: OrbitLibrary, state: StatsState, today: Int, modifier: Modifier = Modifier) {
    val year = invitation(library, state, today)
    val show = { state.showExample(true) }
    val ring: @Composable () -> Unit = { SmallRing(year?.days, rememberBookInks(year?.hues.orEmpty()), 112.dp, Modifier.leads(show)) }
    val words: @Composable () -> Unit = {
        Text(t("app.stats.example.offer"), style = headingStyle())
        // Not a second button: the page has one already, and that is for the book.
        Link(t("app.stats.example.show.button"), open = show)
    }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        // In a narrow window with large letters there is no room beside the ring.
        if (maxWidth / LocalDensity.current.fontScale < 200.dp) Column {
            ring()
            Spacer(Modifier.height(12.dp))
            words()
        } else Row(verticalAlignment = Alignment.CenterVertically) {
            ring()
            Spacer(Modifier.width(20.dp))
            Column(Modifier.weight(1f)) { words() }
        }
    }
}

/** The same ring as the main picture of a page on which nothing else can stand yet. */
@Composable
internal fun ExamplePicture(library: OrbitLibrary, state: StatsState, today: Int, size: Dp) {
    val year = invitation(library, state, today)
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        SmallRing(year?.days, rememberBookInks(year?.hues.orEmpty()), size, Modifier.leads { state.showExample(true) })
    }
}

/** A finger may press the picture too; a screen reader has the button beside it. */
private fun Modifier.leads(to: () -> Unit): Modifier = clearAndSetSemantics { }.clip(CircleShape).clickable(onClick = to)
