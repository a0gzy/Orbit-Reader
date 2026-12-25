package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.reader.Fonts
import dev.orbit.reader.reader.countWords
import dev.orbit.reader.reader.pageLook
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/** What the slider starts with when the reader first sets a speed, and how far it goes. */
internal const val DEFAULT_AUTO_SPEED = 220
const val AUTO_SLIDER_END = 600

/** Automatic reading: how fast, shown by a lamp that reads some lines at this speed, and what happens at the end of a chapter. */
@Composable
internal fun AutoPart(settings: Settings, opened: Opened, place: Place) {
    val pace = opened.pace ?: DEFAULT_AUTO_SPEED
    val speed = settings.autoSpeed(pace)
    var again by remember { mutableIntStateOf(0) }
    val lines = when {
        place.room == Room.Low -> 3
        place.beside -> if (place.lying) 7 else 10
        else -> 5
    }
    Column(verticalArrangement = Arrangement.spacedBy(26.dp)) {
        ReadingLamp(settings, opened.sample, speed, lines, again) { again++ }
        AutoControls(settings, pace, place.inner >= 620.dp) { again++ }
    }
}

/** The controls alone, for the drawer over an open book. Large figures tell what is set, so the sliders under them need no words of their own. */
@Composable
internal fun AutoControls(settings: Settings, pace: Int, two: Boolean, changed: () -> Unit = {}) {
    val speed = settings.autoSpeed(pace)
    val seconds = settings.autoEndSeconds
    Twins(
        two,
        listOf(
            { Figure(speedTold(speed), speed) },
            {
                Pick(listOf(true to t("app.settings.auto.pace"), false to t("app.settings.auto.own")), settings.autoFollowsPace) { follows ->
                    if (follows != settings.autoFollowsPace) settings.chooseAutoSpeed(if (follows) null else (pace / 10f).roundToInt() * 10)
                    changed()
                }
            },
            {
                Opening(!settings.autoFollowsPace) {
                    Slide(t("app.settings.auto.speed.spoken"), speedTold(speed), speed.toFloat(), speeds(speed), Modifier.padding(top = 8.dp), holds = { if (!it) changed() }, head = false) {
                        settings.chooseAutoSpeed(it.roundToInt())
                    }
                }
            },
            {
                Toggle(
                    t("app.settings.auto.lamp"), settings.autoLamp && !settings.eink, Modifier.padding(top = 10.dp),
                    hint = if (settings.eink) t("app.settings.auto.lamp.hint.eink") else t("app.settings.auto.lamp.hint"), enabled = !settings.eink,
                ) { settings.autoLamp = it }
            },
        ),
        listOf(
            {
                if (settings.autoEndByPace) Figure(t("app.settings.auto.end")) else Figure(many("app.settings.auto.end.seconds", seconds), seconds)
            },
            { Pick(listOf(true to t("app.settings.auto.end.finish"), false to t("app.settings.auto.end.wait")), settings.autoEndByPace) { settings.autoEndByPace = it } },
            {
                Opening(!settings.autoEndByPace) {
                    Slide(
                        t("app.settings.auto.wait.spoken"), t("app.settings.auto.wait.seconds.spoken", "n" to seconds), seconds.toFloat(), WAITS, Modifier.padding(top = 8.dp), head = false,
                    ) { settings.autoEndSeconds = it.roundToInt() }
                }
            },
        ),
    )
}

/** A phrase with the number in it drawn large, or the words alone where nothing is counted. */
@Composable
private fun Figure(phrase: String, count: Int? = null) = Row(Modifier.padding(bottom = 10.dp), verticalAlignment = Alignment.Bottom) {
    if (count == null) return@Row Words(phrase, sayLetters(15f), Modifier.padding(bottom = 7.dp))
    val (before, number, after) = apart(phrase, count)
    if (before.isNotEmpty()) Words(before, sayLetters(15f), Modifier.padding(end = 9.dp, bottom = 7.dp)) { quiet }
    Words(number, figureLetters(44f), maxLines = 1, softWrap = false) { title }
    if (after.isNotEmpty()) Words(after, sayLetters(15f), Modifier.padding(start = 9.dp, bottom = 7.dp)) { quiet }
}

private fun speeds(now: Int) = Steps(Settings.MIN_AUTO_SPEED.toFloat(), AUTO_SLIDER_END.coerceAtLeast(now).toFloat(), 10f, DEFAULT_AUTO_SPEED.toFloat())
private val WAITS = Steps(0f, 60f, 1f, 5f)

