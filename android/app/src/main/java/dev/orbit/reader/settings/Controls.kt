package dev.orbit.reader.settings

import android.app.Activity
import android.view.WindowManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.between
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.pulling
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.Finger
import dev.orbit.reader.stats.rememberTicks
import dev.orbit.reader.stats.scrub
import kotlin.math.abs
import kotlinx.coroutines.delay

// What all parts of the settings are made of: a heading, a slider that is a lamp on its line, a switch that is a lamp too, a few words
// to choose from. Everything that can be moved glows, nothing else does.

/** A heading over a group. */
@Composable
internal fun Heading(words: String, modifier: Modifier = Modifier) = Words(words, figureLetters(21f), modifier.semantics { heading() })

/** A quiet line of explanation, only where nobody could guess. */
@Composable
internal fun Hint(words: String, modifier: Modifier = Modifier) = Words(words, sayLetters(14f, FontWeight.Medium), modifier) { quiet }

/** A group with its heading. */
@Composable
internal fun Group(title: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) = Column(modifier.fillMaxWidth()) {
    Heading(title)
    Spacer(Modifier.height(10.dp))
    content()
}

/** 1 while something is on or chosen, 0 while it is not, and softly from one to the other. Ask for it while drawing. */
@Composable
internal fun rememberLit(on: Boolean): Animatable<Float, AnimationVector1D> {
    val still = LocalLook.current.still
    val lit = remember { Animatable(if (on) 1f else 0f) }
    LaunchedEffect(on, still) { if (still) lit.snapTo(if (on) 1f else 0f) else lit.animateTo(if (on) 1f else 0f, answering()) }
    return lit
}

/** The small lamp of a slider or a switch with its light; `held` is 1 under a finger. */
internal fun DrawScope.drawGrip(at: Offset, c: Night, held: Float = 0f, lit: Float = 1f) {
    val dp = 1.dp.toPx()
    if (c.eink) {
        drawCircle(c.room, 10f * dp, at)
        drawCircle(c.text, 9f * dp, at, style = Stroke(2f * dp))
        if (lit > 0.5f) drawCircle(c.text, 5.5f * dp, at)
        return
    }
    if (lit > 0f) {
        drawCircle(c.lamp.copy(alpha = 0.10f * lit), between(15f, 22f, held) * dp, at)
        drawCircle(c.lamp.copy(alpha = 0.20f * lit), between(11.5f, 15f, held) * dp, at)
    }
    drawCircle(mix(c.quiet, c.lamp, lit), between(7f, 8f, held) * dp, at)
}

/**
 * A slider: a lamp on its line. The lamp stays under the finger while the value goes from step to step, a small mark tells the usual one,
 * and the buttons at both ends go a single step. `holds` hears when a finger has it, and for a moment after a step or a press on the line;
 * `line` draws another line under it, for colours. Without a `head` its value is told by something larger above it.
 */
@Composable
internal fun Slide(
    title: String, shown: String, value: Float, steps: Steps, modifier: Modifier = Modifier, holds: (Boolean) -> Unit = {}, head: Boolean = true,
    line: (DrawScope.(left: Float, right: Float, y: Float, c: Night) -> Unit)? = null, /** Colour of the grip on such a line. */ grip: Color? = null, change: (Float) -> Unit,
) {
    // What a finger on the line shows, a press shows for a moment.
    val hear by rememberUpdatedState(holds)
    var finger by remember { mutableStateOf(false) }
    var moment by remember { mutableStateOf(false) }
    var pressed by remember { mutableIntStateOf(0) }
    LaunchedEffect(pressed) {
        if (pressed == 0) return@LaunchedEffect
        moment = true
        delay(650)
        moment = false
    }
    val shows = finger || moment
    // Also when the slider goes away meanwhile: nothing may stay lit that nobody holds.
    DisposableEffect(shows) {
        if (shows) hear(true)
        onDispose { if (shows) hear(false) }
    }
    fun step(up: Boolean) {
        change(steps.next(value, up))
        pressed++
    }
    Column(modifier.fillMaxWidth()) {
        if (head) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Words(title, sayLetters(16f), Modifier.weight(1f), maxLines = 2)
            Spacer(Modifier.width(12.dp))
            Words(shown, figureLetters(22f), maxLines = 1, softWrap = false) { this.title }
        }
        // The buttons are larger than their signs: these stand under the edges of the words.
        Row(Modifier.outward(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Step(Signs.MINUS, t("app.settings.slider.less.spoken", "title" to title), value > steps.from + 0.0001f) { step(up = false) }
            Rail(title, shown, value, steps, Modifier.weight(1f), { finger = it }, { pressed++ }, line, grip, change)
            Step(Signs.PLUS, t("app.settings.slider.more.spoken", "title" to title), value < steps.to - 0.0001f) { step(up = true) }
        }
    }
}

