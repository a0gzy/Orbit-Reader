package dev.orbit.reader.reader

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.Went
import dev.orbit.reader.data.named
import dev.orbit.reader.data.wentTold
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Halo
import dev.orbit.reader.look.rememberHalo
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.fittingTitle
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.soft
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.ui.lockLabel

// The upper horizon shows the hours of the day. The lower one shows chapters.

internal data class ReadingDay(val speed: Int = 0, val hours: List<Boolean> = emptyList())

internal data class UpperFrame(val row: Float, val extra: Float, val height: Float, val speed: Boolean)

internal fun upperFrame(frame: StripFrame, covered: Covered, letters: Float, speed: Boolean): UpperFrame {
    val roomy = frame.width - covered.left - covered.right >= ROOMY
    val row = upperHigh(roomy, letters)
    val extra = if (speed && !roomy) 23f * letters else 0f
    val depth = (if (frame.height < 520f) 8f else frame.line.rise) + 22f + 17f * letters
    return UpperFrame(row, extra, covered.top + row + extra + depth, speed)
}

internal fun StripFrame.hourY(upper: UpperFrame, x: Float) =
    upper.height - 16f - (line.y(x - line.left) - crest) * if (height < 520f) 0.45f else 1f

internal fun StripFrame.hourStride(scale: Float) = if (line.width / 8 < 24f * scale) 6 else 3

private fun DrawScope.upperPlanet(frame: StripFrame, upper: UpperFrame, day: ReadingDay, hour: Float, c: Night, halo: Halo) {
    val line = frame.line
    val edge = Path()
    val crest = upper.height - 16f
    fun y(x: Float) = frame.hourY(upper, x)
    for (i in 0..64) {
        val x = frame.width * i / 64f
        if (i == 0) edge.moveTo(x, y(x)) else edge.lineTo(x, y(x))
    }
    val land = Path().apply { addPath(edge); lineTo(frame.width, 0f); lineTo(0f, 0f); close() }
    val step = line.width / 24
    val now = line.left + step * hour
    val lamp = Offset(now, y(now) + 3f)
    if (c.dark && !c.eink) with(halo) { draw(lamp, 16f, 112f, c.glow.copy(alpha = 0.16f)) }
    if (c.eink) drawPath(land, c.page)
    else drawPath(land, Brush.verticalGradient(listOf(c.landLow, c.landTop), endY = crest))
    drawPath(edge, if (c.eink) c.text else c.faint(0.42f), style = Stroke(1.1f))
    for (i in 0..24) {
        val x = line.left + step * i
        if (i % 3 == 0) drawLine(c.quiet, Offset(x, y(x)), Offset(x, y(x) + 4f), 1f)
        if (i < 24 && day.hours.getOrNull(i) == true) {
            drawLine(if (c.eink) c.text else c.readLast, Offset(x, y(x)), Offset(x + step, y(x + step)), 4f)
        }
    }
    drawPlace(c, lamp, 6f, true)
}

/** Where the place in the book is kept: on this device at once, in the clouds as the last round said. */
@Immutable
internal data class Kept(val sign: String, val words: String, /** Something has to be done, or the last round did not arrive. */ val wrong: Boolean = false)

/** `cloud`: the one that wants something, or whose round went wrong. */
internal fun kept(signedIn: Boolean, syncing: Boolean, refused: Boolean, went: Went?, cloud: CloudKind = CloudKind.DROPBOX): Kept = when {
    !signedIn -> Kept(Signs.CHECK, t("app.reader.kept.here"))
    syncing -> Kept(Signs.CLOUD, t("app.reader.kept.exchanging"))
    refused -> Kept(Signs.CLOUD_WRONG, t("cloud.refused", *named(cloud)), wrong = true)
    went == null -> Kept(Signs.CLOUD, t("app.reader.kept.here"))
    went.wrong -> Kept(Signs.CLOUD_WRONG, wentTold(went, cloud), wrong = true)
    else -> Kept(Signs.SYNCED, wentTold(went, cloud))
}

internal fun kept(cloud: Cloud): Kept = cloud.worst.let { kept(cloud.signedIn, cloud.syncing, it?.refused == true, cloud.went, it?.kind ?: CloudKind.DROPBOX) }

@Immutable
internal class UpperHands(
    val close: () -> Unit, val contents: () -> Unit, /** Exchanges now, and tells what the sign means where it stands without words. */ val exchange: () -> Unit,
    val mark: () -> Unit, val lock: () -> Unit, /** Everything else, and where its button stands. */ val more: (Rect) -> Unit,
)

