package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.Finger
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.durationParts
import dev.orbit.reader.stats.pieces
import dev.orbit.reader.stats.rememberTicks
import dev.orbit.reader.stats.scrub
import dev.orbit.reader.stats.sideways
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.floor

private val GOALS = listOf(0, 15, 30, 45, 60, 90, 120)

/** So much of the sky the days take over the horizon. */
internal fun skylineHigh(place: Place): Dp = when {
    place.lying -> (place.screen.height * 0.23f).coerceIn(130.dp, 190.dp)
    place.beside -> 260.dp
    else -> (place.high * 0.21f).coerceIn(110.dp, 190.dp)
}

/** The same on a phone that lies, where the days have no horizon to stand on. */
private val FLAT = 112.dp

/** Whether there is anything to tell about the last two weeks, and whether there could be: as long as nobody knows, its place is kept. */
internal val Opened.hasDays: Boolean get() = days?.any { it >= 1f } == true
internal val Opened.mayHaveDays: Boolean get() = days == null || hasDays

/**
 * Minutes a day: a dial like the orbit of a book. The last two weeks tell at once how often such a goal would have been reached; they stand on the
 * horizon at the end of the part, see [Skyline]. `free`: the page has nothing to scroll, so every way of a finger on the ring is meant for the dial.
 */
@Composable
internal fun GoalPart(settings: Settings, opened: Opened, place: Place, state: Fortnight, free: () -> Boolean) {
    val days = opened.days
    val today = days?.lastOrNull()
    // The dial is seen as a whole, and under it the days.
    val sky = if (place.land == null) place.high - 34.dp else place.high - place.sunk - place.top - headHigh(LocalDensity.current.fontScale) - 20.dp - skylineHigh(place)
    if (place.inner >= 620.dp) Row(horizontalArrangement = Arrangement.spacedBy(36.dp), verticalAlignment = Alignment.CenterVertically) {
        Dial(settings, today, minOf(place.inner * 0.43f, 388.dp, sky).coerceAtLeast(230.dp), free)
        Column(Modifier.weight(1f)) {
            Goals(settings, Alignment.Start)
            if (opened.mayHaveDays) {
                if (place.land == null) BoxWithConstraints(Modifier.padding(top = 20.dp).height(FLAT + 24.dp)) {
                    if (days != null) FlatDays(days, settings.dailyGoal, opened.today.dayOfWeek.value - 1, state, maxWidth, FLAT)
                }
                DayWords(opened, settings.dailyGoal, state, Alignment.Start, Modifier.padding(top = if (place.land == null) 10.dp else 26.dp))
            }
        }
    } else Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Dial(settings, today, minOf(place.inner, if (place.beside) 372.dp else 310.dp), free)
        Spacer(Modifier.height(24.dp))
        Goals(settings, Alignment.CenterHorizontally)
        if (opened.mayHaveDays) DayWords(opened, settings.dailyGoal, state, Alignment.CenterHorizontally, Modifier.padding(top = 24.dp))
    }
}

/** Ready goals in one line; where they do not fit, the hours stand under the minutes, or as many of them as have room. */
@Composable
private fun Goals(settings: Settings, side: Alignment.Horizontal) = BoxWithConstraints(Modifier.outward(12.dp)) {
    val measurer = rememberTextMeasurer(8)
    val density = LocalDensity.current
    val words = remember(density, measurer) { GOALS.map { with(density) { measurer.measure(shortGoal(it), sayLetters(15f), softWrap = false).size.width.toDp().value } } }
    /** The air at both sides of every word when these stand in one line. */
    fun air(from: Int, to: Int) = (maxWidth.value - 4f - words.subList(from, to).sum()) / ((to - from) * 2)
    val cut = when {
        air(0, GOALS.size) >= 9f -> GOALS.size
        air(0, 4) >= 9f -> 4
        else -> 3
    }
    // In whole pixels: rounded up one by one, fourteen of them would push the last goal into another line.
    val pad = minOf(air(0, cut), if (cut < GOALS.size) air(cut, GOALS.size) else 13f, 13f).coerceAtLeast(6f).let { floor(it * density.density) / density.density }
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), side) {
        for (row in listOf(GOALS.take(cut), GOALS.drop(cut))) if (row.isNotEmpty()) Row {
            for (minutes in row) One(shortGoal(minutes), settings.dailyGoal == minutes, pad = pad.dp) { settings.dailyGoal = minutes }
        }
    }
}