/** Wider than its place by this much on both sides. */
internal fun Modifier.outward(by: Dp): Modifier = layout { measurable, constraints ->
    val extra = by.roundToPx()
    val placed = measurable.measure(constraints.copy(minWidth = constraints.maxWidth + extra * 2, maxWidth = constraints.maxWidth + extra * 2))
    layout(constraints.maxWidth, placed.height) { placed.place(-extra, 0) }
}

@Composable
private fun Step(sign: String, label: String, enabled: Boolean, action: () -> Unit) {
    val ticks = rememberTicks()
    Box(
        Modifier
            .size(44.dp)
            .alpha(if (enabled) 1f else 0.35f)
            .clip(CircleShape)
            .clickable(enabled, onClickLabel = label, role = Role.Button) {
                ticks.light()
                action()
            }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center
    ) { Sign(sign, size = 20.dp) }
}

@Composable
private fun Rail(
    title: String, shown: String, value: Float, steps: Steps, modifier: Modifier, holds: (Boolean) -> Unit, pressed: () -> Unit,
    line: (DrawScope.(Float, Float, Float, Night) -> Unit)?, colour: Color?, change: (Float) -> Unit,
) {
    val look = LocalLook.current
    val ticks = rememberTicks()
    val now by rememberUpdatedState(value)
    val tell by rememberUpdatedState(change)
    // Where the finger holds the lamp; null when nobody does. Only the drawing follows it: composed is what the value says.
    var held by remember { mutableStateOf<Float?>(null) }
    val lamp = rememberLamp({ held }, steps.share(value), answering())
    // Between two moves nothing may have been composed yet: what was told last is kept here, or a step would be told and felt twice.
    val told = remember { floatArrayOf(Float.NaN) }
    // How far beside the middle of the lamp the finger took it. The lamp keeps this distance: a touch alone changes nothing.
    val beside = remember { floatArrayOf(0f) }
    fun choose(share: Float) {
        val next = steps.at(share)
        if (next == (if (told[0].isNaN()) now else told[0])) return
        if (held != null) told[0] = next
        if (next == steps.usual) ticks.firm() else ticks.light()
        tell(next)
    }
    fun PointerInputScope.long() = size.width - 2 * INSET.toPx()
    fun PointerInputScope.lampX() = INSET.toPx() + steps.share(now) * long()
    fun PointerInputScope.shareAt(x: Float) = ((x - INSET.toPx()) / long()).coerceIn(0f, 1f)
    fun PointerInputScope.onLamp(at: Offset) = abs(at.x - lampX()) < 22.dp.toPx()
    Box(
        modifier
            .height(44.dp)
            .semantics {
                contentDescription = title
                stateDescription = shown
                progressBarRangeInfo = ProgressBarRangeInfo(steps.share(value), 0f..1f)
                setProgress { to -> choose(to); true }
            }
            .scrub(
                // Sliders stand under each other right where a thumb scrolls the page: a way that begins up or down is never theirs. Only a finger
                // that rests on the lamp for a moment has it, too.
                Finger(
                    tap = { at ->
                        if (!onLamp(at)) choose(shareAt(at.x))
                        pressed()
                    },
                    begin = { at ->
                        told[0] = Float.NaN
                        beside[0] = if (onLamp(at)) Float.NaN else 0f
                        lamp.take(look.still)
                        holds(true)
                    },
                    move = { at, way ->
                        // The first way is told without the small circle in which a tap ends: the lamp goes on from where it stood.
                        if (beside[0].isNaN()) beside[0] = lampX() + way.x - at.x
                        val share = shareAt(at.x + beside[0])
                        held = share
                        choose(share)
                    },
                    end = { _, _ ->
                        held = null
                        told[0] = Float.NaN
                        holds(false)
                    },
                    rests = { at -> onLamp(at) },
                )
            )
            .drawBehind {
                val c = look.now
                val left = INSET.toPx()
                val right = size.width - left
                val y = size.height / 2
                val at = left + lamp.place(held) * (right - left)
                if (line != null) line(left, right, y, c)
                else {
                    drawLine(c.faint(0.45f), Offset(left, y), Offset(right, y), 2.dp.toPx(), StrokeCap.Round)
                    steps.usual?.let { usual ->
                        val x = left + steps.share(usual) * (right - left)
                        drawLine(c.faint(0.75f), Offset(x, y + 7.dp.toPx()), Offset(x, y + 11.dp.toPx()), 1.6.dp.toPx(), StrokeCap.Round)
                    }
                    if (at > left) drawLine(if (c.eink) c.text else mix(c.lamp, c.shelf, 0.12f), Offset(left, y), Offset(at, y), 3.dp.toPx(), StrokeCap.Round)
                }
                if (colour == null) drawGrip(Offset(at, y), c, lamp.grip.value) else {
                    val r = between(10f, 12f, lamp.grip.value).dp.toPx()
                    if (!c.eink) drawCircle(c.room.copy(alpha = 0.55f), r + 2.dp.toPx(), Offset(at, y))
                    drawCircle(c.text, r, Offset(at, y))
                    drawCircle(colour, r - 2.4.dp.toPx(), Offset(at, y))
                }
            }
    )
}

