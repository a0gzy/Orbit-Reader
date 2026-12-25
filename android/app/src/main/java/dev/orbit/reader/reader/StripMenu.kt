package dev.orbit.reader.reader

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Layer
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalPresence
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.between
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sheet
import dev.orbit.reader.say.t
import kotlin.math.roundToInt

// The menus beside the buttons of the reader. They are the menus of the whole program (look/Layers.kt), but there may be as many as thirteen
// lines in them: where a window is too low for that they stand in two columns, and where it is also too narrow, the last line that is seen goes
// softly under the edge and tells that there are more.

/** How many lines stand in the first of two columns, or 0 when one column is enough or two have no room. */
internal fun firstColumn(lines: Int, high: Int, room: Int, wide: Int, width: Int): Int = if (lines * high <= room || 2 * wide > width || lines < 4) 0 else (lines + 1) / 2

/**
 * So high is a list that has to be pushed: a line is seen going under its end, or nobody would know that there are more. `lines` are the
 * heights of all lines, `before` the air over the first and under the last one.
 */
internal fun cutHeight(lines: List<Int>, before: Int, room: Int): Int {
    if (before * 2 + lines.sum() <= room) return room
    var top = before
    var cut = room
    for (high in lines) {
        val seen = top + high * 4 / 5
        if (seen > room) break
        cut = seen
        top += high
    }
    return cut
}

/** A menu beside what was pressed: \`at\` is its place in the window. Every line closes the menu before it does its work. */
@Composable
internal fun ReaderMenu(at: Rect, close: () -> Unit, lines: List<Line>) = Layer {
    val there = LocalPresence.current
    BackHandler(onBack = close)
    Box(Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = close))
    // The menu keeps clear of what the system covers, so its own room begins further in than the window.
    val covered = WindowInsets.safeDrawing
    val direction = LocalLayoutDirection.current
    val shape = RoundedCornerShape(18.dp)
    SubcomposeLayout(Modifier.fillMaxSize().safeDrawingPadding()) { constraints ->
        val gap = 6.dp.roundToPx()
        val edge = 10.dp.roundToPx()
        val pressed = at.translate(-covered.getLeft(this, direction).toFloat(), -covered.getTop(this).toFloat())
        // Below what was pressed, or above it when there is more room.
        val below = constraints.maxHeight - pressed.bottom.roundToInt() - gap - edge
        val above = pressed.top.roundToInt() - gap - edge
        val most = maxOf(below, above, constraints.maxHeight / 2).coerceAtMost(constraints.maxHeight - edge * 2)
        val wide = 300.dp.roundToPx()
        // Every line needs a finger, and larger letters need a little more.
        val high = maxOf(TOUCH.roundToPx(), (34 * fontScale).dp.roundToPx())
        val before = 6.dp.roundToPx()
        val first = firstColumn(lines.size, high, constraints.maxHeight - edge * 2 - before * 2, wide, constraints.maxWidth - edge * 2)
        val one = subcompose(first) {
            val rows = rememberScrollState()
            Box(
                Modifier
                    .graphicsLayer { alpha = there(); between(0.94f, 1f, there()).let { scaleX = it; scaleY = it } }
                    .shadow(if (LocalLook.current.goal.eink) 0.dp else 16.dp, shape)
                    .sheet(shape)
                    .deaf()
                    .softEnds(rows, 38.dp, hem = 1.5.dp)
                    .verticalScroll(rows)
                    .padding(vertical = 6.dp)
            ) {
                if (first == 0) Lines(lines, close, Modifier.widthIn(min = 200.dp, max = 320.dp))
                else Row {
                    Lines(lines.take(first), close, Modifier.width(300.dp))
                    Lines(lines.drop(first), close, Modifier.width(300.dp))
                }
            }
        }.single().measure(
            Constraints(
                maxWidth = constraints.maxWidth - edge * 2,
                maxHeight = if (first > 0) constraints.maxHeight - edge * 2
                else cutHeight(lines.mapIndexed { at, line -> high + if (line.apart && at > 0) 11.dp.roundToPx() else 0 }, before, most),
            )
        )
        // A high one covers as little as it can of the line in which its button stands.
        val under = one.height <= below || one.height > above && pressed.center.y < constraints.maxHeight / 2f
        val y = if (under) pressed.bottom.roundToInt() + gap else pressed.top.roundToInt() - gap - one.height
        val x = if (pressed.center.x > constraints.maxWidth / 2f) pressed.right.roundToInt() - one.width else pressed.left.roundToInt()
        val right = (constraints.maxWidth - one.width - edge).coerceAtLeast(edge)
        val foot = (constraints.maxHeight - one.height - edge).coerceAtLeast(edge)
        layout(constraints.maxWidth, constraints.maxHeight) { one.place(x.coerceIn(edge, right), y.coerceIn(edge, foot)) }
    }
}

@Composable
private fun Lines(lines: List<Line>, close: () -> Unit, modifier: Modifier) = Column(modifier) {
    lines.forEachIndexed { at, line ->
        if (line.apart && at > 0) Spacer(
            Modifier.padding(horizontal = 18.dp, vertical = 5.dp).fillMaxWidth().height(1.dp).ground(RoundedCornerShape(0.dp)) { quiet.copy(alpha = if (eink) 1f else 0.2f) }
        )
        Row(
            Modifier.fillMaxWidth().heightIn(min = TOUCH).clickable(role = Role.Button) { close(); line.action() }
                .semantics { if (line.on) stateDescription = t("app.reader.on.spoken") }.padding(horizontal = 18.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (line.sign != null) {
                Sign(line.sign, size = 21.dp) { if (line.on) lamp else quiet }
                Spacer(Modifier.width(14.dp))
            }
            Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
                Words(line.words, sayLetters(16f))
                if (line.hint != null) Words(line.hint, sayLetters(13f)) { quiet }
            }
            if (line.on) Sign(Signs.CHECK, Modifier.padding(start = 12.dp), size = 19.dp, line = 2.6f) { lamp }
        }
    }
}
