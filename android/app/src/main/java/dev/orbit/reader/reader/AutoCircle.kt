package dev.orbit.reader.reader

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.Choice
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.grouped
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import dev.orbit.reader.settings.AUTO_SLIDER_END
import dev.orbit.reader.stats.Finger
import dev.orbit.reader.stats.scrub
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.delay

/**
 * Automatic reading at the right edge. Running, it is a small orbit with a pause in it: its planet comes round when the page turns, or
 * when the chapter ends while scrolling, without numbers that would need explaining; the speed shows next to it for a moment when it
 * starts or changes. A tap pauses and opens a panel with the speed in words per minute.
 */
@Composable
fun AutoCircle(
    state: AutoState,
    settings: Settings,
    /** The measured reading speed, words per minute. */
    pace: Int,
    scrolling: Boolean,
    /** "12 мин" or null while unknown. */
    chapterLeft: String?,
    paused: Boolean,
    /** Dropbox is asked for a newer place, the text waits for the answer. */
    asking: Boolean,
    color: Color,
    modifier: Modifier,
    toggle: () -> Unit,
    stop: () -> Unit,
) {
    val speed = settings.autoSpeed(pace)
    if (paused) return Resting(state, settings, speed, pace, scrolling, chapterLeft, modifier, toggle, stop)
    var hint by remember { mutableStateOf(true) }
    LaunchedEffect(speed) {
        hint = true
        delay(4_000)
        hint = false
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        val still = LocalLook.current.still
        AnimatedVisibility(hint || asking, enter = if (still) EnterTransition.None else fadeIn(), exit = if (still) ExitTransition.None else fadeOut()) {
            Box(Modifier.floating(RoundedCornerShape(17.dp), 6.dp).padding(horizontal = 14.dp, vertical = 7.dp)) {
                Words(if (asking) t("app.reader.auto.asking") else many("ui.speed", speed), sayLetters(14f), maxLines = 1)
            }
        }
        // It grows with every frame, but so little that nobody sees it: one goes on in steps, and draws only those.
        val way by remember(state) { derivedStateOf { (state.ring * 600).toInt() / 600f } }
        Box(
            Modifier
                .size(TOUCH)
                .clip(CircleShape)
                .clickable(role = Role.Button, onClick = toggle)
                .semantics { contentDescription = t("app.reader.auto.pause.spoken") }
                // In the ink of the page and pale: it stands beside the text the whole time.
                .drawBehind { orbit(way, color) }
        )
    }
}

/** A quiet orbit with a planet that has gone this far round it, and the sign of a pause in the middle. */
private fun DrawScope.orbit(share: Float, color: Color) {
    val r = 14.dp.toPx()
    val box = Offset(center.x - r, center.y - r)
    val way = share.coerceIn(0f, 1f)
    drawCircle(color.copy(alpha = 0.06f), r + 3.dp.toPx())
    drawCircle(color.copy(alpha = 0.22f), r, style = Stroke(1.2f.dp.toPx()))
    drawArc(color.copy(alpha = 0.55f), -90f, 360f * way, false, box, Size(r * 2, r * 2), style = Stroke(2.dp.toPx(), cap = StrokeCap.Round))
    val angle = 2 * PI * way
    drawCircle(color.copy(alpha = 0.85f), 3.4f.dp.toPx(), Offset(center.x + r * sin(angle).toFloat(), center.y - r * cos(angle).toFloat()))
    for (side in -1..1 step 2) {
        val x = center.x + side * 2.7f.dp.toPx()
        drawLine(color.copy(alpha = 0.7f), Offset(x, center.y - 4.dp.toPx()), Offset(x, center.y + 4.dp.toPx()), 2.dp.toPx(), StrokeCap.Round)
    }
}

