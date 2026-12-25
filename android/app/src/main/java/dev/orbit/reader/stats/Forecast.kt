package dev.orbit.reader.stats

import androidx.compose.animation.core.animate
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** Minutes a day under the finger, and the day they lead to. */
@Stable
internal class ForecastState(minutesLeft: Int, tempo: Float, chosen: Float) {
    /** Minutes that are left, and the present tempo. */
    var left by mutableIntStateOf(minutesLeft)
        private set
    var start by mutableFloatStateOf(tempo)
        private set
    /** Changes with every move of a finger: read it only while drawing, everything else takes [minutes] and [wait]. */
    var pace by mutableFloatStateOf(if (chosen > 0) chosen else tempo)
        private set
    val minutes: Int by derivedStateOf { pace.roundToInt().coerceAtLeast(1) }
    /** Days until the end. */
    val wait: Int by derivedStateOf { daysToFinish(left, pace) }
    val moved: Boolean by derivedStateOf { abs(pace - start) > 0.01f }
    private var gliding: Job? = null
    private var held = false
    /** What came while a finger was on its way: the days may not grow narrower under it. */
    private var waiting: Pair<Int, Float>? = null

    fun follow(minutes: Float) {
        gliding?.cancel()
        held = true
        pace = minutes
    }

    /** The finger was lifted. */
    fun release() {
        held = false
        waiting?.let { (left, start) -> learn(left, start) }
        waiting = null
    }

    fun glide(scope: CoroutineScope, target: Float, still: Boolean) {
        gliding?.cancel()
        if (still) pace = target
        else gliding = scope.launch { animate(pace, target, animationSpec = changing()) { value, _ -> pace = value } }
    }

    /** News of the same book. Minutes that somebody has chosen stay; those of the present tempo go along with it. */
    fun learn(left: Int, start: Float) {
        if (held) {
            waiting = left to start
            return
        }
        val chosen = moved
        this.left = left
        this.start = start
        if (chosen) return
        gliding?.cancel()
        pace = start
    }
}

/** Bound to the `book` and not to its numbers, see [rememberChapterCursor]. */
@Composable
private fun rememberForecast(left: Int, start: Float, book: String): ForecastState {
    val state = rememberSaveable(
        book, saver = Saver(save = { if (it.moved) it.pace else 0f }, restore = { ForecastState(left, start, it) })
    ) { ForecastState(left, start, 0f) }
    val known = remember(state) { arrayOf(left to start) }
    if (known[0] != left to start) {
        known[0] = left to start
        state.learn(left, start)
    }
    return state
}

/**
 * When the book ends at so many minutes a day. The slider sets the minutes; the days up to the end stand
 * above it, as high as the minutes, so there are fewer of them the higher they are. One can also take the
 * end itself and pull it to a day: then the slider says what that day costs. Needs no counted day.
 */
@Composable
internal fun Forecast(
    /** Minutes of reading that are left. */
    left: Int,
    /** Minutes a day the reader reads now; 0 when nobody knows yet. */
    own: Float,
    /** Whether [own] is about this book, or about all of them. */
    ofBook: Boolean,
    /** The goal of the day in minutes, 0 for none. */
    goal: Int,
    /** Days of this book; the last ones stand before the forecast. */
    days: List<DayTotal>,
    today: Int,
    modifier: Modifier = Modifier,
    /** Whose end it is. */
    book: String = "",
) {
    val tones = rememberTones()
    if (left <= ONE_SITTING) {
        Section(t("app.stats.forecast"), modifier) {
            ForecastWords(t("app.stats.forecast.once"), tones)
            Facts(t("app.stats.forecast.once.left", "time" to duration(left * 60.0)), style = MaterialTheme.typography.bodyLarge)
        }
        return
    }
    val start = if (own >= 1f) own else if (goal > 0) goal.toFloat() else 30f
    val state = rememberForecast(left, start, book)
    // Large letters leave no room for it beside the title.
    val beside = LocalDensity.current.fontScale <= 1.3f
    Column(modifier.fillMaxWidth()) {
        Section(t("app.stats.forecast"), aside = {
            if (beside) Text(t("app.stats.forecast.left", "time" to roughDuration(left)), style = MaterialTheme.typography.bodyMedium, color = tones.quiet, maxLines = 1)
        }) { ForecastAnswer(state, today, tones) }
        Spacer(Modifier.height(8.dp))
        ForecastDays(state, days, today, tones)
        Spacer(Modifier.height(10.dp))
        ForecastSlider(state, own, goal, today, tones)
        Spacer(Modifier.height(6.dp))
        val now = duration(own.roundToInt().coerceAtLeast(1) * 60.0)
        val pace = when {
            own >= 1f && ofBook -> t("app.stats.forecast.now.book", "time" to now)
            own >= 1f -> t("app.stats.forecast.now", "time" to now)
            // Nobody knows the tempo of this reader yet.
            goal > 0 -> t("app.stats.forecast.by.goal")
            else -> t("app.stats.forecast.by.time", "time" to duration(start * 60.0))
        }
        Remark(if (beside) pace else t("app.stats.forecast.left.sentence", "time" to roughDuration(left)) + " " + pace)
    }
}

