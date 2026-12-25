package dev.orbit.reader.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.Finger
import dev.orbit.reader.stats.pieces
import dev.orbit.reader.stats.rememberTicks
import dev.orbit.reader.stats.scrub
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** The goal as a lamp on a dial, what was read today as its lit arc. */
@Composable
internal fun GoalQuestion(today: Today, set: (Int) -> Unit, close: () -> Unit) {
    var goal by remember { mutableIntStateOf(if (today.goal > 0) today.goal else 30) }
    val ticks = rememberTicks()
    fun turn(to: Int) {
        if (to != goal) ticks.light()
        goal = to
    }
    Question(
        t("app.library.goal"), t("app.library.goal.set.button"), { close(); set(goal) }, close, no = null, wide = 340.dp,
        more = { if (today.goal > 0) PlainButton(t("app.library.goal.drop.button"), colour = { quiet }) { close(); set(0) } }
    ) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(contentAlignment = Alignment.BottomCenter) {
                Dial(today, goal, ::turn)
                // The dial is open below: there stand its steps.
                Row(horizontalArrangement = Arrangement.spacedBy(22.dp)) {
                    RoundButton(Signs.MINUS, t("app.library.goal.less.spoken")) { turn(goalStep(goal, more = false)) }
                    RoundButton(Signs.PLUS, t("app.library.goal.more.spoken")) { turn(goalStep(goal, more = true)) }
                }
            }
            Words(goalText(Today(minutes = today.minutes, goal = goal)), sayLetters(14.5f), Modifier.padding(top = 10.dp), maxLines = 1) { quiet }
        }
    }
}

/** Radius of the dial, and the place of its middle in its box: below it is open and needs less room. */
private const val FACE = 100f
private const val MIDST = 130f

@Composable
private fun Dial(today: Today, goal: Int, turn: (Int) -> Unit) {
    val look = LocalLook.current
    Box(
        Modifier
            .size((MIDST * 2).dp, (MIDST + FACE * 0.76f + 10f).dp)
            .semantics { contentDescription = t("app.library.goal.dial.spoken", "time" to span(goal)); pieces(MOST_GOAL / 5, goal / 5 - 1) { turn((it + 1) * 5) } }
            .scrub(
                Finger(
                    tap = {}, holds = { at -> abs(hypot(at.x / density - MIDST, at.y / density - MIDST) - FACE) < 30f },
                    begin = { at -> turn(dialMinutes(shareUnder(at.x / density - MIDST, at.y / density - MIDST))) },
                    move = { at, _ -> turn(dialMinutes(shareUnder(at.x / density - MIDST, at.y / density - MIDST))) },
                    follows = { _, _ -> false },
                )
            )
    ) {
        val measurer = rememberTextMeasurer(4)
        Spacer(Modifier.fillMaxSize().drawBehind {
            val c = look.now
            val r = FACE * density
            val midst = MIDST * density
            fun at(degrees: Float, out: Float = 0f): Offset {
                val angle = degrees / 180 * PI
                val far = r + out * density
                return Offset((midst + far * sin(angle)).toFloat(), (midst - far * cos(angle)).toFloat())
            }
            fun arc(from: Float, to: Float, colour: Color, wide: Float) =
                drawArc(colour, from - 90f, to - from, false, Offset(midst - r, midst - r), Size(r * 2, r * 2), style = Stroke(wide * density, cap = StrokeCap.Round))
            arc(-DIAL, DIAL, c.faint(0.45f), 1.4f)
            for (step in 0..MOST_GOAL / 15) dialAngle(step * 15f).let { drawLine(c.faint(0.7f), at(it, 8f), at(it, if (step % 4 == 0) 14f else 11f), 1.2f * density) }
            // The whole hours have their numbers.
            for (hours in 1..MOST_GOAL / 60) {
                val words = measurer.measure("$hours", figureLetters(16f), maxLines = 1)
                drawText(words, c.quiet, at(dialAngle(hours * 60f), 23f) - Offset(words.size.width / 2f, words.size.height / 2f))
            }
            if (today.minutes > 0) arc(-DIAL, dialAngle(today.minutes.toFloat()).coerceAtLeast(-DIAL + 1f), c.lamp, 4.4f)
            val lamp = at(dialAngle(goal.toFloat()))
            if (c.eink) drawCircle(c.shelf, 13f * density, lamp) else drawCircle(c.title.copy(alpha = 0.2f), 18f * density, lamp)
            drawCircle(c.title, 9f * density, lamp)
        })
        Column(Modifier.padding(top = (MIDST - 34f).dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Words(span(goal), figureLetters(42f), maxLines = 1, softWrap = false) { title }
            Words(t("app.library.goal.per.day"), sayLetters(14f), maxLines = 1) { quiet }
        }
    }
}