/** The panel while it waits: how fast it goes, and the way on. */
@Composable
private fun Resting(
    state: AutoState, settings: Settings, speed: Int, pace: Int, scrolling: Boolean, chapterLeft: String?, modifier: Modifier, toggle: () -> Unit, stop: () -> Unit,
) = Column(
    modifier
        .padding(end = 10.dp).floating(RoundedCornerShape(24.dp), 16.dp).deaf()
        .width((286 * LocalDensity.current.fontScale.coerceIn(1f, 1.2f)).dp).padding(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 14.dp),
    horizontalAlignment = Alignment.CenterHorizontally
) {
    Words(t("app.reader.auto.paused"), titleLetters(18f), maxLines = 1) { title }
    Spacer(Modifier.height(8.dp))
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Step(Signs.MINUS, t("app.reader.auto.slower.spoken"), speed > Settings.MIN_AUTO_SPEED) { settings.chooseAutoSpeed(stepped(speed, -1)) }
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
            Words(grouped(speed.toLong()), figureLetters(38f), maxLines = 1, softWrap = false) { lamp }
            Words(many("app.reader.auto.under.number", speed), sayLetters(13.5f, FontWeight.Medium), maxLines = 1) { quiet }
        }
        Step(Signs.PLUS, t("app.reader.auto.faster.spoken"), speed < Settings.MAX_AUTO_SPEED) { settings.chooseAutoSpeed(stepped(speed, +1)) }
    }
    val most = AUTO_SLIDER_END.coerceAtLeast(speed)
    LampLine(speed.toFloat(), Settings.MIN_AUTO_SPEED.toFloat()..most.toFloat(), t("app.reader.auto.slider.spoken"), Modifier.fillMaxWidth()) { settings.chooseAutoSpeed((it / 10f).roundToInt() * 10) }
    Choice(t("app.reader.auto.my.pace", "n" to grouped(pace.toLong())), settings.autoFollowsPace) { settings.chooseAutoSpeed(null) }
    // From the words and not from the clock of the running effect: it follows the slider.
    val time = if (state.words > 0) seconds((state.words * 60f / speed).roundToInt().coerceAtLeast(4)) else null
    val facts = listed(
        time?.let { if (scrolling) t("app.reader.auto.screen.takes", "time" to it) else t("app.reader.auto.page.takes", "time" to it) },
        chapterLeft?.let { t("app.reader.auto.chapter.left", "time" to it) },
    )
    if (facts.isNotEmpty()) Words(facts, sayLetters(13.5f, FontWeight.Medium), Modifier.padding(top = 8.dp), TextAlign.Center) { quiet }
    Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        PlainButton(t("app.reader.auto.off.button"), colour = { quiet }, action = stop)
        LampButton(t("app.reader.auto.go.button"), high = TOUCH, large = false, sign = Signs.ARROW, action = toggle)
    }
}

/** The next round ten words a minute up or down. */
internal fun stepped(speed: Int, direction: Int): Int =
    if (direction > 0) (speed / 10 + 1) * 10 else (speed + 9) / 10 * 10 - 10

private fun seconds(value: Int): String =
    if (value < 90) t("app.reader.auto.seconds", "n" to value) else t("ui.m", "m" to (value / 60f).roundToInt())

@Composable
private fun Step(sign: String, label: String, enabled: Boolean, action: () -> Unit) = Box(
    Modifier
        .size(TOUCH).ground(CircleShape) { if (eink) room else quiet.copy(alpha = 0.14f) }.clip(CircleShape)
        .clickable(enabled, role = Role.Button, onClick = action).semantics { contentDescription = label },
    contentAlignment = Alignment.Center
) { Sign(sign, size = 22.dp, line = 2.4f) { if (enabled) text else quiet.copy(alpha = 0.5f) } }

/** A value on a line: a lamp that is pulled along it, as on the horizon. */
@Composable
internal fun LampLine(value: Float, range: ClosedFloatingPointRange<Float>, label: String, modifier: Modifier = Modifier, change: (Float) -> Unit) {
    val look = LocalLook.current
    val long = range.endInclusive - range.start
    val edge = 13.dp
    // The finger holds the lamp itself: the value goes in steps, the lamp does not.
    var held by remember { mutableStateOf<Float?>(null) }
    fun PointerInputScope.pull(x: Float) {
        val share = ((x - edge.toPx()) / (size.width - 2 * edge.toPx())).coerceIn(0f, 1f)
        held = share
        change(range.start + share * long)
    }
    Spacer(
        modifier
            .height(TOUCH)
            .scrub(Finger(tap = {}, holds = { true }, begin = { pull(it.x) }, move = { place, _ -> pull(place.x) }, end = { _, _ -> held = null }))
            .semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(value, range)
                setProgress { change(it); true }
            }
            .drawBehind {
                val c = look.now
                val from = edge.toPx()
                val to = size.width - from
                val x = from + (to - from) * (held ?: ((value - range.start) / long)).coerceIn(0f, 1f)
                drawLine(c.faint(0.45f), Offset(from, center.y), Offset(to, center.y), 1.4f.dp.toPx(), StrokeCap.Round)
                drawLine(c.lamp, Offset(from, center.y), Offset(x, center.y), 3.dp.toPx(), StrokeCap.Round)
                if (!c.eink) drawCircle(c.lamp.copy(alpha = if (held != null) 0.32f else 0.22f), (if (held != null) 16f else 13f).dp.toPx(), Offset(x, center.y))
                drawCircle(c.lamp, 7.dp.toPx(), Offset(x, center.y))
            }
    )
}