/** So many minutes are read in one go: a date and a slider would make a fuss about them. */
private const val ONE_SITTING = 20

/** The size of the day on which a book ends. */
private const val LAST_DAY = 80

/** The answer in the largest figures there are; it shrinks before it would be cut, but its line stays as high as it was. */
@Composable
private fun ForecastWords(text: String, tones: BookTones, modifier: Modifier = Modifier) {
    val height = with(LocalDensity.current) { LAST_DAY.sp.toDp() * 1.08f }
    BoxWithConstraints(modifier.fillMaxWidth().height(height), contentAlignment = Alignment.CenterStart) {
        Figures(listOf(Figure(text, "")), LAST_DAY, maxWidth, color = tones.title)
    }
}

/** "7 января"; the year only when the day alone could be another one. */
internal fun forecastDay(wait: Int, today: Int): String {
    val finish = addDays(today, wait)
    return when {
        wait == 1 -> t("ui.tomorrow")
        wait < 300 -> dayMonth(finish, finish)
        wait < 3650 -> dayMonth(finish, 0)
        else -> t("app.stats.forecast.far", "year" to finish / 10000)
    }
}

/** The day in large letters, and what it costs. */
@Composable
private fun ForecastAnswer(state: ForecastState, today: Int, tones: BookTones) {
    val wait = state.wait
    val finish = addDays(today, wait)
    // Against the present tempo in as few words as possible: a second line would push the chart from under the finger.
    val usual = if (state.moved) daysToFinish(state.left, state.start) else wait
    val weekday = onWeekday(finish)
    ForecastWords(forecastDay(wait, today), tones)
    Facts(t("app.stats.forecast.if", "time" to duration(state.minutes * 60.0)), style = MaterialTheme.typography.bodyLarge)
    Text(
        when {
            wait > 1 && usual != wait -> many("app.stats.forecast.in.instead", wait, "weekday" to weekday, "usual" to grouped(usual.toLong()))
            wait > 1 -> many("app.stats.forecast.in", wait, "weekday" to weekday)
            usual != wait -> t("app.stats.forecast.tomorrow.instead", "weekday" to weekday, "usual" to grouped(usual.toLong()))
            else -> weekday
        },
        style = MaterialTheme.typography.bodyMedium, color = tones.quiet,
        minLines = if (LocalDensity.current.fontScale > 1.3f) 2 else 1, maxLines = 2
    )
}

/** How many days stand before and after today, all of the same width. */
internal class ForecastField(left: Int, start: Float, known: Int) {
    val ahead: Int = ceil(daysToFinish(left, start) * 1.6f).toInt().coerceIn(10, 2000)
    val behind: Int = min(min(known, 14), ahead / 2).let { if (ahead > 200) 0 else it }
    val count: Int = behind + 1 + ahead
}