/** The lamp on this orbit is the goal; the bright arc inside is what was read `today`, null as long as nobody knows. */
@Composable
private fun Dial(settings: Settings, today: Float?, size: Dp, free: () -> Boolean) {
    val look = LocalLook.current
    val goal = settings.dailyGoal
    val now by rememberUpdatedState(goal)
    val ticks = rememberTicks()
    var held by remember { mutableStateOf<Float?>(null) }
    val hand = remember { arrayOfNulls<DialHand>(1) }
    val lamp = rememberLamp({ held }, dialShare(goal), turning())
    fun choose(share: Float) {
        val minutes = dialMinutes(share)
        if (minutes == now) return
        if (minutes % 30 == 0) ticks.firm() else ticks.light()
        settings.dailyGoal = minutes
    }
    // What was read grows out of the top once it is known.
    val read = remember { Animatable(today ?: 0f) }
    LaunchedEffect(today) { if (today != null) { if (look.still) read.snapTo(today) else read.animateTo(today, turning()) } }
    val measurer = rememberTextMeasurer(8)
    val marks = remember(measurer) { listOf(30, 60, 90, 120, 150).map { it to measurer.measure(shortGoal(it), sayLetters(13f)) } }
    val ring = size / 2 - 44.dp
    fun PointerInputScope.turnOf(touch: Offset) = dialTurn(touch.x - this.size.width / 2f, touch.y - this.size.height / 2f)
    fun PointerInputScope.near(touch: Offset) = abs((touch - Offset(this.size.width / 2f, this.size.height / 2f)).getDistance() - ring.toPx()) < 34.dp.toPx()
    fun PointerInputScope.onLamp(touch: Offset) = (touch - onCircle(Offset(this.size.width / 2f, this.size.height / 2f), ring.toPx(), dialShare(now))).getDistance() < 30.dp.toPx()
    Box(
        Modifier
            .size(size)
            .semantics {
                contentDescription = SettingsPart.Goal.label
                stateDescription = goalTold(goal)
                pieces(DIAL_MINUTES / DIAL_STEP + 1, (goal / DIAL_STEP).coerceAtMost(DIAL_MINUTES / DIAL_STEP)) { settings.dailyGoal = it * DIAL_STEP }
            }
            .scrub(
                Finger(
                    tap = { touch -> if (near(touch)) choose(turnOf(touch)) },
                    begin = { touch ->
                        hand[0] = DialHand(dialShare(now), turnOf(touch), onLamp(touch))
                        lamp.take(look.still)
                    },
                    move = { touch, _ ->
                        hand[0]?.follow(turnOf(touch))?.let { next ->
                            held = next
                            choose(next)
                        }
                    },
                    end = { _, _ ->
                        held = null
                        hand[0] = null
                    },
                    holds = { touch -> onLamp(touch) },
                    rests = { touch -> near(touch) },
                    // Away from the lamp a way straight up or down wants to scroll the page, where there is something to scroll.
                    follows = { start, way -> near(start) && (sideways(way.x, way.y) || free()) },
                )
            ),
        contentAlignment = Alignment.Center
    ) {
        Spacer(Modifier.fillMaxSize().drawBehind {
            val c = look.now
            val middle = center
            val r = ring.toPx()
            val dp = 1.dp.toPx()
            drawAura(c, middle, r, 44 * dp)
            drawMoon(c, middle, r)
            drawCircle(c.faint(0.45f), r, middle, style = Stroke(dp))
            for (step in 0 until DIAL_MINUTES / DIAL_STEP) {
                val share = step * DIAL_STEP / DIAL_MINUTES.toFloat()
                val long = step % 6 == 0
                drawLine(c.faint(if (long) 0.85f else 0.5f), onCircle(middle, r + 7 * dp, share), onCircle(middle, r + (if (long) 15 else 11) * dp, share), dp)
            }
            for ((minutes, words) in marks) {
                val spot = onCircle(middle, r + 31 * dp, dialShare(minutes))
                // The lamp needs its light around it: a mark it stands at goes out, the same is told in the middle.
                val near = abs(lamp.place(held) - dialShare(minutes)) * 2 * PI.toFloat() * r / (30 * dp)
                val seen = if (c.eink) 1f else ((near - 0.35f) / 0.65f).coerceIn(0f, 1f)
                if (near > 0.35f) drawText(words, c.quiet.copy(alpha = seen), Offset(spot.x - words.size.width / 2f, spot.y - words.size.height / 2f))
            }
            // What was read today runs inside of the orbit, and is lit wholly once the goal is reached.
            drawRing(c.title.copy(alpha = if (c.eink) 1f else 0.8f), middle, r - 13 * dp, 0f, (read.value / DIAL_MINUTES).coerceIn(0f, 1f), 3 * dp)
            val share = lamp.place(held)
            if (c.dark && !c.eink) {
                drawRing(c.lamp.copy(alpha = 0.07f), middle, r, 0f, share, 16 * dp)
                drawRing(c.lamp.copy(alpha = 0.1f), middle, r, 0f, share, 9 * dp)
            }
            drawRing(c.lamp, middle, r, 0f, share, 4 * dp)
            drawLampAt(onCircle(middle, r, share), lamp.grip.value, dp, c)
        })
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            if (goal <= 0) Words(t("app.settings.goal.none.short"), figureLetters(38f), align = TextAlign.Center) { title }
            else Row {
                val parts = durationParts(goal * 60.0)
                val large = figureLetters(if (parts.size > 1) 52f else 64f)
                parts.forEachIndexed { index, part ->
                    Words(part.number, large, Modifier.alignByBaseline().padding(start = if (index > 0) 8.dp else 0.dp), maxLines = 1, softWrap = false) { title }
                    Words(part.unit, figureLetters(25f), Modifier.alignByBaseline().padding(start = 4.dp), maxLines = 1, softWrap = false) { soft }
                }
            }
            val read = if (today == null) "" else todayTold(today)
            Words(read, sayLetters(14f, FontWeight.Medium), Modifier.padding(top = 4.dp), align = TextAlign.Center, maxLines = 2) { if (dark) soft else quiet }
        }
    }
}

/** A goal on a button or on the dial: "1,5 ч". */
private fun shortGoal(minutes: Int): String = when {
    minutes == 0 -> t("app.settings.goal.none.short")
    minutes > 60 && minutes % 60 != 0 -> t("ui.h", "h" to decimal(minutes / 60.0))
    else -> duration(minutes * 60.0)
}