/** A lamp that can be taken: where it stands, and how firmly it is held. */
@Stable
internal class Lamp(home: Float) {
    val at = Animatable(home)
    val grip = Animatable(0f)
    private var from = home
    private var near by mutableFloatStateOf(1f)

    /** A finger takes it somewhere: the lamp comes under it quickly and does not jump. */
    fun take(still: Boolean) {
        from = at.value
        near = if (still) 1f else 0f
    }

    /** Where it is seen now, `held` or free. */
    fun place(held: Float?): Float = if (held == null) at.value else between(from, held, near)

    suspend fun come() {
        if (near < 1f) animate(near, 1f, animationSpec = answering()) { value, _ -> near = value }
    }
}

/**
 * Under a finger the lamp is where the finger is (`held`); let go, or sent by a button, it goes to the place of the value and falls into
 * its notch.
 */
@Composable
internal fun rememberLamp(held: () -> Float?, home: Float, going: AnimationSpec<Float>): Lamp {
    val still = LocalLook.current.still
    val lamp = remember { Lamp(home) }
    val taken by remember { derivedStateOf { held() != null } }
    LaunchedEffect(taken) { if (taken) lamp.come() }
    LaunchedEffect(taken, home, still) {
        // Let go, it starts from where it was seen last.
        if (taken) snapshotFlow { held()?.let(lamp::place) }.collect { if (it != null) lamp.at.snapTo(it) }
        else if (still) lamp.at.snapTo(home) else lamp.at.animateTo(home, going)
    }
    LaunchedEffect(taken, still) { if (still) lamp.grip.snapTo(0f) else lamp.grip.animateTo(if (taken) 1f else 0f, answering()) }
    return lamp
}

/** The lamp may stand at both ends of its line with all of its light. */
private val INSET = 14.dp