/** Days behind with what was read, days ahead as high as the minutes and as many as it takes. */
@Composable
private fun ForecastDays(state: ForecastState, days: List<DayTotal>, today: Int, tones: BookTones) {
    val measurer = rememberTextMeasurer(8)
    val style = axisStyle().copy(color = tones.quiet)
    val density = LocalDensity.current
    val ticks = rememberTicks()
    val scope = rememberCoroutineScope()
    // The end follows the finger, but nobody reads all day long.
    fun pace(days: Float) = (state.left / days).coerceIn(1f, 600f)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val width = constraints.maxWidth.toFloat()
        val painter = remember(state, state.left, state.start, days, today, tones, width, density, measurer, style) {
            // Minutes of today, of yesterday and so on, as far back as two weeks.
            val read = FloatArray(15) { back ->
                val date = addDays(today, -back)
                days.lastOrNull { it.date.toInt() == date }?.let { (it.seconds / 60).toFloat() } ?: 0f
            }
            ForecastPainter(state, read, today, tones, width, density, measurer, style)
        }
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(with(density) { painter.height.toDp() })
                .graphicsLayer()
                .clearAndSetSemantics { }
                .scrub(
                    Finger(
                        tap = {
                            ticks.firm()
                            state.glide(scope, pace(ceil(painter.waitAt(it.x))), tones.eink)
                        },
                        move = { touch, _ ->
                            val before = state.wait
                            state.follow(pace(painter.waitAt(touch.x)))
                            if (state.wait != before) ticks.light()
                        },
                        end = { _, _ -> state.release() },
                    )
                )
        ) { with(painter) { paint(state.pace) } }
    }
}

/** Draws the days around today. A column is as wide as a day and as high as its minutes, so all days ahead together keep their area. */
private class ForecastPainter(
    private val state: ForecastState, private val read: FloatArray, today: Int, private val tones: BookTones, private val width: Float,
    density: Density, measurer: TextMeasurer, style: TextStyle,
) : Density by density {
    private val field = ForecastField(state.left, state.start, read.indexOfLast { it > 0 }.coerceAtLeast(0))
    private val pitch = width / field.count
    /** None when the days are too narrow to be told apart. */
    private val gap = if (pitch > 5.dp.toPx()) 2.dp.toPx() else if (pitch > 3.dp.toPx()) 1.dp.toPx() else 0f
    /** The days behind and the usual tempo fit in any case; more minutes than that push the scale. */
    private val usual = maxOf(10f, state.start * 1.6f, min(read.max(), state.start * 4f) * 1.04f)

    private val now = measurer.measure(t("ui.today"), style.copy(color = tones.text), maxLines = 1)
    private val nowAt = inside(x(0) + (pitch - now.size.width) / 2, now)
    /** Where the months begin; of a long time only the quarters, and of years only these, whatever has room. */
    private val months = (-field.behind..field.ahead).map { it to addDays(today, it) }
        .filter { (_, date) -> date % 100 == 1 && (field.ahead < 200 || date / 100 % 100 % 3 == 1) }.let { firsts ->
            val years = field.ahead >= 400
            val names = firsts.map { (day, date) ->
                x(day) to measurer.measure(if (years && date / 100 % 100 == 1) "${date / 10000}" else monthShort(date / 100 % 100), style, maxLines = 1)
            }
            fittingLabels(
                names.map { it.first + pitch / 2 }, names.map { it.second.size.width.toFloat() },
                firsts.map { (_, date) -> if (years && date / 100 % 100 != 1) 1 else 0 }, 8.dp.toPx()
            ).sorted().map(names::get)
        }

    private val top = 16.dp.toPx()
    private val floor = 100.dp.toPx()
    val height: Float = floor + now.size.height + 8.dp.toPx()
    private val thin = 1.dp.toPx()
    private val cap = 2.dp.toPx()
    private val corner = CornerRadius(min(2.dp.toPx(), pitch / 3))
    private val dash = PathEffect.dashPathEffect(floatArrayOf(2.dp.toPx(), 4.dp.toPx()))
    private val lit = arrayOfNulls<Brush>(read.size)
    private var litFor = 0f

    /** The left edge of a day: 0 is today, 1 tomorrow. */
    private fun x(day: Int): Float = (field.behind + day) * pitch
    private fun inside(x: Float, text: TextLayoutResult): Float = x.within(width - text.size.width)
    /** Days until the end when it is pulled here. */
    fun waitAt(x: Float): Float = (x / pitch - field.behind - 1).coerceIn(1f, field.ahead.toFloat())

    fun DrawScope.paint(pace: Float) {
        val scale = (floor - top) / max(usual, pace * 1.08f)
        val level = floor - pace * scale
        drawLine(tones.quiet.copy(alpha = if (tones.eink) 1f else 0.5f), Offset(0f, floor), Offset(width, floor), thin)
        for (back in field.behind downTo 0) {
            val high = (read[back] * scale).coerceAtMost(floor)
            if (high <= 0) continue
            // Every column begins in the light and ends in the dark, whatever its height; made anew only when the scale changes.
            if (lit[back] == null || scale != litFor) lit[back] = tones.column(floor - high, floor)
            drawRoundRect(lit[back]!!, Offset(x(-back) + gap / 2, floor - high), Size(pitch - gap, high), corner)
        }
        litFor = scale
        if (field.behind > 0) drawLine(tones.quiet, Offset(0f, level), Offset(x(1), level), thin, pathEffect = dash)
        ahead(pace, level, scale)
        for ((x, text) in months) {
            drawLine(tones.quiet.copy(alpha = 0.6f), Offset(x, floor), Offset(x, floor + 5.dp.toPx()), thin)
            // The month next to today gives way to it.
            val left = inside(x + (pitch - text.size.width) / 2, text)
            val free = left > nowAt + now.size.width + 6.dp.toPx() || left + text.size.width < nowAt - 6.dp.toPx()
            if (free) drawText(text, topLeft = Offset(left, floor + 7.dp.toPx()))
        }
        drawText(now, topLeft = Offset(nowAt, floor + 7.dp.toPx()))
    }

    /** From tomorrow on, with a lit upper edge; the last day has what is left for it. */
    private fun DrawScope.ahead(pace: Float, level: Float, scale: Float) {
        val count = daysToFinish(state.left, pace)
        val end = x(count)
        if (gap == 0f) column(x(1), min(end, width) - x(1), level)
        else for (day in 1 until min(count, field.ahead + 1)) column(x(day) + gap / 2, pitch - gap, level)
        if (end < width) {
            val rest = (state.left - (count - 1) * pace).coerceAtLeast(0f)
            column(end + gap / 2, max(pitch - gap, thin), floor - max(rest * scale, cap))
            // At the end of the lit line, as on the orbit, however little is left for the last day.
            drawFinish(Offset(end + pitch / 2, level + cap / 2), 7.5f.dp.toPx(), tones.glow, tones.inks)
        } else {
            // The end is farther away than the edge.
            val tip = Offset(width - 2.dp.toPx(), level - 9.dp.toPx())
            for (side in -1..1 step 2) drawLine(tones.glow, tip, tip + Offset(-4.dp.toPx(), side * 4.dp.toPx()), cap, StrokeCap.Round)
        }
    }

    private fun DrawScope.column(x: Float, wide: Float, top: Float) {
        if (wide <= 0) return
        drawRect(tones.coming, Offset(x, top), Size(wide, floor - top))
        if (tones.eink) drawRect(tones.text, Offset(x, top), Size(wide, floor - top), style = Stroke(thin))
        drawRect(tones.edge, Offset(x, top), Size(wide, cap))
    }
}