/** Sizes for the name of a book on a phone, and that it has to stand in one line. */
private val SMALLER = listOf(19f to 1, 17.5f to 1, 16f to 1, 14.5f to 1, 13f to 1)

/** How high the line is under what the system covers: two rows of words, as large as the system wants them. */
internal fun upperHigh(roomy: Boolean, letters: Float): Float = maxOf(56f, ((if (roomy) 21f else 19f) * SERIF_LINE + 13.5f * SANS_LINE) * letters + 8f)

/** So much height a line of these letters takes, whatever smaller line is asked for: their tails would be cut off. */
internal const val SERIF_LINE = 1.53f
internal const val SANS_LINE = 1.34f
internal const val FIGURE_LINE = 1.2f

/** From here on the state of the exchange stands beside the name in words. */
internal const val ROOMY = 700f

/** Between the words and the edges of their field. */
private const val AIR = 4f

/** The sign of the exchange behind the name of a book on a phone, and its distance from it. */
private const val SIGN = 16f
private const val APART = 7f

/** The page underneath is cleared to the same height by [PageVeil]. */
@Composable
internal fun BoxScope.UpperLine(
    state: StripState, open: Boolean, covered: Covered, frame: StripFrame, upper: UpperFrame, day: ReadingDay, hour: Float,
    title: String, section: String, kept: Kept, marked: Boolean, lock: ScreenLock, hands: UpperHands,
) {
    val look = LocalLook.current
    val inside = frame.width - covered.left - covered.right
    val roomy = inside >= ROOMY
    val high = upper.row
    val halo = rememberHalo()
    val speed = t("ui.today.speed", "n" to (day.speed.takeIf { it > 0 } ?: "\u2014"))
    Box(
        Modifier
            .align(Alignment.TopCenter).fillMaxWidth().height(upper.height.dp)
            .graphicsLayer {
                translationY = (state.top.at - 1f) * size.height
                // The lines of the page have to be gone before these words come over them.
                alpha = soft(state.top.at, 0.2f, 0.8f)
            }
            .drawBehind {
                scale(density, Offset.Zero) { upperPlanet(frame, upper, day, hour, look.now, halo) }
            }
    ) {
        // Beside its buttons a press does nothing, and does not go through to the page either.
        Box(Modifier.fillMaxSize().deaf())
        val scale = LocalDensity.current.fontScale
        val stride = frame.hourStride(scale)
        val label = sayLetters(12f, FontWeight.Medium)
        for (i in 0..24 step stride) {
            val x = frame.line.left + frame.line.width * i / 24f
            val width = (24f * scale).coerceAtMost(frame.line.width * stride / 24f)
            val left = (x - width / 2).coerceIn(0f, frame.width - width)
            val top = frame.hourY(upper, x) - 5f - 17f * scale
            Words(i.toString(), label, Modifier.offset(left.dp, top.dp).width(width.dp), align = TextAlign.Center, maxLines = 1) { quiet }
        }
        if (upper.extra > 0f) Box(
            Modifier.fillMaxWidth().padding(top = (covered.top + high).dp, start = covered.left.dp, end = covered.right.dp).height(upper.extra.dp),
            contentAlignment = Alignment.Center
        ) { Words(speed, sayLetters(14f, FontWeight.Bold), maxLines = 1) { this.title } }
        Row(
            Modifier.fillMaxWidth().padding(top = covered.top.dp).height(high.dp).padding(start = frame.side.dp, end = frame.sideEnd.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            SignButton(Signs.BACK, t("app.reader.close.spoken"), action = hands.close) { text }
            if (roomy) {
                Names(title, titleLetters(21f, FontWeight.Normal), section, null, null, Modifier.weight(1f), hands.contents)
                if (upper.speed) Words(speed, sayLetters(15f, FontWeight.Bold), Modifier.widthIn(max = (inside * 0.29f).dp), maxLines = 1) { this.title }
                Row(
                    Modifier.height(TOUCH).clip(CircleShape).clickable(role = Role.Button, onClickLabel = t("app.cloud.now"), onClick = hands.exchange).padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Sign(kept.sign, size = 19.dp) { if (kept.wrong) wrong else quiet }
                    Spacer(Modifier.width(8.dp))
                    if (!upper.speed || inside >= 940f) Words(kept.words, sayLetters(13.5f, FontWeight.Medium), Modifier.widthIn(max = (inside * 0.23f).coerceAtMost(280f).dp), maxLines = 1) { quiet }
                }
            } else {
                // On a phone the name has the room that the buttons leave, and is made smaller before it is cut. Behind it stands the sign of the
                // exchange alone; when something is wrong there, its words take the place of the chapter.
                val room = frame.width - frame.side - frame.sideEnd - 4 * TOUCH.value
                val most = (room - 2 * AIR - APART - SIGN).coerceAtLeast(60f)
                val letters = fittingTitle(title, most.dp, SMALLER) { titleLetters(it, FontWeight.Normal) }.first
                Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.CenterStart) {
                    Names(title, letters, section, kept, kept.words.takeIf { kept.wrong }, Modifier.fillMaxWidth(), hands.contents)
                    val measurer = rememberTextMeasurer(2)
                    val density = LocalDensity.current
                    val ends = remember(title, letters, most, density) {
                        with(density) { measurer.measure(title, letters, maxLines = 1, softWrap = false).size.width.toDp().value }.coerceAtMost(most)
                    }
                    val x = (AIR + ends + APART + SIGN / 2 - TOUCH.value / 2).coerceIn(0f, (room - TOUCH.value).coerceAtLeast(0f))
                    Box(
                        Modifier
                            .offset(x = x.dp).width(TOUCH).fillMaxHeight().clip(RoundedCornerShape(16.dp))
                            .clickable(role = Role.Button, onClickLabel = t("app.cloud.now"), onClick = hands.exchange).semantics { contentDescription = kept.words }
                    )
                    // What is wrong can be pressed where it is written.
                    if (kept.wrong) Box(
                        Modifier.align(Alignment.BottomStart).fillMaxWidth().height(high.dp * 0.44f).clickable(role = Role.Button, onClickLabel = t("app.cloud.now"), onClick = hands.exchange)
                    )
                }
            }
            SignButton(Signs.FLAG, if (marked) t("ui.mark.off") else t("app.reader.mark.add.spoken"), filled = marked, action = hands.mark) { if (marked) lamp else quiet }
            SignButton(if (lock == ScreenLock.Free) Signs.SCREEN else Signs.HELD, lockLabel(lock), action = hands.lock) { if (lock == ScreenLock.Free) quiet else lamp }
            val at = remember { arrayOf(Rect.Zero) }
            SignButton(Signs.MORE, t("app.reader.more.spoken"), Modifier.onGloballyPositioned { at[0] = it.boundsInWindow() }, line = 2.8f, action = { hands.more(at[0]) }) { quiet }
        }
        if (!open) Box(Modifier.fillMaxSize().deaf())
    }
}

