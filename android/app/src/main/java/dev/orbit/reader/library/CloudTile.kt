package dev.orbit.reader.library

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LampButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.coverFilter
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.DrawnCover
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.rememberCover

// One file of the folder in Dropbox, and the heads of the groups with their arcs. See CloudShelf.kt.

/** How it stands with a file. */
internal enum class FileState { New, Waiting, Coming, Failed, Here }

internal fun stateOf(one: CloudFile, fetches: Fetches): FileState = when {
    one.here != null -> FileState.Here
    one.book.id in fetches.coming -> FileState.Coming
    one.book.id in fetches.waiting -> FileState.Waiting
    one.book.id in fetches.failed -> FileState.Failed
    else -> FileState.New
}

/** The words for it beside its sign: short, for on a phone there is not much room. */
internal fun stateWords(state: FileState, size: ULong): String = when (state) {
    FileState.Coming -> t("app.cloud.file.coming")
    FileState.Waiting -> t("app.cloud.file.waiting")
    FileState.Here -> t("app.cloud.file.here")
    else -> megabytes(size)
}

/** The series, or the author: what tells a book from others of the same name. Its number stands before it, see [volumeOf]. */
internal fun originOf(book: Book): String = book.series.ifEmpty { book.author }

internal fun volumeOf(book: Book): String = if (book.series.isEmpty() || book.number.isEmpty()) "" else t("app.cloud.file.volume", "n" to book.number)

/** A book of the folder: a press on it reads it, and one on its sign only brings it. The cover stays clean, everything about it is said below. */
@Composable
internal fun FileTile(
    one: CloudFile,
    /** It stands among the new ones, with a sign to bring it; there it stays when it has come. */
    new: Boolean,
    /** Of its cover: the same for the whole grid. */
    wide: Dp, high: Dp,
    /** Its title and its cover are still on their way. */
    looking: Boolean, fetches: Fetches,
    /** Whether Dropbox lets us in. */
    able: Boolean, press: (CloudFile) -> Unit, modifier: Modifier = Modifier,
) {
    val book = one.book
    val state = stateOf(one, fetches)
    val trouble = fetches.failed[book.id].takeIf { state == FileState.Failed }
    val number = volumeOf(book)
    val origin = originOf(book)
    val here = state == FileState.Here
    val words = stateWords(state, one.file.size)
    val silent = remember { MutableInteractionSource() }
    val pressed by silent.collectIsPressedAsState()
    Column(
        // The words belong to the cover: a press on them does the same.
        modifier.fillMaxWidth().clickable(silent, null, role = Role.Button, onClickLabel = if (here) t("app.cloud.file.read.spoken") else t("app.cloud.file.fetch.read.spoken")) { press(one) }
            .semantics(mergeDescendants = true) { contentDescription = listOf(book.name, number, origin, words, trouble.orEmpty()).filter { it.isNotEmpty() }.joinToString(", ") }
    ) {
        FileCover(one, here, pressed, Modifier.fillMaxWidth().height(high))
        if (new) Row(Modifier.fillMaxWidth().padding(top = 7.dp).heightIn(min = 36.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).clearAndSetSemantics { }) {
                if (number.isNotEmpty()) Words(number, sayLetters(13f), maxLines = 1) { if (eink) text else soft }
                Words(words, sayLetters(13f), maxLines = 1) { if (state == FileState.Coming) lamp else quiet }
            }
            if (able || here) FileSign(state, { fetches.fetch(book) }) { fetches.drop(book) }
        } else Words(number.ifEmpty { megabytes(one.file.size) }, sayLetters(13f), Modifier.padding(top = 8.dp).clearAndSetSemantics { }, maxLines = 1) {
            if (eink) text else if (number.isEmpty()) quiet else soft
        }
        Column(Modifier.fillMaxWidth().padding(top = if (new) 4.dp else 1.dp).clearAndSetSemantics { }) {
            FileTitle(book.name, wide)
            if (origin.isNotEmpty()) Words(origin, sayLetters(12.5f, FontWeight.Medium), Modifier.padding(top = 1.dp), maxLines = 1) { quiet }
            else if (looking) Words(t("app.cloud.file.cover"), sayLetters(12.5f, FontWeight.Medium), Modifier.padding(top = 1.dp), maxLines = 1) { quiet }
            if (trouble != null) Words(trouble, sayLetters(12.5f), Modifier.padding(top = 3.dp), maxLines = 4) { wrong }
        }
    }
}

/** A title that is too long for three lines is written in smaller letters, for the end of it is what tells the books of a series from each other. */
@Composable
private fun FileTitle(name: String, wide: Dp) {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(2)
    val large = titleLetters(16.5f, line = 20f)
    val fits = remember(name, wide, density, measurer, large) {
        !measurer.measure(name, large, maxLines = 3, constraints = Constraints(maxWidth = with(density) { wide.roundToPx() }.coerceAtLeast(1))).hasVisualOverflow
    }
    Words(name, if (fits) large else titleLetters(14.5f, line = 17.5f), maxLines = 4)
}

