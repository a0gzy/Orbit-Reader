package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.library.Bow
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.list
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.pieces
import dev.orbit.reader.stats.scrubPieces

// The last two weeks beside a goal: every day a column that stands on the horizon as the books do in the library, and over them the goal as a line
// that runs along the ground. The columns stand in the page, their names on the ground, the day a finger asked about is told in large figures.

/** What a finger asked about; -1 for nothing. */
@Stable
internal class Fortnight {
    var asked by mutableIntStateOf(-1)

    /** A second press on the same day asks no more. */
    fun ask(index: Int, tapped: Boolean) {
        asked = if (tapped && index == asked) -1 else index
    }
}

/** Where the columns stand, in dp: the left edge of the first one, from one to the next, and how wide they are. */
@Immutable
internal data class Columns(val from: Float, val step: Float, val wide: Float, val count: Int) {
    fun left(at: Int): Float = from + at * step
    val end: Float get() = left(count - 1) + wide

    /** The day under a finger, -1 beside them. */
    fun at(x: Float): Int = ((x - from) / step).let { if (it < 0f || it >= count) -1 else it.toInt() }
}

internal fun columnsOf(from: Float, room: Float, count: Int): Columns {
    val gap = (room / count * 0.17f).coerceIn(4f, 9f)
    val step = ((room + gap) / count).coerceAtMost(68f)
    return Columns(from, step, step - gap, count)
}

/** So flat an edge is a parabola as well as a circle; without a rise it is a straight floor. */
private fun Bow.edge(x: Float): Float = ((x - (left + right) / 2) / ((right - left) / 2)).let { low - rise * (1f - it * it) }

/** Minutes a column has at most: a day of five hours must not press the others flat, and the line of the goal stays in sight. */
internal fun mostOf(days: List<Float>, goal: Float): Float = maxOf((days.maxOrNull() ?: 0f).coerceIn(60f, 150f), goal * 1.12f)

/**
 * The columns. The foot of this place is the lowest point of the edge of the ground (`bow`), the first column stands at `from` there and `side` from the
 * left here; `high` is the sky they may take.
 */
@Composable
internal fun Skyline(days: List<Float>, goal: Int, state: Fortnight, bow: Bow, from: Dp, side: Dp, wide: Dp, high: Dp, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val line = remember { Animatable(goal.toFloat()) }
    LaunchedEffect(goal) { if (look.still) line.snapTo(goal.toFloat()) else line.animateTo(goal.toFloat(), answering()) }
    // They come up out of the ground one after the other.
    val up = remember { Animatable(if (look.still) 1f else 0f) }
    LaunchedEffect(Unit) { if (up.value < 1f) up.animateTo(1f, tween(760, 60)) }
    val place = remember(wide, side, days.size) { columnsOf(side.value, wide.value, days.size) }
    val path = remember { Path() }
    // Between the coordinates of the ground and those of this place.
    val shift = from.value - side.value
    Spacer(
        modifier
            .fillMaxWidth()
            .height(high + bow.rise.dp)
            .scrubPieces(state.asked, { touch -> place.at(touch.x / density) }, state::ask)
            .semantics {
                contentDescription = daysTold(days, goal).let { (large, small) -> t("app.settings.goal.days.spoken", "large" to large, "small" to small) }
                pieces(days.size, if (state.asked in days.indices) state.asked else days.lastIndex) { state.ask(it, false) }
            }
            .drawBehind {
                val c = look.now
                val dp = 1.dp.toPx()
                val floor = size.height - bow.low * dp
                val most = mostOf(days, line.value)
                fun foot(x: Float) = floor + bow.edge(x + shift) * dp
                val tall = high.toPx() - 6 * dp
                for ((index, minutes) in days.withIndex()) {
                    val x = place.left(index)
                    val today = index == days.lastIndex
                    val reached = goal > 0 && minutes >= goal
                    val mine = index == state.asked
                    val ground = foot(x + place.wide / 2)
                    // It goes on behind the edge of the ground, which falls to both sides.
                    val deep = if (bow.rise > 0f) 5 * dp else 0f
                    val part = Out.transform(((up.value * (1f + 0.045f * days.size) - 0.045f * index)).coerceIn(0f, 1f))
                    val long = (minutes / most).coerceIn(0f, 1f) * tall * part
                    if (long < 2.5f * dp) {
                        // Nothing was read: only its place is marked.
                        val y = ground - 5 * dp
                        drawLine(c.faint(if (mine) 0.9f else 0.4f), Offset((x + place.wide * 0.3f) * dp, y), Offset((x + place.wide * 0.7f) * dp, y), 2 * dp, StrokeCap.Round)
                        continue
                    }
                    val at = Offset(x * dp, ground - long)
                    val box = Size(place.wide * dp, long + deep)
                    val round = CornerRadius(3 * dp)
                    if (c.eink) {
                        drawRoundRect(if (reached) c.text else c.room, at, box, round)
                        drawRoundRect(c.text, at + Offset(dp / 2, dp / 2), Size(box.width - dp, box.height), round, style = Stroke(if (mine) 3 * dp else dp))
                        continue
                    }
                    val colour = when {
                        !reached -> if (c.dark) mix(c.rest(0), c.quiet, if (today) 0.4f else 0.22f) else c.rest(0)
                        today -> c.lamp
                        else -> if (c.dark) c.readLast else c.readFirst
                    }.let { if (mine) mix(it, c.title, 0.45f) else it }
                    // Towards the ground it gets darker, as everything that stands there; not so today, that is a lamp.
                    val foot = if (today && reached) mix(colour, c.core, 0.35f) else mix(colour, c.landTop, if (!c.dark) 0.18f else if (reached) 0.45f else 0.25f)
                    drawRoundRect(Brush.verticalGradient(listOf(colour, foot), ground - tall, ground), at, box, round)
                }
                if (line.value > 0f) {
                    val over = (line.value / most).coerceIn(0f, 1f) * tall
                    path.rewind()
                    val (a, b) = place.from - 5f to place.end + 5f
                    for (step in 0..32) (a + (b - a) * step / 32f).let { x -> if (step == 0) path.moveTo(x * dp, foot(x) - over) else path.lineTo(x * dp, foot(x) - over) }
                    // On paper that knows only two colours it is cut into the black columns.
                    if (c.eink) drawPath(path, c.room, style = Stroke(5 * dp))
                    drawPath(path, if (c.eink) c.text else c.title.copy(alpha = 0.8f * up.value), style = Stroke(1.5f * dp))
                }
            }
    )
}

