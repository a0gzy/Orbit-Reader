package dev.orbit.reader.reader

import android.graphics.Paint
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.mix
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sheet
import dev.orbit.reader.look.soft
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.ChapterName
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt
import kotlin.math.sign
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// The words of the strip: the minutes to the end of the chapter and of the book, the way back after a jump, the plate over the finger. A finger
// runs over hundreds of chapters, so what changes with it is only drawn: nothing of it is composed or laid out in such a frame but a new name.

private val toChapter get() = t("ui.to.chapter")
private val toBook get() = t("ui.to.book")
private val returning get() = t("app.reader.back.under.percent.short")

/** Beside a button for a finger the words begin after this. */
private const val AIR = 4f

// ---- The way back

/** The way back: how it is told, its percent, the words of the button, where the middle of it stands along the book, and half of its width. */
@Immutable
internal data class BackWords(val said: String, val percent: String, val seen: String, val s: Float, val lamp: Float, val half: Float)

/** How much of the way back is seen, and where it is under the line. Its place is reckoned once for each jump. */
@Stable
internal class Offer {
    val there = Animatable(0f)
    val at = Animatable(0f)
    private var side = 0f

    /** The words that are seen; while they go the last ones stay. */
    var words by mutableStateOf<BackWords?>(null)
        private set
    /** It can be pressed. */
    var on by mutableStateOf(false)
    val half: Float get() = words?.half ?: 0f

    suspend fun go(to: BackWords?, still: Boolean) {
        if (to == null) {
            if (still) there.snapTo(0f) else there.animateTo(0f, tween(130, easing = Out))
            return
        }
        val next = sign(to.s - to.lamp)
        // From one side of the lamp to the other it does not run through its percent.
        if (!still && there.value > 0.02f && next != side) there.animateTo(0f, tween(110, easing = Out))
        if (still || there.value <= 0.02f) at.snapTo(to.s)
        words = to
        side = next
        if (still) return there.snapTo(1f)
        coroutineScope {
            launch { at.animateTo(to.s, tween(320, easing = Out)) }
            launch { there.animateTo(1f, tween(260, easing = Out)) }
        }
    }
}

@Composable
internal fun rememberOffer(state: StripState, book: StripBook?, frame: StripFrame, back: Float?): Offer {
    val offer = remember(state) { Offer() }
    val words = if (back == null) null else rememberBackWords(book, frame, back, state.rest)
    // While the lamp is pulled the ring marks where it was taken, and not the place these words name.
    val offered = words.takeIf { !state.pulls }
    val still = LocalLook.current.still
    SideEffect { offer.on = offered != null }
    LaunchedEffect(offer, offered, still) { offer.go(offered, still) }
    return offer
}

private val backLetters get() = sayLetters(14f)

/** The whole sentence, or the percent alone where the sentence would lie on the percent of the lamp: small windows with large letters. */
@Composable
private fun rememberBackWords(book: StripBook?, frame: StripFrame, back: Float, rest: Float): BackWords? {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(4)
    // As the chapters lie when everything is at rest: the lamp still runs there, but the way back shall not run with it.
    val ranks = remember(book, frame) { book?.takeIf { it.count > 0 }?.let { Ranks(it.widths, frame.line.width, frame.measures) } }
    if (book == null || ranks == null) return null
    return remember(ranks, back, rest, density) {
        ranks.stand(Risen(book.chapter(rest)))
        fun written(whole: Boolean): BackWords {
            val seen = wayBackWords(book.share(back), book.share(rest), whole)
            val half = with(density) { measurer.measure(seen, backLetters, softWrap = false).size.width.toDp().value } / 2 + 25f
            val s = wayBackAt(ranks.s(back), ranks.s(rest), ranks.width, half, frame.beside(half), frame.backOver)
            return BackWords(wayBackWords(book.share(back), book.share(rest)), wayBackWords(book.share(back), book.share(rest), false), seen, s, ranks.s(rest), half)
        }
        written(true).takeIf { wayBackFits(ranks.s(back), ranks.s(rest), ranks.width, it.half, frame) } ?: written(false)
    }
}