/**
 * The cover, or a drawn one in the colours the book has on the shelf. What is not here lies in the dark, as in the library; it lights up under a finger,
 * and for good when it has come.
 */
@Composable
private fun FileCover(one: CloudFile, here: Boolean, pressed: Boolean, modifier: Modifier) = BoxWithConstraints(modifier) {
    val look = LocalLook.current
    val c = look.goal
    val shape = RoundedCornerShape(3.dp)
    val cover = rememberCover(one.book.coverPath, maxWidth)
    val tint = LocalTints.current.of(one.here ?: one.book.id)
    val full = if (c.eink || pressed) 1f else if (!here) (if (c.dark) 0.62f else 0.74f) else if (c.dark) tint.measure?.veil(false) ?: 0.92f else 1f
    val light = animateFloatAsState(full, if (look.still) snap() else if (pressed) answering() else turning(), label = "light")
    // By day a cover far from the light is pale, by night it is dark.
    val ground = Modifier.fillMaxSize().background(c.floor, shape)
    val picture = Modifier.fillMaxSize().graphicsLayer { alpha = light.value }
    Box(ground) {
        if (cover.picture != null) Image(cover.picture, null, picture.clip(shape), contentScale = ContentScale.Crop, colorFilter = coverFilter(c.eink))
        else if (!cover.expected) DrawnCover(one.book, picture.clip(shape), of = one.here ?: one.book.id)
    }
    Spacer(Modifier.fillMaxSize().border(1.dp, if (c.eink) c.text else c.text.copy(alpha = 0.18f), shape))
}

/**
 * The round sign beside the words of a new book: brings it and does not open it. While it waits a press takes the wish back; while it comes, a piece of
 * an orbit runs round it.
 */
@Composable
private fun FileSign(state: FileState, fetch: () -> Unit, drop: () -> Unit) {
    val look = LocalLook.current
    val label = when (state) {
        FileState.New -> t("app.cloud.file.fetch.spoken")
        FileState.Failed -> t("app.cloud.file.again.spoken")
        FileState.Waiting -> t("app.cloud.file.stop.spoken")
        FileState.Coming -> t("app.cloud.file.coming.spoken")
        FileState.Here -> t("app.cloud.file.here.spoken")
    }
    val act = if (state == FileState.Waiting) drop else if (state == FileState.New || state == FileState.Failed) fetch else null
    Box(
        Modifier
            .size(36.dp)
            .drawBehind {
                val c = look.now
                if (act == null) return@drawBehind
                val line = 1.dp.toPx()
                if (state != FileState.Waiting) drawCircle(if (c.eink) c.room else c.quiet.copy(alpha = 0.16f))
                if (c.eink || state == FileState.Waiting) drawCircle(if (c.eink) c.text else c.quiet.copy(alpha = 0.4f), size.width / 2 - line / 2, style = Stroke(line))
            }
            .clip(CircleShape)
            .then(if (act == null) Modifier else Modifier.clickable(onClickLabel = label, role = Role.Button, onClick = act))
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center
    ) {
        when (state) {
            FileState.New -> Sign(Signs.FETCH, size = 20.dp) { text }
            FileState.Failed -> Sign(Signs.TURN, size = 20.dp) { wrong }
            FileState.Waiting -> Sign(Signs.CROSS, size = 17.dp) { quiet }
            FileState.Coming -> Turning(26.dp, label)
            FileState.Here -> Sign(Signs.CHECK, size = 20.dp, line = 2.6f) { if (eink) text else soft }
        }
    }
}

/** A piece of an orbit that runs round as long as something is under way; still on e-ink, where it would only smear. */
@Composable
internal fun Turning(size: Dp, label: String) {
    val look = LocalLook.current
    val turn = if (look.still) null else rememberInfiniteTransition(label).animateFloat(0f, 360f, infiniteRepeatable(tween(1100, easing = LinearEasing), RepeatMode.Restart), label)
    Spacer(
        Modifier.size(size).semantics { contentDescription = label }.drawBehind {
            val c = look.now
            val line = 2.6.dp.toPx()
            val inset = Offset(line / 2, line / 2)
            val area = Size(this.size.width - line, this.size.height - line)
            drawArc(c.lamp.copy(alpha = if (c.eink) 0.3f else 0.2f), 0f, 360f, false, inset, area, style = Stroke(line))
            drawArc(c.lamp, (turn?.value ?: 0f) - 90f, 96f, false, inset, area, style = Stroke(line, cap = StrokeCap.Round))
        }
    )
}

// ---- The heads of the groups.

/** How far the arc over a group rises above its ends. */
private val RISE = 9.dp