/** Milliseconds a line of so many words takes at this speed; a line of one short word is no flash. */
internal fun lineMillis(words: Int, speed: Int): Int = (words.coerceAtLeast(1) * 60_000f / speed.coerceAtLeast(1)).roundToInt().coerceAtLeast(250)

/** A few lines of the book in which the lamp goes along at the speed that is set, once; then it rests. A press lets it go once more. */
@Composable
private fun ReadingLamp(settings: Settings, sample: Sample?, speed: Int, lines: Int, again: Int, restart: () -> Unit) {
    val look = LocalLook.current
    val page = pageLook(settings)
    val follows = settings.readerTheme == ReaderTheme.App && !settings.eink
    val measurer = rememberTextMeasurer(2)
    val density = LocalDensity.current
    val way = remember { Animatable(0f) }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val side = 26.dp
        val room = with(density) { (maxWidth - side * 2).roundToPx() }.coerceAtLeast(1)
        val text = remember(sample, settings.font, settings.fontSize, lines, room, density, measurer) {
            sample?.let {
                // The letters of the page, only not so large that nothing of a line would be left.
                val size = settings.fontSize.coerceAtMost(26f)
                val letters = TextStyle(fontFamily = FontFamily(Fonts.typeface(settings.font)), fontSize = size.sp, lineHeight = (size * 1.62f).sp)
                measurer.measure(it.text.replace("\n\n", " "), letters, TextOverflow.Clip, maxLines = lines, constraints = Constraints(maxWidth = room))
            }
        }
        val high = with(density) { ((text?.let { it.getLineBottom(it.lineCount - 1) } ?: (29.sp.toPx() * lines))).toDp() } + 40.dp
        // At which line it is, and how far in it: 1.4 is a little less than the half of the second one.
        LaunchedEffect(text, speed, again) {
            if (text == null || look.still) return@LaunchedEffect way.snapTo(0f).let {}
            way.snapTo(0f)
            delay(350)
            for (line in 0 until text.lineCount) way.animateTo(line + 1f, tween(lineMillis(text.wordsIn(line), speed), easing = LinearEasing))
            delay(600)
            way.snapTo(0f)
        }
        val shape = RoundedCornerShape(20.dp)
        Spacer(
            Modifier.fillMaxWidth().height(high).clip(shape)
                .clickable(remember { MutableInteractionSource() }, null, onClickLabel = t("app.settings.auto.again.spoken"), role = Role.Image, onClick = restart)
                .semantics { contentDescription = t("app.settings.auto.sample.spoken", "speed" to speedTold(speed)) }
                .drawBehind {
                    val c = look.now
                    val paper = if (follows) c.page else page.paper
                    val ink = if (follows) c.print else page.ink
                    drawRect(paper)
                    val at = way.value
                    val line = at.toInt()
                    if (text != null) {
                        val from = Offset(side.toPx(), 20.dp.toPx())
                        drawText(text, ink.copy(alpha = if (c.eink) 1f else 0.42f), from)
                        if (line < text.lineCount && !c.eink) {
                            val top = text.getLineTop(line)
                            val foot = text.getLineBottom(line)
                            clipRect(0f, from.y + top, size.width, from.y + foot) { drawText(text, ink, from) }
                            val x = from.x + text.getLineLeft(line) + (text.getLineRight(line) - text.getLineLeft(line)) * (at - line)
                            val y = from.y + foot - 1.dp.toPx()
                            drawLine(c.lamp.copy(alpha = 0.5f), Offset(from.x, y), Offset(x, y), 1.6.dp.toPx())
                            drawCircle(c.lamp.copy(alpha = 0.12f), 13.dp.toPx(), Offset(x, y))
                            drawCircle(c.lamp.copy(alpha = 0.24f), 8.dp.toPx(), Offset(x, y))
                            drawCircle(c.lamp, 4.2.dp.toPx(), Offset(x, y))
                        }
                    }
                    drawRoundRect(if (c.eink) c.text else c.quiet.copy(alpha = 0.22f), cornerRadius = CornerRadius(20.dp.toPx()), style = Stroke(1.4.dp.toPx()))
                }
        )
    }
}

private fun TextLayoutResult.wordsIn(line: Int): Int = countWords(layoutInput.text.text, getLineStart(line), getLineEnd(line, visibleEnd = true))