/** A line with a switch; all of it can be pressed. The switch is a lamp that goes on. Not `enabled` it keeps its place and tells that it is there. */
@Composable
internal fun Toggle(title: String, on: Boolean, modifier: Modifier = Modifier, hint: String? = null, enabled: Boolean = true, change: (Boolean) -> Unit) {
    val look = LocalLook.current
    val seen by animateFloatAsState(if (enabled) 1f else 0.42f, if (look.still) snap() else answering(), label = "enabled")
    Row(
        modifier
            .fillMaxWidth()
            .graphicsLayer { alpha = seen }
            .clip(RoundedCornerShape(14.dp))
            .toggleable(on, enabled, role = Role.Switch, onValueChange = change)
            .heightIn(min = 56.dp)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Words(title, sayLetters(16f))
            if (hint != null) Words(hint, sayLetters(14f, FontWeight.Medium), Modifier.padding(top = 1.dp)) { quiet }
        }
        Spacer(Modifier.width(14.dp))
        SwitchLamp(on)
    }
}

/** The switch by itself; the line it stands in is what can be pressed. */
@Composable
internal fun SwitchLamp(on: Boolean) {
    val look = LocalLook.current
    val lit = rememberLit(on)
    Spacer(
        Modifier.size(50.dp, 30.dp).drawBehind {
            val c = look.now
            val share = lit.value
            val line = 1.4.dp.toPx()
            val round = CornerRadius(size.height / 2)
            val inner = Size(size.width - line, size.height - line)
            if (c.eink) {
                drawRoundRect(if (share > 0.5f) c.text else c.room, cornerRadius = round)
                drawRoundRect(c.text, Offset(line / 2, line / 2), inner, round, style = Stroke(line))
                drawCircle(if (share > 0.5f) c.room else c.text, 8.dp.toPx(), Offset(between(15f, 35f, share).dp.toPx(), size.height / 2))
            } else {
                drawRoundRect(mix(c.quiet.copy(alpha = 0.13f), mix(c.lamp, c.shelf, 0.45f).copy(alpha = 0.42f), share), cornerRadius = round)
                drawRoundRect(mix(c.quiet.copy(alpha = 0.5f), c.lamp.copy(alpha = 0.55f), share), Offset(line / 2, line / 2), inner, round, style = Stroke(line))
                drawGrip(Offset(between(15f, 35f, share).dp.toPx(), size.height / 2), c, lit = share)
            }
        }
    )
}

/**
 * One of a few words: they lie together on one ground, the chosen one on its own. Where there is little room they come closer to each other
 * and leave their signs; only when that does not help, some take a second line.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun <T> Pick(all: List<Pair<T, String>>, chosen: T?, modifier: Modifier = Modifier, sign: ((T) -> String?)? = null, choose: (T) -> Unit) = BoxWithConstraints(modifier) {
    val measurer = rememberTextMeasurer(all.size)
    val density = LocalDensity.current
    val letters = remember { sayLetters(15f) }
    val most = maxWidth
    val (signs, pad) = remember(all, most, density, measurer) {
        val words = with(density) { all.sumOf { measurer.measure(it.second, letters, softWrap = false).size.width }.toDp() }
        pickRoom(words.value + 8f, all.count { sign?.invoke(it.first) != null } * 25f, all.size, most.value - all.size)
    }
    // A dark hollow, as everywhere in the program: in it the chosen word stands out.
    FlowRow(Modifier.ground(RoundedCornerShape(24.dp)) { if (eink) room else floor }.padding(4.dp)) {
        for ((one, words) in all) One(words, one == chosen, if (signs) sign?.invoke(one) else null, pad.dp) { choose(one) }
    }
}

/** What is chosen lies on this. By day the usual ground of it hardly differs from the hollow around it, so there it is a stronger one. */
internal val Night.chosenGround: Color get() = if (eink) text else if (dark) well else rest(0)

/** A word that can be chosen: its ground when it is, on e-ink black with white letters. */
@Composable
internal fun One(words: String, on: Boolean, sign: String? = null, pad: Dp = 14.dp, choose: () -> Unit) {
    val shape = RoundedCornerShape(20.dp)
    Row(
        Modifier
            .heightIn(min = 40.dp)
            .then(if (on) Modifier.ground(shape) { chosenGround } else Modifier)
            .clip(shape)
            .clickable(role = Role.RadioButton, onClick = choose)
            .semantics { selected = on }
            .padding(horizontal = pad),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (sign != null) {
            Sign(sign, size = 18.dp) { if (!on) quiet else if (eink) room else text }
            Spacer(Modifier.width(7.dp))
        }
        Words(words, sayLetters(15f), maxLines = 1, softWrap = false) { if (!on) quiet else if (eink) room else text }
    }
}