/** The names of the days on the ground under their columns. `seen` 0 to 1. */
@Composable
internal fun DayNames(count: Int, weekday: Int, state: Fortnight, bow: Bow, from: Dp, wide: Dp, modifier: Modifier = Modifier, seen: () -> Float = { 1f }) {
    val look = LocalLook.current
    val measurer = rememberTextMeasurer(8)
    val names = remember(measurer) { list("ui.weekdays.short").map { measurer.measure(it, sayLetters(12f)) } }
    val place = remember(wide, from, count) { columnsOf(from.value, wide.value, count) }
    Spacer(modifier.fillMaxSize().drawBehind {
        val c = look.now
        val alpha = seen()
        if (alpha <= 0f) return@drawBehind
        for (index in 0 until count) {
            val name = names[(weekday - (count - 1 - index)).mod(7)]
            val x = place.left(index) + place.wide / 2
            val mine = index == state.asked
            val at = Offset(x.dp.toPx() - name.size.width / 2f, (bow.edge(x) + 7f).dp.toPx())
            drawText(name, (if (index == count - 1 || mine) c.text else c.quiet).copy(alpha = alpha), at)
            if (!mine) continue
            val under = at.y + name.size.height + 1.dp.toPx()
            drawLine(if (c.eink) c.text else c.lamp.copy(alpha = alpha), Offset(at.x, under), Offset(at.x + name.size.width, under), 2.dp.toPx())
        }
    })
}

/** On a phone that lies there is no ground: the same on a straight floor with the names under it. */
@Composable
internal fun FlatDays(days: List<Float>, goal: Int, weekday: Int, state: Fortnight, wide: Dp, high: Dp) = Box(Modifier.fillMaxWidth().height(high + 24.dp)) {
    val floor = remember(wide) { Bow(0f, wide.value, 0f, 0f) }
    Skyline(days, goal, state, floor, 0.dp, 0.dp, wide, high)
    DayNames(days.size, weekday, state, floor.copy(low = high.value), 0.dp, wide)
}

/** What the days say about the goal, or what was read on the one that was asked about: a large figure and a quiet line. Their place is kept until the days are known. */
@Composable
internal fun DayWords(opened: Opened, goal: Int, state: Fortnight, side: Alignment.Horizontal, modifier: Modifier = Modifier) {
    val days = opened.days
    val asked = state.asked
    val (large, about) = when {
        days == null -> " " to " "
        asked in days.indices -> dayTold(opened.today.minusDays((days.lastIndex - asked).toLong()), days[asked])
        else -> daysTold(days, goal)
    }
    Column(modifier.fillMaxWidth(), horizontalAlignment = side) {
        val align = if (side == Alignment.Start) TextAlign.Start else TextAlign.Center
        Words(large, figureLetters(38f), align = align, maxLines = 1) { title }
        Words(about, sayLetters(15f, FontWeight.Medium), Modifier.padding(top = 3.dp), align = align) { quiet }
    }
}