/** The name of the book and the chapter under it. `sign` stands behind the name; `wrong` are words that matter more now than the chapter. */
@Composable
private fun Names(title: String, letters: TextStyle, section: String, sign: Kept?, wrong: String?, modifier: Modifier, open: () -> Unit) = Column(
    modifier.clip(RoundedCornerShape(12.dp)).clickable(onClickLabel = t("ui.contents"), role = Role.Button, onClick = open).padding(horizontal = AIR.dp, vertical = 3.dp)
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Words(title, letters, Modifier.weight(1f, fill = false).semantics { heading() }, maxLines = 1) { this.title }
        if (sign != null) Sign(sign.sign, Modifier.padding(start = APART.dp), size = SIGN.dp) { if (sign.wrong) this.wrong else quiet }
    }
    Words(wrong ?: section, sayLetters(13.5f, FontWeight.Medium), maxLines = 1) { if (wrong != null) this.wrong else quiet }
}

/** A round button with a sign in a colour that tells its state. */
@Composable
internal fun SignButton(sign: String, label: String, modifier: Modifier = Modifier, filled: Boolean = false, line: Float = 2f, action: () -> Unit, colour: Night.() -> Color) =
    RoundPlace(label, modifier, action) { Sign(sign, size = 23.dp, line = line, filled = filled, colour = colour) }

@Composable
private fun RoundPlace(label: String, modifier: Modifier = Modifier, action: () -> Unit, content: @Composable () -> Unit) = Box(
    modifier.size(TOUCH).clip(CircleShape).clickable(role = Role.Button, onClick = action).semantics { contentDescription = label }, contentAlignment = Alignment.Center
) { content() }