/** Things side by side in two columns where there is room for it, one under the other elsewhere; null ones take no place. */
@Composable
internal fun Beside(two: Boolean, vararg all: (@Composable () -> Unit)?, modifier: Modifier = Modifier, gap: Dp = 40.dp, air: Dp = 12.dp) {
    val shown = all.filterNotNull()
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(air)) {
        if (!two) for (one in shown) one()
        else for (row in shown.chunked(2)) Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
            for (one in row) Box(Modifier.weight(1f)) { one() }
            if (row.size == 1) Spacer(Modifier.weight(1f))
        }
    }
}

/**
 * Two columns whose pieces stand at the same heights side by side, whatever is above them; where there is no room for both, one follows the other.
 */
@Composable
internal fun Twins(two: Boolean, first: List<@Composable () -> Unit>, second: List<@Composable () -> Unit>, gap: Dp = 40.dp, air: Dp = 30.dp) = Column(Modifier.fillMaxWidth()) {
    if (!two) {
        for (one in first) one()
        Spacer(Modifier.height(air))
        for (one in second) one()
    } else for (at in 0 until maxOf(first.size, second.size)) Row(horizontalArrangement = Arrangement.spacedBy(gap), verticalAlignment = Alignment.Bottom) {
        Box(Modifier.weight(1f)) { first.getOrNull(at)?.invoke() }
        Box(Modifier.weight(1f)) { second.getOrNull(at)?.invoke() }
    }
}

/**
 * The groups of a part as words in one line, with the small lamp under the open one: it glides from word to word, as over the pages of the
 * PC program. They stand from edge to edge of their place, but never too far from each other.
 */
@Composable
internal fun <T> Tabs(all: List<Pair<T, String>>, chosen: T, modifier: Modifier = Modifier, choose: (T) -> Unit) = BoxWithConstraints(modifier.fillMaxWidth()) {
    val measurer = rememberTextMeasurer(8)
    val density = LocalDensity.current
    // Large letters on a small phone: a little smaller rather than out of the margin.
    val letters = remember(all, maxWidth, density, measurer) {
        val room = with(density) { (maxWidth - TAB_PAD * 2 * (all.size - 1)).toPx() }
        TAB_LETTERS.firstOrNull { size -> all.sumOf { measurer.measure(it.second, sayLetters(size), softWrap = false).size.width } <= room } ?: TAB_LETTERS.last()
    }
    TabRow(all, chosen, letters, choose)
}

private val TAB_LETTERS = listOf(16f, 15f, 14f, 13f)
private val TAB_PAD = 10.dp