/**
 * The name of a group and how many books it has, and under it the thin arc of an orbit, lit as far as `share` says; `dot` puts the lamp
 * at its end. What stands `beside` the name is `near` it on a wide screen, where the other edge is far away.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun GroupHead(
    name: String, count: Int, share: () -> Float, dot: Boolean, top: Dp = 0.dp, about: String = "", near: Boolean = false, beside: (@Composable () -> Unit)? = null,
) {
    val look = LocalLook.current
    val arc = remember { Path() }
    Column(Modifier.fillMaxWidth().padding(top = top)) {
        // With large letters the button goes below the name instead of squeezing it.
        FlowRow(
            Modifier.fillMaxWidth().heightIn(min = if (beside == null) 0.dp else 46.dp), if (near) Arrangement.spacedBy(28.dp) else Arrangement.SpaceBetween, Arrangement.spacedBy(6.dp),
            itemVerticalAlignment = Alignment.CenterVertically
        ) {
            Column {
                Row(Modifier.semantics(mergeDescendants = true) { heading() }) {
                    Words(name, figureLetters(25f), Modifier.alignByBaseline(), maxLines = 1)
                    Words("$count", figureLetters(25f), Modifier.alignByBaseline().padding(start = 9.dp), maxLines = 1) { quiet }
                }
                if (about.isNotEmpty()) Words(about, sayLetters(13.5f, FontWeight.Medium), maxLines = 2) { quiet }
            }
            beside?.invoke()
        }
        Spacer(
            Modifier.fillMaxWidth().padding(top = 8.dp).height(RISE + 5.dp).drawBehind {
                val c = look.now
                val low = RISE.toPx() + 2.dp.toPx()
                val rise = RISE.toPx()
                fun y(part: Float) = low - rise * 4f * part * (1f - part)
                fun draw(to: Float) {
                    arc.rewind()
                    arc.moveTo(0f, y(0f))
                    for (step in 1..32) (to * step / 32f).let { arc.lineTo(size.width * it, y(it)) }
                }
                draw(1f)
                drawPath(arc, if (c.eink) c.text else c.line.copy(alpha = 0.4f), style = Stroke(1.dp.toPx()))
                val lit = share().coerceIn(0f, 1f)
                if (lit <= 0f) return@drawBehind
                draw(lit)
                val colour = if (dot) c.lamp else c.soft.copy(alpha = if (c.eink) 1f else 0.7f)
                drawPath(arc, colour, style = Stroke((if (dot) 2.6f else 1.8f).dp.toPx(), cap = StrokeCap.Round))
                if (dot) Offset(size.width * lit, y(lit)).let { at ->
                    if (!c.eink) drawCircle(c.lamp, 9.dp.toPx(), at, alpha = 0.18f)
                    drawCircle(c.lamp, 4.5.dp.toPx(), at)
                }
            }
        )
    }
}

/** What the head of the new books tells: how many have come and how many have not while they come, and how much there is to bring before. */
internal fun fetchWords(asked: Int, came: Int, missed: Int, busy: Boolean, left: Int, size: ULong): String = when {
    busy || missed > 0 -> if (missed > 0) t("app.cloud.fetch.came.missed", "n" to came, "all" to asked, "missed" to missed) else t("app.cloud.fetch.came", "n" to came, "all" to asked)
    left == 0 -> t("app.cloud.fetch.none")
    else -> t("app.cloud.fetch.size", "size" to megabytes(size))
}

/** The new books of the folder and the one button of the page: bring all of them. While they come the arc tells how far it is. */
@Composable
internal fun NewHead(new: List<CloudFile>, fetches: Fetches, phone: Boolean, able: Boolean) {
    val still = LocalLook.current.still
    val busy = fetches.busy
    val missing = new.filter { it.here == null }
    val share = if (busy && fetches.asked > 0) fetches.came / fetches.asked.toFloat() else 0f
    val lit = remember { Animatable(share) }
    LaunchedEffect(share) { if (still) lit.snapTo(share) else lit.animateTo(share, turning()) }
    val about = fetchWords(fetches.asked, fetches.came, fetches.missed, busy, missing.size, missing.sumOf { it.file.size.toLong() }.toULong())
    // While something is coming the arc shows it from the first moment on; when nothing is left it is that of the books on the shelf.
    GroupHead(
        t("app.cloud.files.new"), new.size, { if (busy) lit.value.coerceAtLeast(0.012f) else if (missing.isEmpty()) 1f else 0f }, dot = busy, about = about, near = !phone
    ) {
        val left = missing.filter { it.book.id !in fetches.coming && it.book.id !in fetches.waiting }
        val words = if (left.size == 1) t("app.cloud.fetch.one") else if (left.size == new.size) t("app.cloud.fetch.all") else t("app.cloud.fetch.rest")
        when {
            !able -> {}
            fetches.waiting.isNotEmpty() -> SoftButton(t("app.cloud.fetch.stop"), sign = Signs.STOP, high = 46.dp) { fetches.stop() }
            left.isNotEmpty() -> LampButton(words, sign = Signs.FETCH, high = 46.dp, large = false) { for (one in left) fetches.fetch(one.book) }
        }
    }
}