internal fun wayBackFits(ring: Float, lamp: Float, width: Float, half: Float, frame: StripFrame): Boolean =
    abs(wayBackAt(ring, lamp, width, half, frame.beside(half), frame.backOver) - lamp) >= half + frame.percent * 0.95f + 2f

/** On a wide screen it stands under the ring at the old place, but beside the percent of the lamp, and lets that pass when it runs through here. */
@Composable
internal fun WayBack(scene: StripScene, offer: Offer, go: () -> Unit) {
    val words = offer.words ?: return
    val seen by remember(offer) { derivedStateOf { offer.on || offer.there.value > 0f } }
    if (!seen) return
    val frame = scene.frame
    // It reaches a little over the line: a finger that misses it there shall not land in another chapter.
    val over = 5f
    Box(
        Modifier
            .layout { measurable, constraints ->
                val it = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
                layout(it.width, it.height) {
                    val s = offer.at.value
                    val y = frame.backTop(s, words.half) - frame.mist - over
                    it.place((frame.line.x(s).dp.toPx() - it.width / 2).roundToInt(), y.dp.roundToPx())
                }
            }
            .graphicsLayer {
                val free = frame.beside(words.half)
                alpha = offer.there.value * soft(abs(scene.lamp() - offer.at.value), free - 30f, free - 3f)
            }
            .height(TOUCH)
            .clip(RoundedCornerShape(TOUCH / 2))
            .clickable(offer.on, role = Role.Button, onClick = go)
            .semantics { contentDescription = words.said }
            .padding(top = over.dp),
        contentAlignment = Alignment.TopCenter
    ) {
        Row(
            Modifier.height(BACK_HIGH.dp).ground(RoundedCornerShape((BACK_HIGH / 2).dp)) { if (eink) page else quiet.copy(alpha = 0.16f) }.padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Sign(Signs.RETURN, size = 18.dp) { text }
            Spacer(Modifier.width(7.dp))
            Words(words.seen, backLetters, maxLines = 1, softWrap = false)
        }
    }
}

/**
 * Elsewhere there is no room for a finger between the horizon and the minutes: there it stands in their row, written as they are, with
 * its percent in the place of a time. The ring on the horizon shows where it leads.
 */
