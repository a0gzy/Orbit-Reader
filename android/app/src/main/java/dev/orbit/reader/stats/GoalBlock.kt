package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ReadingStreak
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.Signs
import dev.orbit.reader.say.pick
import dev.orbit.reader.say.t
import kotlin.math.ceil

private val GOALS = listOf(15, 30, 45, 60, 90, 120, 0)

/**
 * Today against the goal and the days in a row, as one drawing: the seven days of this week are
 * beads, and days with reading that follow each other hang on one thread. A thread that comes in
 * from the left began before Monday. A bead closes with the goal; a tap on it opens the day.
 */
@Composable
internal fun GoalBlock(
    goal: Int, streak: ReadingStreak, today: Int,
    /** Null where the goal is only told. */
    setGoal: ((Int) -> Unit)?, openDay: (Int) -> Unit, modifier: Modifier = Modifier,
    /** Only totals are known so far; the row of days begins now, and that is said here once. */
    uncounted: Boolean = false,
    /** The days of the week as beads; not under the week, whose columns say the same. */
    beads: Boolean = true,
) {
    val current = streak.current.toInt()
    Column(modifier.fillMaxWidth()) {
        val row: @Composable (Modifier) -> Unit = { room ->
            Column(room) {
                Text(
                    if (uncounted) t("app.stats.row.uncounted") else streakTitle(current, streak.todaySeconds >= 60),
                    Modifier.semantics { heading() }, style = headingStyle()
                )
                Text(
                    if (uncounted) t("app.stats.row.uncounted.how") else streakText(current, streak.best.toInt(), streak.todaySeconds >= 60),
                    style = MaterialTheme.typography.bodySmall, color = LocalInks.current.quiet
                )
            }
        }
        // With large letters the goal goes under the row of days instead of squeezing it.
        if (LocalDensity.current.fontScale > 1.3f) {
            row(Modifier)
            if (setGoal != null) GoalMenu(goal, setGoal)
        } else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            row(Modifier.weight(1f))
            if (setGoal != null) GoalMenu(goal, setGoal)
        }
        if (beads) {
            Spacer(Modifier.height(10.dp))
            Beads(goal, streak, today, openDay)
            Spacer(Modifier.height(2.dp))
        }
        Spacer(Modifier.height(6.dp))
        Facts(todayText(streak.todaySeconds, goal))
    }
}

/** "Сегодня *21 мин*, до цели *9 мин*". */
internal fun todayText(seconds: Double, goal: Int): String {
    val left = goal * 60 - seconds
    val time = duration(seconds)
    return when {
        goal <= 0 -> t("app.stats.today", "time" to time)
        left <= 0 -> t("app.stats.today.done", "time" to time)
        left < 60 -> t("app.stats.today.nearly", "time" to time)
        // Rounded up: with "12 minutes left" the goal is really reached after 12.
        else -> t("app.stats.today.left", "time" to time, "left" to duration(ceil(left / 60) * 60))
    }
}

/** The goals to choose from; one that was set elsewhere, 40 minutes for example, stays in the list. */
internal fun goalsWith(goal: Int): List<Int> = if (goal in GOALS) GOALS else (GOALS.dropLast(1) + goal).sorted() + 0

@Composable
private fun GoalMenu(goal: Int, setGoal: (Int) -> Unit) {
    var choosing by remember { mutableStateOf(false) }
    // Where the words stand: the menu opens beside them.
    val place = remember { arrayOf(Rect.Zero) }
    val color = LocalInks.current.link
    Row(
        Modifier
            .onGloballyPositioned { place[0] = it.boundsInRoot() }
            .clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(role = Role.DropdownList) { choosing = true }
            .heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            if (goal > 0) t("app.stats.goal.button", "time" to duration(goal * 60.0)) else t("app.stats.goal.set.button"),
            style = MaterialTheme.typography.labelLarge, color = color
        )
        Chevron(color, Modifier.padding(start = 1.dp), 20.dp, Signs.DOWN)
    }
    if (choosing) Menu(place[0], { choosing = false }, goalsWith(goal).map { minutes ->
        Line(if (minutes == 0) t("app.stats.goal.none") else duration(minutes * 60.0), on = minutes == goal, apart = minutes == 0) { setGoal(minutes) }
    })
}