/** Where the marks of the slider stand: a scale bent like the horizon. In pixels. */
private class PaceScale(private val stops: List<Int>, private val width: Float, density: Density, line: Float) : Density by density {
    private val pad = 14.dp.toPx()
    private val wide = width - pad * 2
    private val sag = 11.dp.toPx()
    val base = line + 24.dp.toPx() + sag
    val arc = Path().apply {
        moveTo(pad, base)
        quadraticTo(width / 2, base - sag * 2, width - pad, base)
    }

    fun x(minutes: Float): Float = pad + wide * paceToStop(stops, minutes) / stops.lastIndex
    fun y(x: Float): Float = ((x - pad) / wide).let { base - 4 * sag * it * (1 - it) }
    /** The place on the slider under the finger, in marks. */
    fun at(x: Float): Float = ((x - pad) / wide).coerceIn(0f, 1f) * stops.lastIndex
}

/** Minutes a day on a scale bent like the horizon; the present tempo and the goal are marked on it. */
@Composable
private fun ForecastSlider(state: ForecastState, own: Float, goal: Int, today: Int, tones: BookTones) {
    val stops = remember(own) { paceStops(own) }
    val measurer = rememberTextMeasurer(20)
    val style = axisStyle().copy(color = tones.quiet)
    val words = MaterialTheme.typography.labelSmall.copy(color = tones.quiet)
    val names = remember(stops, measurer, style) { stops.map { measurer.measure(if (it < 60) "$it" else t("ui.h", "h" to decimal(it / 60.0)), style, maxLines = 1) } }
    val now = remember(measurer, words) { measurer.measure(t("app.stats.forecast.mark.now"), words.copy(color = tones.text), maxLines = 1) }
    val aim = remember(measurer, words) { measurer.measure(t("app.stats.forecast.mark.goal"), words, maxLines = 1) }
    val density = LocalDensity.current
    val line = names[0].size.height.toFloat()
    val scope = rememberCoroutineScope()
    val ticks = rememberTicks()
    fun PointerInputScope.pace(x: Float): Float {
        val at = PaceScale(stops, size.width.toFloat(), density, line).at(x)
        // The own tempo catches the finger, to come back to it is easy.
        return if (abs(at - paceToStop(stops, state.start)) < 0.16f) state.start else stopToPace(stops, at).toFloat()
    }
    Box(
        Modifier
            .fillMaxWidth()
            .height(with(density) { (line * 2).toDp() } + 62.dp)
            .systemGestureExclusion()
            .semantics {
                contentDescription = t("app.stats.forecast.minutes.spoken")
                stateDescription = t("app.stats.forecast.chosen.spoken", "time" to duration(state.minutes * 60.0), "day" to forecastDay(state.wait, today))
                progressBarRangeInfo = ProgressBarRangeInfo(state.minutes.toFloat(), stops.first().toFloat()..stops.last().toFloat(), 0)
                setProgress { value ->
                    // A step of the screen reader goes to the next mark, whatever its size.
                    val next = if (value > state.pace) stops.firstOrNull { it > state.pace + 0.5f } else stops.lastOrNull { it < state.pace - 0.5f }
                    if (next != null) state.glide(scope, next.toFloat(), tones.eink)
                    next != null
                }
            }
            .scrub(
                Finger(
                    tap = {
                        ticks.firm()
                        state.glide(scope, pace(it.x), tones.eink)
                    },
                    move = { touch, _ ->
                        val next = pace(touch.x)
                        if (next != state.pace) {
                            if (paceToStop(stops, state.pace).roundToInt() != paceToStop(stops, next).roundToInt()) ticks.light()
                            state.follow(next)
                        }
                    },
                    end = { _, _ -> state.release() },
                )
            )
    ) {
        Spacer(Modifier.matchParentSize().drawWithCache {
            val horizon = PaceScale(stops, size.width, this, line)
            val places = stops.map { horizon.x(it.toFloat()) }
            val shown = fittingLabels(
                places, names.map { it.size.width.toFloat() },
                stops.map { if (it in listOf(5, 15, 30, 60, 120, 240)) 0 else if (it in listOf(10, 20, 90, 180)) 1 else 2 }, 8.dp.toPx()
            )
            val thin = 1.dp.toPx()
            val quiet = tones.quiet.copy(alpha = if (tones.eink) 1f else 0.6f)
            fun inside(x: Float, text: TextLayoutResult) = (x - text.size.width / 2).within(size.width - text.size.width)
            // The goal gives way when it would stand in the word beside it.
            val marks = buildList {
                if (own >= 1f) add(horizon.x(own) to now)
                val x = horizon.x(goal.toFloat())
                if (goal > 0 && (isEmpty() || abs(x - first().first) > (now.size.width + aim.size.width) / 2 + 8.dp.toPx())) add(x to aim)
            }
            onDrawBehind {
                drawPath(horizon.arc, quiet, style = Stroke(thin))
                places.forEachIndexed { index, x ->
                    val main = index in shown
                    val top = horizon.y(x) + 7.dp.toPx()
                    drawLine(quiet, Offset(x, top), Offset(x, top + (if (main) 6.dp else 3.dp).toPx()), thin)
                    if (main) drawText(names[index], topLeft = Offset(inside(x, names[index]), horizon.base + 17.dp.toPx()))
                }
                for ((x, text) in marks) {
                    val y = horizon.y(x)
                    drawText(text, topLeft = Offset(inside(x, text), y - 19.dp.toPx() - text.size.height))
                    drawLine(quiet, Offset(x, y - 17.dp.toPx()), Offset(x, y - 7.dp.toPx()), thin)
                }
            }
        })
        // Only this small layer is drawn anew while the finger moves.
        Spacer(Modifier.matchParentSize().graphicsLayer().drawWithCache {
            val horizon = PaceScale(stops, size.width, this, line)
            val bright = Stroke(3.5f.dp.toPx(), cap = StrokeCap.Round)
            onDrawBehind {
                val x = horizon.x(state.pace)
                val lamp = Offset(x, horizon.y(x))
                clipRect(right = x) { drawPath(horizon.arc, tones.glow, style = bright) }
                drawLamp(lamp, 9.dp.toPx(), tones.glow, tones.inks)
            }
        })
    }
}
