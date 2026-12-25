package dev.orbit.reader.stats

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.layout.LastBaseline
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookMap
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.mix
import dev.orbit.reader.say.many
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** The chapter that is asked about. The orbit and the map share it, so both show the same one. */
@Stable
internal class ChapterCursor(map: BookMap, start: Int) {
    var scale by mutableStateOf(ChapterScale(map.words()))
        private set
    /** The chapter that is being read. */
    var home by mutableIntStateOf(map.chapter.toInt().coerceIn(map.chapters.indices))
        private set
    /** In chapters, 11.5 is the middle of the twelfth. It follows the finger: read it only while drawing. */
    var place by mutableFloatStateOf((if (start < 0) home else start) + 0.5f)
        private set
    /** Null while the map shows the chapter that is being read. */
    var chosen by mutableStateOf(start.takeIf { it >= 0 && it != home })
        private set
    val chapter: Int get() = chosen ?: home
    private var gliding: Job? = null
    /** A finger is on its way over the chapters. */
    private var held = false

    /**
     * News of the same book: read on elsewhere, or here in the meantime. What the reader has chosen, and what his finger is on, stays where it is;
     * a map that only shows his place goes along with it.
     */
    fun learn(map: BookMap) {
        val now = map.chapter.toInt().coerceIn(map.chapters.indices)
        val words = map.words()
        if (words.size != scale.count) {
            // Another text under the same name: the old places say nothing about it.
            gliding?.cancel()
            chosen = null
        }
        scale = ChapterScale(words)
        val at = if (held) scale.chapter(place) else chosen
        home = now
        chosen = at?.takeIf { it != now }
        if (at == null) {
            gliding?.cancel()
            place = now + 0.5f
        }
    }

    /** The finger is at this place. True when another chapter begins there. */
    fun follow(place: Float, still: Boolean): Boolean {
        gliding?.cancel()
        held = true
        val next = scale.chapter(place)
        val fresh = next != chapter
        // Paper of electronic ink is not redrawn for less than a chapter.
        this.place = if (still) next + 0.5f else place.coerceIn(0f, scale.count.toFloat())
        if (fresh) chosen = next.takeIf { it != home }
        return fresh
    }

    /** Slides to the middle of a chapter; what is said about it is there at once. */
    fun glide(scope: CoroutineScope, target: Int, still: Boolean) {
        gliding?.cancel()
        held = false
        val to = target.coerceIn(0, scale.count - 1)
        chosen = to.takeIf { it != home }
        if (still) {
            place = to + 0.5f
            return
        }
        gliding = scope.launch {
            animate(place, to + 0.5f, animationSpec = spring(stiffness = Spring.StiffnessMediumLow, visibilityThreshold = 0.002f)) { value, _ ->
                place = value.coerceIn(0f, scale.count.toFloat())
            }
        }
    }
}

/** Bound to the `book` and not to its numbers: news of the other devices come just when the page was opened, and may not take anything out of a hand. */
@Composable
internal fun rememberChapterCursor(map: BookMap, book: String = ""): ChapterCursor {
    val cursor = rememberSaveable(
        book, saver = Saver(save = { it.chosen ?: -1 }, restore = { ChapterCursor(map, if (it < map.chapters.size) it else -1) })
    ) { ChapterCursor(map, -1) }
    // Before anything on the page asks it.
    val known = remember(cursor) { arrayOf(map) }
    if (known[0] != map) {
        known[0] = map
        cursor.learn(map)
    }
    return cursor
}

/**
 * The book as a row of chapters, each as wide as it is long; what is read is lit. A finger that goes along
 * it leafs through the chapters. When there are too many for one row, the small one below holds the whole
 * book and the wide one above it shows what stands in the window, lit from there: the finger lies below
 * what it chooses and never covers it.
 */