@Composable
private fun <T> TabRow(all: List<Pair<T, String>>, chosen: T, letters: Float, choose: (T) -> Unit) {
    val look = LocalLook.current
    val row = all.indexOfFirst { it.first == chosen }.coerceAtLeast(0)
    val at = remember { Animatable(row.toFloat()) }
    LaunchedEffect(row) { if (look.still) at.snapTo(row.toFloat()) else at.animateTo(row.toFloat(), pulling()) }
    val middles = remember(all.size) { FloatArray(all.size) }
    Layout(
        content = {
            for ((one, words) in all) Box(
                Modifier
                    .heightIn(min = TOUCH)
                    .clip(RoundedCornerShape(16.dp))
                    .clickable(role = Role.Tab) { choose(one) }
                    .semantics { selected = one == chosen }
                    .padding(horizontal = TAB_PAD),
                contentAlignment = Alignment.Center
            ) { Words(words, sayLetters(letters), maxLines = 1, softWrap = false) { if (one == chosen) text else quiet } }
        },
        Modifier.drawBehind {
            val c = look.now
            val from = at.value.toInt().coerceIn(middles.indices)
            val to = (from + 1).coerceAtMost(middles.lastIndex)
            val spot = Offset(between(middles[from], middles[to], at.value - from), size.height - 5.dp.toPx())
            if (c.eink) drawLine(c.text, spot - Offset(12.dp.toPx(), 0f), spot + Offset(12.dp.toPx(), 0f), 3.dp.toPx())
            else {
                drawCircle(c.lamp.copy(alpha = 0.22f), 6.dp.toPx(), spot)
                drawCircle(c.lamp, 2.8.dp.toPx(), spot)
            }
        }
    ) { measurables, constraints ->
        val placed = measurables.map { it.measure(constraints.copy(minWidth = 0)) }
        val words = placed.sumOf { it.width }
        val pad = TAB_PAD.roundToPx()
        // The first word begins at the margin, the last one ends there: only their grounds reach over it.
        val room = constraints.maxWidth + 2 * pad
        val gap = if (placed.size > 1) ((room - words) / (placed.size - 1)).coerceIn(0, 44.dp.roundToPx()) else 0
        val high = placed.maxOf { it.height } + 4.dp.roundToPx()
        layout(constraints.maxWidth, high) {
            var x = -pad
            for ((index, one) in placed.withIndex()) {
                one.place(x, 0)
                middles[index] = x + one.width / 2f
                x += one.width + gap
            }
        }
    }
}

/** A frame around something that can be chosen: a lamp's edge when it is, a pale one when not. */
@Composable
internal fun Modifier.framed(chosen: Boolean, round: Dp = 14.dp): Modifier {
    val look = LocalLook.current
    val lit = rememberLit(chosen)
    return this.drawWithContent {
        drawContent()
        val c = look.now
        val line = between(1f, if (c.eink) 3f else 2.2f, lit.value).dp.toPx()
        val colour = if (c.eink) c.text else mix(c.quiet.copy(alpha = 0.26f), c.lamp, lit.value)
        drawRoundRect(colour, Offset(line / 2, line / 2), Size(size.width - line, size.height - line), CornerRadius(round.toPx() - line / 2), style = Stroke(line))
    }
}

/** A choice with its name before it, or above it where both do not fit on one line. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Named(words: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Words(words, sayLetters(16f), maxLines = 1)
        content()
    }
}

/** What belongs to a switch and is only there while it is on. */
@Composable
internal fun Opening(on: Boolean, content: @Composable () -> Unit) {
    if (LocalLook.current.still) {
        if (on) content()
        return
    }
    AnimatedVisibility(on, enter = expandVertically(answering()) + fadeIn(answering()), exit = shrinkVertically(answering()) + fadeOut(answering())) { Box { content() } }
}

/** While a finger changes the brightness of the book, the screen itself shows it; otherwise the system has it. */
@Composable
internal fun ShownBrightness(settings: Settings, held: Boolean) {
    val window = (LocalView.current.context as? Activity)?.window ?: return
    val value = settings.brightness
    fun set(brightness: Float) {
        window.attributes = window.attributes.apply { screenBrightness = brightness }
    }
    LaunchedEffect(window, held, value) { if (held) set(value.coerceIn(0.01f, 1f)) }
    DisposableEffect(window, held) { onDispose { if (held) set(WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE) } }
}

/** The lamp before one of several lines: it is lit where the choice is. */
@Composable
internal fun LampDot(on: Boolean) {
    val look = LocalLook.current
    val lit = rememberLit(on)
    Spacer(Modifier.size(36.dp, 30.dp).drawBehind {
        val c = look.now
        val at = Offset(12.dp.toPx(), size.height / 2)
        val dp = 1.dp.toPx()
        drawCircle(c.faint(0.7f), 6.5f * dp, at, style = Stroke(1.4f * dp))
        if (lit.value > 0f) {
            if (!c.eink) drawCircle(c.lamp.copy(alpha = 0.2f * lit.value), 11f * dp, at)
            drawCircle(if (c.eink) c.text else c.lamp, 6.8f * dp * lit.value, at)
        }
    })
}