@Composable
private fun RowBack(offer: Offer, frame: StripFrame, wide: Boolean, modifier: Modifier, go: () -> Unit) {
    val words = offer.words ?: return
    Row(
        modifier
            .graphicsLayer { alpha = offer.there.value }
            .clip(RoundedCornerShape(20.dp))
            .clickable(offer.on, role = Role.Button, onClick = go)
            .semantics { contentDescription = words.said }
            // A finger has the whole height of the row; the ground stands a little off the bar below it.
            .padding(vertical = 2.dp)
            .ground(RoundedCornerShape(18.dp)) { if (eink) page else quiet.copy(alpha = 0.14f) }
            .padding(start = 10.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Sign(Signs.RETURN, size = 19.dp) { soft }
        Spacer(Modifier.width(7.dp))
        if (wide) Words(words.said, sayLetters(15f), maxLines = 1, softWrap = false)
        else Column {
            Words(words.percent, figureLetters(frame.figures), maxLines = 1, softWrap = false) { title }
            Words(returning, sayLetters(frame.say, FontWeight.Medium), maxLines = 1, softWrap = false) { text }
        }
    }
}

// ---- The minutes

/** A figure that goes with the finger. Only its drawing asks for it. */
@Composable
private fun Running(figure: () -> Int?, frame: StripFrame, wide: Float, end: Boolean, colour: Night.() -> Color) {
    val look = LocalLook.current
    val strong = rememberFigures(figureLetters(20f))
    val letters = LocalDensity.current.fontScale
    val known = remember { Known() }
    Spacer(Modifier.size(wide.dp, (frame.figures * FIGURE_LINE * letters).dp).drawBehind {
        val words = known.of(figure() ?: return@drawBehind)
        with(strong) {
            write(words, if (end) size.width else 0f, size.height / 2, frame.figures.sp.toPx(), look.now.colour(), align = if (end) Paint.Align.RIGHT else Paint.Align.LEFT)
        }
    })
}

/** The last minutes in words. */
private class Known {
    private var minutes = -1
    private var words = ""
    fun of(now: Int): String {
        if (now != minutes) words = minutesShort(now)
        minutes = now
        return words
    }
}

/** To the end of the chapter and of the book, from the place under the finger while it pulls the lamp; outside of them the ways to the neighbour chapters. */
@Composable
internal fun BoxScope.Minutes(
    scene: StripScene?, state: StripState, frame: StripFrame, left: Pair<Int, Int>?, speed: Int, top: Float, /** So wide is the bar. */ bar: Float, offer: Offer, hands: StripHands,
) {
    val told = remember(scene, left, speed) {
        { if (scene != null && state.pulls) scene.aim()?.let { scene.book.minutesLeft(it.place, speed) } ?: left else left }
    }
    val count = scene?.book?.count ?: 0
    val chapter = scene?.book?.chapter(state.rest) ?: 0
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(8)
    val strong = rememberFigures(figureLetters(20f))
    fun say(words: String, letters: TextStyle) = with(density) { measurer.measure(words, letters, softWrap = false, maxLines = 1).size.width.toDp().value }
    fun figure(words: String) = strong.wide(words, frame.figures * density.fontScale)
    val small = sayLetters(frame.say, FontWeight.Medium)
    val (first, second, returns) = remember(frame, density, strong) { Triple(say(toChapter, small), say(toBook, small), say(returning, small)) }
    // Under a running finger the figures grow and shrink: their field has room for all of them.
    val longest = figure(longestTime())
    // The words need a little less height than a finger.
    val high = maxOf(frame.wordsHigh, TOUCH.value)
    val y = frame.wordsTop - top - (high - frame.wordsHigh) / 2

    // Where the way back finds room: in the middle between both, or between the first and the bar. On the smallest screens it takes the place of
    // the first for its while.
    val back = offer.words
    val from = frame.side + TOUCH.value + AIR + maxOf(first, figure(minutesShort(left?.first ?: 0)))
    val to = if (frame.beside) (frame.barLeft + frame.barRight - bar) / 2
    else frame.width - frame.sideEnd - TOUCH.value - AIR - maxOf(second, figure(minutesShort(left?.second ?: 0)))
    val sentence = if (back == null) 0f else say(back.said, sayLetters(15f)) + 50f
    val compact = if (back == null) 0f else maxOf(returns, figure(back.percent)) + 50f
    val whole = to - from >= sentence + 28f
    val narrow = to - from < compact + 10f
    val shown by remember(offer) { derivedStateOf { offer.on || offer.there.value > 0f } }
    val instead = narrow && !frame.roomy && shown

    val row = Modifier.offset(y = y.dp).height(high.dp)
    Row(row.align(Alignment.TopStart).padding(start = frame.side.dp), verticalAlignment = Alignment.CenterVertically) {
        RoundButton(Signs.BEFORE, t("app.reader.chapter.before"), Modifier.alpha(if (chapter > 0) 1f else 0.35f)) { hands.step(-1) }
        Left(
            { told()?.first }, left?.first, toChapter, { t("app.reader.left.chapter.spoken", "time" to it) }, frame, maxOf(first, longest), false, t("ui.contents"),
            { if (instead) 1f - offer.there.value else 1f }, !instead, hands.contents,
        )
    }
    Row(row.align(Alignment.TopEnd).padding(end = frame.sideEnd.dp), verticalAlignment = Alignment.CenterVertically) {
        Left(
            { told()?.second }, left?.second, toBook, { t("app.reader.left.book.spoken", "time" to it) }, frame, maxOf(second, longest), true, t("app.reader.statistics"),
            { 1f }, true, hands.statistics,
        )
        RoundButton(Signs.AFTER, t("app.reader.chapter.next"), Modifier.alpha(if (chapter + 1 < count) 1f else 0.35f)) { hands.step(+1) }
    }
    if (!frame.roomy && shown && back != null) {
        val wide = if (whole) sentence else compact
        val x = if (narrow) frame.side + TOUCH.value - 2f else (from + to - wide) / 2
        RowBack(offer, frame, whole, Modifier.offset(x.dp, y.dp).size(wide.dp, high.dp), hands.goBack)
    }
}

/** `words` stand under the time; `whole` is the sentence with it, for those who hear the page. */
@Composable
private fun Left(
    told: () -> Int?, rest: Int?, words: String, whole: (time: String) -> String, frame: StripFrame, wide: Float, end: Boolean, leads: String, seen: () -> Float,
    enabled: Boolean, open: () -> Unit,
) = Column(
    Modifier
        .graphicsLayer { alpha = seen() }
        .fillMaxHeight().clip(RoundedCornerShape(12.dp)).clickable(rest != null && enabled, onClickLabel = leads, role = Role.Button, onClick = open)
        .semantics { if (rest != null) contentDescription = whole(minutesShort(rest)) }
        .padding(horizontal = AIR.dp),
    verticalArrangement = Arrangement.Center, horizontalAlignment = if (end) Alignment.End else Alignment.Start
) {
    if (rest == null) return@Column
    Running(told, frame, wide, end) { title }
    Words(words, sayLetters(frame.say, FontWeight.Medium), maxLines = 1, softWrap = false) { quiet }
}

// ---- The plate over the finger

private val ANY_FIGURE = Regex("[0-9]")

/** What lies under the finger, in words, laid out for the plate. It is asked in every frame and changes only with the chapter or the percent. */
private class PlateWords(private val measurer: TextMeasurer, private val strong: Figures, private val plain: Figures, private val screen: Density, private val most: Float) {
    private var aim: Aim? = null
    private var tenths = -1
    private var minutes = -1
    private var number = ""
    private var line = ""
    private var flag = false
    private var name: TextLayoutResult? = null
    private var named = ""
    private val letters = screen.fontScale
    private val lineHigh = 14f * SANS_LINE * letters

    var wide = 0f
        private set
    var high = 0f
        private set

    /** It stays what it was last while it fades. */
    fun take(scene: StripScene, speed: Int) {
        val now = scene.aim() ?: return
        val book = scene.book
        val share = book.share(now.place)
        val left = if (now.what == What.Place) book.minutesLeft(now.place, speed)?.first ?: 0 else 0
        val old = aim
        val part = (share * 1000f).roundToInt()
        if (old != null && old.what == now.what && old.mark == now.mark && old.place.toInt() == now.place.toInt() && part == tenths && left == minutes) return
        aim = now
        tenths = part
        minutes = left
        val chapter = book.chapter(now.place)
        val own = book.names.getOrNull(chapter) ?: ChapterName("", "")
        val percent = exactPercent(share)
        line = when (now.what) {
            What.Chapter -> listed(book.minutes(chapter, speed).takeIf { it > 0 }?.let(::minutesShort), percent)
            What.Here -> listed(t("app.reader.plate.here"), percent)
            What.Back -> listed(t("app.reader.plate.was.here"), percent)
            What.Mark -> listed(t("app.reader.plate.mark"), own.number.takeIf { it.isNotEmpty() }?.let { t("app.reader.chapter.number.in", "n" to it) }, percent)
            What.Place -> listed(percent, left.takeIf { it > 0 }?.let { t("ui.more", "time" to minutesShort(it)) })
        }
        val mark = scene.flags.words.getOrNull(now.mark)
        flag = mark != null
        number = if (flag) "" else own.number
        lay(mark ?: own.name)
    }

    private fun lay(words: String) {
        val before = if (flag) 38f else if (number.isNotEmpty()) strong.wide(number, 34f * letters) + 13f else 0f
        if (words != named || name == null) {
            named = words
            // Only a new name is laid out: that happens once for a chapter.
            name = if (words.isEmpty()) null else measurer.measure(
                words, titleLetters(17.5f), TextOverflow.Ellipsis, softWrap = false, maxLines = 1,
                constraints = Constraints(maxWidth = ((most - 32f - 74f) * screen.density).roundToInt().coerceAtLeast(1)), density = screen,
            )
        }
        // As wide as if all figures were wide ones: the plate does not tremble while the percent runs.
        if (line != sizedFor) {
            sizedFor = line
            lineWide = plain.wide(line.replace(ANY_FIGURE, "0"), 14f * letters)
        }
        val nameWide = (name?.size?.width ?: 0) / screen.density
        nameHigh = (name?.size?.height ?: 0) / screen.density
        start = before
        wide = ceil((32f + before + maxOf(nameWide, lineWide)).coerceIn(150f, most))
        high = ceil(18f + maxOf(nameHigh + lineHigh, if (number.isEmpty()) 0f else 34f * FIGURE_LINE * letters))
    }

    private var sizedFor = ""
    private var lineWide = 0f

    /** Where the words begin behind the number, and how high the name is. */
    private var start = 0f
    private var nameHigh = 0f

    /** `seen`: so much of them, 0 to 1. */
    fun DrawScope.draw(c: Night, seen: Float) {
        if (seen <= 0f) return
        val dp = density
        val middle = size.height / 2
        if (flag) drawSign(Signs.FLAG, c.lamp.copy(alpha = seen), Offset(29f * dp, middle), 26f * dp, filled = true)
        else if (number.isNotEmpty()) with(strong) { write(number, 16f * dp, middle, 34f * letters * dp, mix(c.soft, c.lamp, 0.45f), seen, Paint.Align.LEFT) }
        val x = (16f + start) * dp
        val top = middle - (nameHigh + lineHigh) * dp / 2
        name?.let { drawText(it, c.title, Offset(x, top), alpha = seen) }
        with(plain) { write(line, x, top + (nameHigh + lineHigh / 2) * dp, 14f * letters * dp, c.quiet, seen, Paint.Align.LEFT) }
    }
}

/** The plate over the finger: number, name, minutes and percent of what it points at. */
@Composable
internal fun Plate(scene: StripScene, speed: Int) {
    val state = scene.state
    val frame = scene.frame
    val seen by remember(state) { derivedStateOf { state.plate.at > 0f } }
    if (!seen) return
    val look = LocalLook.current
    val eink = look.goal.eink
    val measurer = rememberTextMeasurer(8)
    val strong = rememberFigures(figureLetters(20f))
    val plain = rememberFigures(sayLetters(14f, FontWeight.Medium))
    val density = LocalDensity.current
    val words = remember(state, strong, plain, density, frame) { PlateWords(measurer, strong, plain, density, minOf(420f, frame.width - 24f)) }
    Spacer(
        Modifier
            .layout { measurable, constraints ->
                val it = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
                layout(it.width, it.height) {
                    val s = state.finger.coerceIn(0f, frame.line.width)
                    val edge = 10.dp.toPx() + it.width / 2
                    val x = frame.line.x(s).dp.toPx().coerceIn(edge, maxOf(frame.width.dp.toPx() - edge, edge))
                    val y = (frame.line.y(s) - frame.measures.rises - 30f + 6f * (1f - state.plate.at)).dp.toPx()
                    it.place((x - it.width / 2).roundToInt(), (y - it.height).roundToInt())
                }
            }
            // Its ground is a little ahead of its words, coming and going: they never stand between those of the page.
            .graphicsLayer { alpha = soft(state.plate.at, 0f, 0.7f) }
            .shadow(if (eink) 0.dp else 10.dp, RoundedCornerShape(16.dp))
            .sheet(RoundedCornerShape(16.dp))
            .layout { measurable, _ ->
                words.take(scene, speed)
                val it = measurable.measure(Constraints.fixed(words.wide.dp.roundToPx(), words.high.dp.roundToPx()))
                layout(it.width, it.height) { it.place(0, 0) }
            }
            .drawBehind {
                words.take(scene, speed)
                with(words) { draw(look.now, soft(state.plate.at, 0.2f, 0.95f)) }
            }
    )
}