@Composable
internal fun ChapterMap(
    map: BookMap,
    /** Opens the book at the beginning of a chapter; null when it cannot be opened from here. */
    onRead: ((Int) -> Unit)?,
    modifier: Modifier = Modifier,
    cursor: ChapterCursor = rememberChapterCursor(map),
    /** How far the wide row may reach beyond the text on both sides, up to the edge of the screen. */
    bleed: Dp = 0.dp,
    /** Says what a finger can do here, until it was done once. */
    hint: Boolean = false,
) {
    if (map.chapters.isEmpty()) return
    val tones = rememberTones()
    val names = remember(map) { map.names() }
    val scope = rememberCoroutineScope()
    val go = { chapter: Int -> cursor.glide(scope, chapter, tones.eink) }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val room = constraints.maxWidth.toFloat()
        Section(t("app.charts.map"), aside = { if (cursor.chosen != null) MapHome(tones) { go(cursor.home) } }) {
            MapReading(map, names, cursor, tones, room)
            Spacer(Modifier.height(10.dp))
            MapRows(map, names, cursor, tones, scope, room, bleed)
            if (map.chapters.size > 1) MapSteps(map, chapterCount(names), cursor, onRead, hint, go)
        }
    }
}

/** The way back to where the reader is; it stands there only while another chapter is chosen, and takes no more room than the heading. */
@Composable
private fun MapHome(tones: BookTones, home: () -> Unit) {
    Row(
        Modifier
            .offset(x = 10.dp)
            .height(34.dp)
            .clip(RoundedCornerShape(TOUCH_ROUND))
            .clickable(role = Role.Button, onClick = home)
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Canvas(Modifier.size(18.dp)) { drawLamp(center, 4.5f.dp.toPx(), tones.glow, tones.inks) }
        Spacer(Modifier.width(6.dp))
        Text(
            if (LocalDensity.current.fontScale > 1.3f) t("app.charts.map.home.button.short") else t("app.charts.map.home.button"),
            style = MaterialTheme.typography.labelLarge, color = tones.inks.link, maxLines = 1
        )
    }
}