@Composable
private fun Beads(goal: Int, streak: ReadingStreak, today: Int, openDay: (Int) -> Unit) {
    val inks = LocalInks.current
    val monday = boundsOf(Span.Week, today).first
    val read = remember(streak, monday) {
        val known = streak.days.associate { it.date.toInt() to it.seconds }
        // One more in front: does the thread come from last week?
        DoubleArray(8) { known[addDays(monday, it - 1)] ?: 0.0 }
    }
    val now = daysBetween(monday, today)
    // Without a goal a bead closes with the first minute, as the row of days counts it.
    val whole = if (goal > 0) goal * 60.0 else 60.0
    val grown = remember { Animatable(if (inks.eink) 1f else 0f) }
    LaunchedEffect(Unit) { grown.animateTo(1f, arriving()) }
    val check = remember { Path() }
    Box(Modifier.fillMaxWidth()) {
        Canvas(Modifier.matchParentSize()) {
            val slot = size.width / 7
            val middle = BEAD_TOP.toPx()
            val thread = 3.5.dp.toPx()
            for (day in 0..7) {
                // From the day before to this one; the first piece comes in from the edge.
                if (day == 0 || read[day] < 60 || read[day - 1] < 60 || day - 1 > now) continue
                val to = slot * (day - 0.5f)
                val from = if (day == 1) 0f else to - slot
                drawLine(inks.main.color.copy(alpha = if (inks.eink) 1f else 0.34f), Offset(from, middle), Offset(from + (to - from) * grown.value, middle), thread)
            }
            for (day in 0..6) bead(Offset(slot * (day + 0.5f), middle), read[day + 1], whole, day - now, grown.value, inks, check)
        }
        Row(Modifier.fillMaxWidth()) {
            for (day in 0..6) {
                val date = addDays(monday, day)
                val seconds = read[day + 1]
                Column(
                    Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(TOUCH_ROUND))
                        .then(
                            if (seconds > 0) Modifier.clickable(onClickLabel = t("app.stats.day.open.button")) { openDay(date) } else Modifier
                        )
                        .semantics(mergeDescendants = true) {
                            val told = if (day > now) t("app.stats.day.coming") else duration(seconds)
                            contentDescription = t("app.stats.day.spoken", "day" to fullDay(date, today), "told" to told)
                        },
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Spacer(Modifier.height(BEAD_TOP * 2))
                    Text(
                        pick("ui.weekdays.short", day), Modifier.padding(bottom = 6.dp),
                        style = MaterialTheme.typography.labelMedium, maxLines = 1, softWrap = false,
                        fontWeight = if (day == now) FontWeight.Bold else FontWeight.SemiBold,
                        color = if (day == now) inks.text else inks.quiet
                    )
                }
            }
        }
    }
}

/** The middle of the beads from the top of the row; twice that is their room. */
private val BEAD_TOP = 25.dp

/** `ahead`: days from today, negative in the past. */
private fun DrawScope.bead(at: Offset, seconds: Double, whole: Double, ahead: Int, grown: Float, inks: Inks, check: Path) {
    val radius = (if (ahead == 0) 16.dp else 13.dp).toPx()
    val line = (if (ahead == 0) 3.dp else 2.6.dp).toPx()
    val night = inks.night
    if (ahead > 0) {
        drawCircle(if (inks.eink) inks.text else night.well, radius, at, style = Stroke((if (inks.eink) 1.dp else 1.6.dp).toPx()))
        return
    }
    if (seconds < 60 && ahead < 0) {
        drawCircle(if (inks.eink) inks.text else inks.quiet.copy(alpha = 0.6f), 2.5.dp.toPx(), at)
        return
    }
    val part = (seconds / whole).toFloat().coerceIn(0f, 1f)
    val lamp = inks.main.color
    // The thread passes behind the bead.
    drawCircle(if (inks.eink) inks.surface else night.shelf, radius + line / 2, at)
    if (part >= 1f) {
        // Today shines like every lamp.
        if (ahead == 0 && !inks.eink) drawCircle(lamp, radius + 7.dp.toPx(), at, alpha = 0.16f)
        drawCircle(lamp, radius * (0.7f + 0.3f * grown), at)
        check.rewind()
        val step = radius * 0.37f
        check.moveTo(at.x - step * 1.05f, at.y + step * 0.08f)
        check.lineTo(at.x - step * 0.28f, at.y + step * 0.85f)
        check.lineTo(at.x + step * 1.13f, at.y - step * 0.8f)
        drawPath(check, if (inks.eink) inks.surface else inks.onMain, style = Stroke(2.4.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
        return
    }
    drawCircle(if (inks.eink) inks.text else night.well, radius, at, style = Stroke(if (inks.eink) 1.dp.toPx() else line))
    if (part > 0f) drawArc(
        lamp, -90f, 360f * part * grown, false, Offset(at.x - radius, at.y - radius), Size(radius * 2, radius * 2),
        style = Stroke(line, cap = StrokeCap.Round)
    )
}
