package dev.orbit.reader.library

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.Tint
import dev.orbit.reader.look.between
import dev.orbit.reader.look.coverFilter
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.Cover
import dev.orbit.reader.stats.rememberCover
import kotlin.math.roundToInt

// The covers in the sky: the open book in its orbit and its neighbours, all of them made once in the size of the open one and moved, made
// smaller and dimmed while drawing.

/** Around a cover there is room for its shadow, or it would be cut off while the cover fades. */
private const val SHADE = 62f

private val EDGE = RoundedCornerShape(4.dp)

/** One cover on its way or at rest. What a finger does with it is known to the sky as a whole; here only those who hear the page can press it. */
@Composable
internal fun SkyCover(rider: Rider, frame: Frame, state: SkyState, press: () -> Float, said: String, does: String, act: () -> Unit, menu: (() -> Unit)?) {
    val look = LocalLook.current
    val book = rider.book
    val tint = LocalTints.current.of(book.id)
    val cover = rememberCover(book.coverPath, frame.cover.width.dp)
    val poster = rememberPoster(book, tint.night, needed = cover.picture == null && !cover.expected)
    val night = look.goal.dark
    val still = look.still
    // Read a moment later than the page is there, it comes up softly.
    val read = remember(book.coverPath) { Animatable(if (cover.expected && cover.picture == null && !still) 0f else 1f) }
    LaunchedEffect(cover) { if (cover.picture != null || !cover.expected) read.animateTo(1f, tween(if (still) 0 else 260, easing = Out)) }
    // Two shadows, a wide one and a near one: the edge at which one alone would end is seen on light paper.
    val shadow = if (look.goal.eink) Modifier else Modifier
        .dropShadow(EDGE, Shadow(44.dp, Color.Black.copy(alpha = if (night) 0.45f else 0.14f), offset = DpOffset(0.dp, 16.dp)))
        .dropShadow(EDGE, Shadow(18.dp, Color.Black.copy(alpha = if (night) 0.34f else 0.15f), offset = DpOffset(0.dp, 6.dp)))
    Box(
        Modifier
            .size((frame.cover.width + SHADE * 2).dp, (frame.cover.height + SHADE * 2).dp)
            .graphicsLayer {
                val there = state.where(rider, frame)
                val grown = frame.sizeOf(there.near).first / frame.cover.width * (1f - 0.02f * press()) * (0.96f + 0.04f * read.value)
                translationX = there.x * density - size.width / 2
                translationY = there.y * density - size.height / 2
                scaleX = grown
                scaleY = grown
                alpha = there.light * read.value * state.sunk * state.dawned(0.05f, 0.6f)
            }
            .padding(SHADE.dp)
    ) {
        Spacer(
            Modifier
                .fillMaxSize()
                .then(shadow)
                .clip(EDGE)
                .drawBehind {
                    val c = look.now
                    drawSkyCover(cover, tint, c, state.where(rider, frame).near, poster)
                    // Under a finger its edge lights up.
                    val pressed = press()
                    if (pressed > 0f) drawRoundRect(c.title.copy(alpha = 0.8f * pressed), cornerRadius = CornerRadius(4f * density), style = Stroke(4f * density))
                }
                .semantics(mergeDescendants = true) {
                    contentDescription = said
                    role = Role.Button
                    onClick(does) { act(); true }
                    if (menu != null) onLongClick(t("app.library.sky.menu.spoken")) { menu(); true }
                }
        )
    }
}

/**
 * A cover as it hangs in the sky, over the whole area that is drawn on: `near` is 1 for the open book, 0 for a neighbour. Whoever lets it fly
 * draws it with this too, so that nobody sees where the flight ends and the sky begins.
 */
internal fun DrawScope.drawSkyCover(cover: Cover, tint: Tint, c: Night, near: Float, poster: Poster) {
    // At night a light cover is a lamp of its own and is turned down; the neighbours stand a little in the dark.
    val veil = if (!c.dark || c.eink) 1f else tint.measure?.run { between(veil(open = false), veil(open = true), near) } ?: 1f
    val light = veil * if (c.eink) 1f else between(if (c.dark) 0.74f else 0.9f, 1f, near)
    drawRect(if (c.eink) c.room else if (c.dark) tint.night.floor else c.room)
    val picture = cover.picture
    if (picture != null) {
        // It fills the cover, whatever its own proportions are.
        val scale = maxOf(size.width / picture.width, size.height / picture.height)
        val wide = (size.width / scale).coerceAtMost(picture.width.toFloat())
        val high = (size.height / scale).coerceAtMost(picture.height.toFloat())
        drawImage(
            picture, IntOffset(((picture.width - wide) / 2).roundToInt(), ((picture.height - high) / 2).roundToInt()), IntSize(wide.roundToInt(), high.roundToInt()),
            IntOffset.Zero, IntSize(size.width.roundToInt(), size.height.roundToInt()), alpha = light, colorFilter = coverFilter(c.eink), filterQuality = FilterQuality.Medium
        )
    } else if (!cover.expected) poster(light, c)
    drawRoundRect(if (c.eink) c.text else tint.night.text.copy(alpha = 0.2f), cornerRadius = CornerRadius(4f * density), style = Stroke((if (c.eink) 3f else 2f) * density))
}

/** Where a cover is in this frame. */
internal fun SkyState.where(rider: Rider, frame: Frame): Aloft {
    val turn = round.turn
    val seat = rider.seat
    return when (rider.part) {
        Part.Rides -> frame.aloft(seat - round.pull, round.hand).let { if (seat == 0) it.copy(light = it.light * coverShown) else it }
        // Who has no seat any more goes from where it is, and who was on its way rides on meanwhile.
        Part.Leaves -> {
            val gone = (turn * 3f).coerceAtMost(1f)
            val there = frame.aloft(seat - round.pull + (if (seat < 0) -0.35f else if (seat > 0) 0.35f else 0f) * gone, round.hand)
            there.copy(light = there.light * (1f - gone) * if (seat == 0) coverShown else 1f)
        }
        Part.Comes -> {
            val come = if (seat == 0) ((turn - 0.25f) / 0.5f).coerceIn(0f, 1f) else Out.transform(((turn - 0.55f) / 0.45f).coerceIn(0f, 1f))
            if (seat == 0) frame.aloft(0f).copy(light = come * coverShown)
            else frame.aloft(seat + (if (seat < 0) -0.35f else 0.35f) * (1f - come)).let { it.copy(light = it.light * come) }
        }
    }
}