/** The number of the chapter, its name, and what it costs to read it or to get there. */
@Composable
private fun MapReading(map: BookMap, names: List<ChapterName>, cursor: ChapterCursor, tones: BookTones, room: Float) {
    val chapter = cursor.chapter
    val name = names[chapter]
    val (first, second) = remember(map, chapter) { chapterLines(map, chapter, name.name) }
    val type = MaterialTheme.typography
    val density = LocalDensity.current
    val large = density.fontScale > 1.3f
    val named = bookStyle(22)
    val measurer = rememberTextMeasurer(0)
    val lines = remember(names, room, named, density) {
        // The longest names tell whether any of them needs a second line.
        val most = names.map { it.name }.sortedByDescending { it.length }.take(4).maxOf { measurer.measure(it, named, softWrap = false, maxLines = 1).size.width }
        if (most > room - with(density) { 104.dp.toPx() }) 2 else 1
    }
    val under = if (large) 2 else 1
    // As high as the longest reading, or everything below would jump under the finger.
    val height = with(density) { named.lineHeight.toDp() * lines + type.bodyMedium.lineHeight.toDp() * under } +
        if (lines == 1 || large) 16.dp else 8.dp
    Box(Modifier.fillMaxWidth().heightIn(min = height), contentAlignment = Alignment.BottomStart) {
        Row {
            if (name.number.isNotEmpty()) {
                Text(
                    name.number, Modifier.alignBy(LastBaseline),
                    style = figureStyle(if (large) 56 else 74, if (cursor.chosen == null) tones.glow else tones.text), maxLines = 1, softWrap = false
                )
                Spacer(Modifier.width(14.dp))
            }
            Column(Modifier.weight(1f).alignBy(LastBaseline)) {
                Text(first, style = named, maxLines = lines, overflow = TextOverflow.Ellipsis)
                Text(second, style = type.bodyMedium, color = tones.quiet, maxLines = under, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** What is said about a chapter: its name, or its length when it has none, and where it is from here. */
internal fun chapterLines(map: BookMap, chapter: Int, name: String): Pair<String, String> {
    val count = map.chapters[chapter].words.toLong()
    val speed = map.wordsPerMinute
    val minutes = readingMinutes(count, speed)
    val length = if (minutes > 0) saidTogether(listOf(duration(minutes * 60.0), words(count))) else words(count)
    val here = map.chapter.toInt()
    val finished = here == map.chapters.lastIndex && map.within >= 0.995f
    val state = when {
        chapter < here || finished -> t("app.charts.map.chapter.finished.in")
        chapter == here -> {
            val left = readingMinutes(map.wordsLeftHere(), speed)
            if (map.within <= 0f || left <= 0) "" else return (name.ifEmpty { length }) to
                t("app.charts.map.chapter.left.in", "left" to if (minutes < 60) "$left" else duration(left * 60.0), "time" to duration(minutes * 60.0))
        }
        else -> readingMinutes(map.wordsUntil(chapter), speed).let { if (it > 0) t("app.charts.map.chapter.until.in", "time" to roughDuration(it)) else "" }
    }
    return if (name.isEmpty()) length to state else name to listOf(length, state).filter { it.isNotEmpty() }.joinToString(DOT)
}

/** One chapter back or on, and the way into the chosen one; while none is chosen, how many there are. */
@Composable
private fun MapSteps(map: BookMap, count: Int, cursor: ChapterCursor, onRead: ((Int) -> Unit)?, hint: Boolean, go: (Int) -> Unit) {
    val chapter = cursor.chapter
    Row(
        Modifier.fillMaxWidth().padding(top = 6.dp).heightIn(min = 52.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically
    ) {
        Step(-1, t("app.charts.map.before.spoken"), Modifier.offset(x = (-14).dp), if (chapter > 0) ({ go(chapter - 1) }) else null)
        Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
            if (cursor.chosen != null && onRead != null) {
                SoftButton(if (LocalDensity.current.fontScale > 1.3f) t("app.charts.map.read.button.short") else t("app.charts.map.read.button"), high = 46.dp) { onRead(chapter) }
            } else if (hint && cursor.chosen == null) Hint(t("app.charts.map.hint"))
            else {
                Text(
                    saidTogether(listOf(many("ui.chapters", count), bookmarksTold(map.chapters.sumOf { it.bookmarks.toLong() }))),
                    style = MaterialTheme.typography.bodyMedium, color = LocalInks.current.quiet, textAlign = TextAlign.Center
                )
            }
        }
        Step(1, t("app.charts.map.after.spoken"), Modifier.offset(x = 14.dp), if (chapter < cursor.scale.count - 1) ({ go(chapter + 1) }) else null)
    }
}

/** "3 закладки", and nothing where there are none. */
private fun bookmarksTold(count: Long): String = if (count > 0) many("ui.bookmarks", count) else ""

@Composable
private fun MapRows(
    map: BookMap, names: List<ChapterName>, cursor: ChapterCursor, tones: BookTones, scope: CoroutineScope, room: Float, bleed: Dp,
) {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(0)
    val figures = figureStyle(19)
    val axis = axisStyle()
    val painter = remember(cursor, map, names, tones, room, density, measurer, figures, axis) {
        ChapterMapPainter(map, names, cursor, tones, room, density, measurer, figures, axis)
    }
    val row = painter.row
    val ticks = rememberTicks()
    // The chapters rise from the place of the reader to both sides when the page opens.
    val risen = remember { Animatable(if (tones.eink) 1f else 0f) }
    LaunchedEffect(Unit) { risen.animateTo(1f, arriving()) }
    val chapters = map.chapters.size
    // On which row the finger is, and how far it has pushed the wide one.
    val push = remember { RowPush() }
    fun PointerInputScope.placeAt(x: Float) = (x - (size.width - room) / 2).let { if (row.whole) row.placeAt(it) else cursor.scale.place(it / room) }
    Canvas(
        Modifier
            .bleed(if (row.whole) 0.dp else bleed)
            .height(with(density) { painter.height.toDp() })
            .graphicsLayer()
            // Only the row that is dragged from edge to edge: the system grants a page very little of this.
            .systemGestureExclusion { place -> Rect(0f, painter.border, place.size.width.toFloat(), place.size.height.toFloat()) }
            .semantics {
                val chapter = cursor.chapter
                contentDescription = t("app.charts.map")
                val (first, second) = chapterLines(map, chapter, names[chapter].name)
                val number = names[chapter].number
                stateDescription = saidTogether(
                    listOf(if (number.isEmpty()) "" else t("app.charts.map.chapter.spoken", "n" to number), first, second, bookmarksTold(map.chapters[chapter].bookmarks.toLong()))
                )
                if (chapters > 1) {
                    progressBarRangeInfo = ProgressBarRangeInfo(chapter.toFloat(), 0f..(chapters - 1).toFloat(), chapters - 2)
                    setProgress { value ->
                        // One step of the screen reader is one chapter, however many there are.
                        val next = when {
                            value > chapter -> maxOf(chapter + 1, value.roundToInt())
                            value < chapter -> minOf(chapter - 1, value.roundToInt())
                            else -> chapter
                        }
                        cursor.glide(scope, next, tones.eink)
                        true
                    }
                }
            }
            .scrub(
                Finger(
                    tap = { touch ->
                        val side = (size.width - room) / 2
                        val place = if (row.whole || touch.y > painter.border) placeAt(touch.x) else row.placeAt(touch.x - side + row.push(cursor.place))
                        ticks.firm()
                        cursor.glide(scope, cursor.scale.chapter(place), tones.eink)
                    },
                    begin = {
                        push.along = row.whole || it.y > painter.border
                        push.far = row.push(cursor.place)
                    },
                    move = { touch, way ->
                        push.far = (push.far - way.x).coerceIn(0f, row.length - room)
                        if (cursor.follow(if (push.along) placeAt(touch.x) else row.placeFor(push.far), tones.eink)) ticks.light()
                    },
                    end = { _, speed ->
                        // The wide row runs on a little and stops at a whole chapter.
                        val place = if (push.along || tones.eink) cursor.place else row.placeFor(push.far - speed * 0.18f)
                        cursor.glide(scope, cursor.scale.chapter(place), tones.eink)
                    },
                )
            )
    ) {
        with(painter) { paint(risen.value) }
    }
}

private class RowPush {
    var along = false
    var far = 0f
}

/** Numbers of the chapters, each measured when it is first seen: hundreds at once would delay the page. */
private class ChapterNumbers(private val names: List<ChapterName>, private val measurer: TextMeasurer, private val style: TextStyle) {
    private val texts = arrayOfNulls<TextLayoutResult>(names.size)

    operator fun get(chapter: Int): TextLayoutResult? {
        val number = names[chapter].number
        if (number.isEmpty()) return null
        return texts[chapter] ?: measurer.measure(number, style, softWrap = false, maxLines = 1).also { texts[chapter] = it }
    }
}

/** Draws both rows. What does not change between two frames is made once and kept here. */
private class ChapterMapPainter(
    private val map: BookMap, names: List<ChapterName>, private val cursor: ChapterCursor, private val tones: BookTones,
    private val room: Float, density: Density, measurer: TextMeasurer, label: TextStyle, small: TextStyle,
) : Density by density {
    private val scale = cursor.scale
    private val open = cursor.home
    /** Where the reader is, in chapters and in the small row. */
    private val here = map.place
    private val lamp = scale.share(here) * room

    private val digit = measurer.measure("0", label).size
    private val numbers = ChapterNumbers(names, measurer, label)
    private val bold = ChapterNumbers(names, measurer, label.copy(fontSize = label.fontSize * 1.36f, lineHeight = label.lineHeight * 1.36f))
    private val marks = ChapterNumbers(names, measurer, small.copy(color = tones.quiet))

    val row: ChapterRow = run {
        val least = digit.width * names.maxOf { it.number.length }.coerceIn(2, 4) + 10.dp.toPx()
        ChapterRow(scale, map.words(), room, least, maxOf(40.dp.toPx(), least), maxOf(132.dp.toPx(), least))
    }

    // From the top: the wide row with room for the lifted chapter, the light, the small row, its numbers.
    private val head = if (row.whole) 9.dp.toPx() else 0f
    private val rise = 14.dp.toPx()
    private val foot = head + rise + maxOf((if (row.whole) 56.dp else 48.dp).toPx(), digit.height + 18.dp.toPx())
    private val sky = foot + 22.dp.toPx()
    private val tall = 26.dp.toPx()
    private val floor = sky + tall
    val height: Float = if (row.whole) foot + 6.dp.toPx() else floor + digit.height + 6.dp.toPx()
    /** Below it the finger is on the small row. */
    val border: Float = if (row.whole) 0f else foot + 9.dp.toPx()

    private val gap = 1.dp.toPx()
    private val corner = CornerRadius(PIECE_ROUND.toPx())
    private val pad = 5.dp.toPx()
    private val thin = Stroke(1.dp.toPx())
    private val thick = Stroke(2.dp.toPx())

    // The small row: a chapter is as wide and as high as it is long.
    /** Too many chapters to tell one from another. */
    private val dense = room / scale.count < 5.dp.toPx()
    private val lit = Path()
    private val unlit = Path()
    /** Bookmarks of the whole book, those that would lie on each other left out. */
    private val held = Path()
    /** Chapters whose number stands below. */
    private val named: List<Int>
    private val beam = Path()
    private val ribbon = Path()
    private val light = Brush.verticalGradient(listOf(tones.edge.copy(alpha = 0.1f), tones.edge.copy(alpha = if (tones.dark) 0.62f else 0.4f)), foot, sky)
    /** What is read grows brighter towards the lamp; in the window all of it is lit. */
    private val way = Brush.horizontalGradient(listOf(mix(tones.read(0f), tones.ground, 0.25f), mix(tones.read(0.85f), tones.ground, 0.25f)), 0f, lamp.coerceAtLeast(1f))
    private val pale = mix(tones.rest(1), tones.ground, 0.2f)
    private val shown = mix(tones.rest(0), tones.underRest, 0.4f)
    private val grounds = List(scale.count) { if (it <= open) tones.read(if (open == 0) 1f else it / open.toFloat()) else tones.rest(it) }

    init {
        val words = map.words()
        // Not the longest one: a single giant would flatten all the others.
        val high = words.sorted()[((words.size - 1) * 0.92f).toInt()].coerceAtLeast(1)
        val between = if (dense) 0f else gap
        if (!row.whole) for (chapter in 0 until scale.count) {
            val left = scale.start(chapter) * room
            val right = scale.start(chapter + 1) * room - between
            val top = floor - tall * (0.34f + 0.66f * (words[chapter].toFloat() / high).coerceIn(0f, 1f))
            if (left < lamp) lit.addRect(Rect(left, top, minOf(right, lamp), floor))
            if (right > lamp) unlit.addRect(Rect(maxOf(left, lamp), top, right, floor))
        }
        var free = 0f
        for (chapter in 0 until scale.count) {
            val x = (scale.start(chapter) + scale.start(chapter + 1)) / 2 * room
            if (row.whole || map.chapters[chapter].bookmarks == 0u || x < free) continue
            held.ribbon(x - 1.5f.dp.toPx(), sky - 5.dp.toPx(), 3.dp.toPx(), 7.dp.toPx())
            free = x + 4.dp.toPx()
        }
        val step = listOf(5, 10, 20, 25, 50, 100, 200, 500).firstOrNull { it * room / scale.count >= 46.dp.toPx() } ?: 1000
        named = if (row.whole) emptyList() else roundChapters(names, step)
    }

    fun DrawScope.paint(risen: Float) {
        val side = (size.width - room) / 2
        translate(left = side) {
            wideRow(side, risen)
            if (!row.whole) {
                val push = row.push(cursor.place)
                val from = maxOf(-side, -push)
                val to = minOf(room + side, row.length - push)
                val left = scale.share(row.placeAt(push + from)) * room
                val right = scale.share(row.placeAt(push + to)) * room
                light(from, to, left, right, risen)
                scale(1f, risen, Offset(0f, floor)) { smallRow(left, right) }
                drawPath(held, tones.soft, alpha = risen)
                drawLamp(Offset(lamp, floor - tall * 0.32f), 4.5f.dp.toPx(), tones.glow, tones.inks, cut = true)
                for (index in named) {
                    val text = marks[index] ?: continue
                    val x = (scale.start(index) + scale.start(index + 1)) / 2 * room - text.size.width / 2f
                    drawText(text, topLeft = Offset(x.within(room - text.size.width), floor + 5.dp.toPx()))
                }
            }
        }
    }

    /** How far a chapter stands out: wholly when its middle is chosen, half at the border to the next one. */
    private fun lift(chapter: Int, place: Float): Float = (1f - abs(place - chapter - 0.5f)).coerceIn(0f, 1f).let { it * it * (3 - 2 * it) }

    /** The upper edge of a chapter; the open one always stands out a little. */
    private fun top(chapter: Int, near: Float): Float = head + rise * (1f - maxOf(near, if (chapter == open) 0.4f else 0f))

    /** Chapters with their numbers, the chosen one lifted out. */
    private fun DrawScope.wideRow(side: Float, risen: Float) {
        val place = cursor.place
        val push = row.push(place)
        val first = row.placeAt(push - side).toInt()
        val last = row.placeAt(push + room + side).toInt().coerceAtMost(scale.count - 1)
        val edge = row.x(here) - push
        val marked = here > 0f && risen == 1f
        clipRect(-side, 0f, room + side, size.height) {
            for (chapter in first..last) {
                val left = row.left(chapter) - push + gap
                val right = row.left(chapter + 1) - push - gap
                val near = lift(chapter, place)
                val there = (risen * 1.6f - (abs(chapter - cursor.chapter) * 0.08f).coerceAtMost(0.6f)).coerceIn(0f, 1f)
                val top = foot - (foot - top(chapter, near)) * there
                val split = if (chapter < open) right else if (chapter > open) left else edge.coerceIn(left, right)
                val space = right - left - 6.dp.toPx()
                val number = ((if (near > 0.5f) bold[chapter]?.takeIf { it.size.width <= space } else null) ?: numbers[chapter])
                    ?.takeIf { it.size.width <= space }
                // The edge of the light does not run through the number when there is room beside it.
                val need = if (number == null) 0f else number.size.width + pad * 2
                val beside = split > left + 3.dp.toPx() && split - left < need && right - split >= need
                val spot = Offset(if (beside) split + pad else left + pad, if (number == null) 0f else foot - number.size.height - 3.dp.toPx())
                if (split < right) part(chapter, left, right, top, split, right, near, false, number, spot, there)
                if (split > left) part(chapter, left, right, top, left, split, near, true, number, spot, there)
                if (there < 1f) continue
                for (index in 0 until map.chapters[chapter].bookmarks.toInt().coerceAtMost(3)) {
                    val x = right - (12 + index * 9).dp.toPx()
                    if (x <= left + 2.dp.toPx()) break
                    ribbon.rewind()
                    ribbon.ribbon(x, top, 6.dp.toPx(), 12.dp.toPx())
                    drawPath(ribbon, if (tones.eink && x < split) tones.ground else tones.soft)
                }
            }
            if (marked && !tones.eink) edge(edge, place, push)
        }
        // Without the small row the lamp stands on the open chapter.
        if (marked && row.whole) drawLamp(Offset(edge, top(open, lift(open, place))), 4.5f.dp.toPx(), tones.glow, tones.inks)
    }

    /** The read or the unread part of a chapter, between `from` and `to`; the number is seen on both. */
    private fun DrawScope.part(
        chapter: Int, left: Float, right: Float, top: Float, from: Float, to: Float, near: Float, read: Boolean,
        number: TextLayoutResult?, spot: Offset, alpha: Float,
    ) = clipRect(from, 0f, to, foot) {
        val at = Offset(left, top)
        val area = Size(right - left, foot - top)
        // The open chapter is raised and keeps its own colours; any other one lights up under the finger.
        val under = if (chapter == open) 0f else near
        if (read) {
            drawRoundRect(mix(grounds[chapter], tones.underRead, under), at, area, corner)
            if (number != null) drawText(number, if (tones.eink) tones.ground else mix(tones.onRead, tones.onUnder, under).copy(alpha = alpha), spot)
        } else {
            if (tones.eink) drawRoundRect(tones.text, at, area, corner, if (near > 0.5f) thick else thin)
            else drawRoundRect(if (chapter == open) tones.left else mix(grounds[chapter], tones.underRest, under), at, area, corner)
            if (number != null) drawText(number, tones.onRest.copy(alpha = if (tones.eink) alpha else (0.8f + 0.2f * near) * alpha), spot)
        }
    }

    /** The place of the reader in the open chapter; the line ends above a number it would run through. */
    private fun DrawScope.edge(x: Float, place: Float, push: Float) {
        val near = lift(open, place)
        val number = (if (near > 0.5f) bold[open] else null) ?: numbers[open]
        val from = row.left(open) - push + gap + pad
        val crossed = number != null && x > from - 2.dp.toPx() && x < from + number.size.width &&
            row.left(open + 1) - push - gap - x < number.size.width + pad * 2
        val end = if (crossed) foot - number.size.height - 4.dp.toPx() else foot
        drawLine(tones.glow, Offset(x, top(open, near)), Offset(x, end), 1.5f.dp.toPx())
    }

    private fun Path.ribbon(left: Float, top: Float, wide: Float, long: Float) {
        moveTo(left, top)
        lineTo(left + wide, top)
        lineTo(left + wide, top + long)
        lineTo(left + wide / 2, top + long - wide * 0.45f)
        lineTo(left, top + long)
        close()
    }

    /** From the window in the small row the light falls on the wide one. */
    private fun DrawScope.light(from: Float, to: Float, left: Float, right: Float, risen: Float) {
        val high = foot + 3.dp.toPx()
        val low = sky - 3.dp.toPx()
        if (tones.eink) {
            drawLine(tones.text, Offset(from, high), Offset(left, low), thin.width)
            drawLine(tones.text, Offset(to, high), Offset(right, low), thin.width)
            return
        }
        beam.rewind()
        beam.moveTo(from, high)
        beam.lineTo(to, high)
        beam.lineTo(right, low)
        beam.lineTo(left, low)
        beam.close()
        drawPath(beam, light, alpha = risen)
    }

    /** The whole book; what the wide row shows, from `left` to `right`, is brighter. */
    private fun DrawScope.smallRow(left: Float, right: Float) {
        if (tones.eink) {
            // Hundreds of outlines would be as black as what is read: then one frame for all of them.
            if (!dense) drawPath(unlit, tones.text, style = thin)
            else if (lamp < room) drawRect(tones.text, Offset(lamp, sky + 5.dp.toPx()), Size(room - lamp, tall - 5.dp.toPx()), style = thin)
            drawPath(lit, tones.text)
        } else {
            drawPath(unlit, pale)
            drawPath(lit, way)
            clipRect(left, 0f, right, floor) {
                drawPath(unlit, shown)
                drawPath(lit, tones.bar)
            }
        }
        val chosen = cursor.chosen
        if (chosen != null) {
            val middle = (scale.start(chosen) + scale.start(chosen + 1)) / 2 * room
            val half = maxOf((scale.start(chosen + 1) - scale.start(chosen)) * room, 2.5f.dp.toPx()) / 2
            drawRect(tones.title, Offset(middle - half, sky - 3.dp.toPx()), Size(half * 2, tall + 3.dp.toPx()))
        }
    }
}
