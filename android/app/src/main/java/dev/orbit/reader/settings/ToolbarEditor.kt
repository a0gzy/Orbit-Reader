package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.rememberTicks
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.collectLatest

// Which buttons lie under a page, and in which order. All of them stand in one list with a line in it: what is above the line lies under the
// page, what is below it is in the menu. A press sends a button over the line, a finger on its grip takes it anywhere.

/** The list with its line: null stands for the line. */
internal data class ToolOrder(val all: List<ToolButton?>) {
    val shown: List<ToolButton> get() = all.takeWhile { it != null }.filterNotNull()
    private val line: Int get() = all.indexOf(null)

    fun has(button: ToolButton): Boolean = all.indexOf(button) < line

    /** Over the line: at the end of those that are shown, or as the first of the others. */
    fun sent(button: ToolButton): ToolOrder = moved(all.indexOf(button), line)

    /** Takes one out and puts it to another place; the line itself stays where the others let it. */
    fun moved(from: Int, to: Int): ToolOrder {
        if (from !in all.indices || all[from] == null) return this
        val list = all.toMutableList()
        val one = list.removeAt(from)
        list.add(to.coerceIn(0, list.size), one)
        return ToolOrder(list)
    }

    companion object {
        fun of(shown: List<ToolButton>): ToolOrder = ToolOrder(shown + null + ToolButton.entries.filter { it !in shown })
    }
}

/** Every change counts at once, as everywhere in the settings; the picture of the bar above shows it. */
@Composable
fun ToolbarEditor(settings: Settings, close: () -> Unit) {
    var order by remember { mutableStateOf(ToolOrder.of(settings.toolbar)) }
    val scroll = rememberScrollState()
    val usual = Settings.DEFAULT_TOOLBAR
    fun change(to: ToolOrder) {
        order = to
        if (to.shown != settings.toolbar) settings.toolbar = to.shown
    }
    Drawer(t("app.settings.bar.title"), close, aside = { if (order.shown != usual) PlainButton(t("app.settings.bar.usual.button"), colour = { quiet }) { change(ToolOrder.of(usual)) } }) {
        Column(Modifier.padding(horizontal = 20.dp)) {
            BarPicture(order.shown)
            Spacer(Modifier.height(12.dp))
        }
        Column(Modifier.weight(1f, fill = false).verticalScroll(scroll).padding(start = 20.dp, end = 12.dp, bottom = 16.dp)) { ToolRows(order, scroll, ::change) }
    }
}

private val ROW = 50.dp

/** So many dp a second the list goes on under a row that is held at its edge. */
private const val RUN = 520f

@Composable
private fun ToolRows(order: ToolOrder, scroll: ScrollState, change: (ToolOrder) -> Unit) {
    val look = LocalLook.current
    val ticks = rememberTicks()
    val now by rememberUpdatedState(order)
    val tell by rememberUpdatedState(change)
    val high = with(LocalDensity.current) { ROW.toPx() }
    // The one a finger carries, and where it has it.
    var held by remember { mutableStateOf<ToolButton?>(null) }
    var y by remember { mutableFloatStateOf(0f) }
    fun carry(way: Float) {
        val one = held ?: return
        y = (y + way).coerceIn(0f, (now.all.size - 1) * high)
        val from = now.all.indexOf(one)
        val to = (y / high).roundToInt()
        if (to != from) {
            ticks.light()
            tell(now.moved(from, to))
        }
    }
    // A row that is carried to the upper or the lower edge of the list takes the list along, the faster the further it is over it.
    fun pull(): Float {
        if (held == null) return 0f
        val above = scroll.value + high * 0.8f - y
        val below = y + high * 1.8f - scroll.value - scroll.viewportSize
        return if (above > 0f && scroll.value > 0) -(above / high).coerceAtMost(1f) else if (below > 0f && scroll.value < scroll.maxValue) (below / high).coerceAtMost(1f) else 0f
    }
    val run = with(LocalDensity.current) { RUN.dp.toPx() }
    LaunchedEffect(Unit) {
        snapshotFlow { pull() != 0f }.collectLatest { pulls ->
            if (!pulls) return@collectLatest
            var last = withFrameNanos { it }
            while (true) {
                val frame = withFrameNanos { it }
                carry(scroll.scrollBy(pull() * run * (frame - last) / 1e9f))
                last = frame
            }
        }
    }
    Box(Modifier.fillMaxWidth().height(ROW * order.all.size)) {
        for (one in ToolButton.entries.map<ToolButton, ToolButton?> { it } + null) key(one ?: "line") {
            val at = order.all.indexOf(one)
            val place = remember { Animatable(at * high) }
            val mine = held == one && one != null
            LaunchedEffect(at, mine) {
                // While a finger has it, its place goes along: let go, it glides from where it was let go.
                if (mine) snapshotFlow { y }.collect { place.snapTo(it) } else if (look.still) place.snapTo(at * high) else place.animateTo(at * high, answering())
            }
            val spot = Modifier.fillMaxWidth().height(ROW).zIndex(if (mine) 1f else 0f).offset { IntOffset(0, (if (mine) y else place.value).roundToInt()) }
            if (one == null) Row(spot, verticalAlignment = Alignment.CenterVertically) {
                Words(t("app.settings.bar.rest"), sayLetters(13.5f)) { quiet }
                Spacer(Modifier.width(12.dp))
                Spacer(Modifier.weight(1f).height(1.dp).drawBehind { drawRect(look.now.faint(0.3f)) })
            } else {
                val on = order.has(one)
                Row(
                    spot
                        .drawBehind {
                            if (mine) drawRoundRect(look.now.well, cornerRadius = CornerRadius(14.dp.toPx()))
                        }
                        .clip(RoundedCornerShape(14.dp))
                        .clickable(role = Role.Switch) {
                            ticks.firm()
                            change(order.sent(one))
                        }
                        .semantics(mergeDescendants = true) {
                            contentDescription = nameOf(one)
                            stateDescription = if (on) t("app.settings.bar.shown.spoken") else t("app.settings.bar.hidden.spoken")
                            customActions = listOf(
                                CustomAccessibilityAction(t("app.settings.bar.up.spoken")) { change(order.moved(at, at - 1)); true },
                                CustomAccessibilityAction(t("app.settings.bar.down.spoken")) { change(order.moved(at, at + 1)); true },
                            )
                        }
                        .padding(start = 8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Sign(signOf(one)) { if (on) (if (eink) text else lamp) else quiet }
                    Spacer(Modifier.width(16.dp))
                    Words(nameOf(one), sayLetters(16f), Modifier.weight(1f), maxLines = 1) { if (on) text else quiet }
                    Box(
                        Modifier.size(48.dp, ROW).pointerInput(one) {
                            detectVerticalDragGestures(
                                onDragStart = {
                                    y = now.all.indexOf(one) * high
                                    held = one
                                    ticks.firm()
                                },
                                onDragEnd = { held = null }, onDragCancel = { held = null },
                            ) { event, way ->
                                event.consume()
                                carry(way)
                            }
                        },
                        contentAlignment = Alignment.Center
                    ) {
                        Spacer(Modifier.size(20.dp).drawBehind {
                            val c = look.now
                            for (line in -1..1) {
                                val at = size.height / 2 + line * 5.dp.toPx()
                                drawLine(c.faint(0.8f), Offset(2.dp.toPx(), at), Offset(size.width - 2.dp.toPx(), at), 1.8.dp.toPx(), StrokeCap.Round)
                            }
                        })
                    }
                }
            }
        }
    }
}
