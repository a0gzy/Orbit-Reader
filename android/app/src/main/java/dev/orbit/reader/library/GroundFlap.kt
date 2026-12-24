package dev.orbit.reader.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.counted
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.roughDuration
import java.util.Locale
import kotlin.math.floor

// The flap of the jacket of a book that is pulled out: its name, how far it is, read it, about it. It unfolds with the cover, and it has
// the colours of the book and not those of the light.

/** "49 глав, 19 ч"; of a book that nobody has opened here yet how large its file is. */
internal fun lengthOf(book: Book, minutes: Int? = null): String = when {
    book.file != null -> String.format(Locale.forLanguageTag("ru"), "%.1f", book.file.size.toDouble() / 1_000_000) + "${NBSP}МБ"
    else -> listOfNotNull(
        if (book.chapters > 0) counted(book.chapters.toLong(), "глава", "главы", "глав") else null,
        minutes?.takeIf { it > 0 }?.let(::roughDuration),
    ).joinToString(", ")
}

/** Margins of the words on a flap. */
private const val FLAP_LEFT = 13f
private const val FLAP_RIGHT = 12f

/** The button is never lower than this: everything else gives way to it. */
internal const val FLAP_BUTTON = 38f

/** What stands on a flap from its top to its foot, reckoned before it is shown: nothing is squeezed, and what has no room is left out. */
internal class FlapPlan(
    val pad: Float, /** Over the buttons. */ val gap: Float,
    /** Letters of the state, 0 when it is not told: it stands under the spine, too. */ val state: Float, val length: Boolean, val author: Boolean,
    /** Letters and lines of the name. */ val name: Float, val lines: Int,
)

/** How high in dp everything is that may stand on a flap, with the letters as they are now. */
internal class FlapHeights(
    val button: Float, val state: (Float) -> Float, /** Zero for words that there are none. */ val length: Float, val author: Float,
    /** Lines and height of the name in letters of this size; null when a word of it is wider than the flap. */ val name: (Float) -> Pair<Int, Float>?,
)

/** Letters of the name, and what may stand beside them, from the best to the last way out: state, length, author. */
private val FLAP_WAYS: List<Pair<List<Float>, List<Triple<Boolean, Boolean, Boolean>>>> = listOf(
    listOf(23f, 21f, 19f) to listOf(Triple(true, true, true), Triple(true, true, false)),
    listOf(17f, 15.5f) to listOf(Triple(true, true, true), Triple(true, true, false)),
    listOf(17f, 15.5f) to listOf(Triple(true, false, false)),
    listOf(14f, 13f) to listOf(Triple(true, true, false), Triple(true, false, false), Triple(false, false, false)),
)

/** Between the name and what stands below it. */
private const val FLAP_AIR = 3f

/** `letters`: how much larger than usual the system shows words. */
internal fun flapPlan(high: Float, letters: Float, has: FlapHeights): FlapPlan {
    val tight = high < 165f
    val pad = if (high < 150f) 8f else if (tight) 9f else 12f
    val gap = if (high < 150f) 4f else if (tight) 5f else 8f
    val state = if (tight) 19f else 23f
    val free = high - pad * 2 - gap - maxOf(FLAP_BUTTON, has.button)
    for ((sizes, ways) in FLAP_WAYS) for (size in sizes) {
        val (lines, tall) = has.name(size) ?: continue
        for ((tellsState, tellsLength, tellsAuthor) in ways) {
            val rest = free - (if (tellsState) has.state(state) else 0f) - (if (tellsLength) has.length else 0f) - if (tellsAuthor) has.author else 0f
            if (tall + FLAP_AIR <= rest) return FlapPlan(pad, gap, if (tellsState) state else 0f, tellsLength && has.length > 0f, tellsAuthor && has.author > 0f, size, lines)
        }
    }
    // A name that is too long even so: as much of it as there is room for, and nothing else but the buttons.
    val size = FLAP_WAYS.last().first.last()
    return FlapPlan(pad, gap, 0f, length = false, author = false, name = size, lines = floor((free - FLAP_AIR) / (size * FLAP_LINE * letters)).toInt().coerceAtLeast(1))
}

/** From one line of a name on a flap to the next, and its lesser words. */
private const val FLAP_LINE = 1.14f
private const val LESSER = 13f

private fun flapName(size: Float) = titleLetters(size, FontWeight.Medium, size * FLAP_LINE)

/** Measures what may stand on a flap that is `inner` wide between its margins. */
private fun heightsOf(book: Book, length: String, inner: Float, measurer: TextMeasurer, density: Density, serif: SpineLetters): FlapHeights {
    val room = Constraints(maxWidth = (inner * density.density).toInt().coerceAtLeast(1))
    fun high(words: String, letters: TextStyle, lines: Int = 9) = measurer.measure(words, letters, constraints = room, maxLines = lines).size.height / density.density
    val longest = book.name.split(' ', NBSP[0]).maxOfOrNull(serif.width) ?: 0f
    return FlapHeights(
        button = high("Читать", sayLetters(15.5f, FontWeight.Bold), 1), state = { high("Не начата", figureLetters(it), 1) },
        length = if (length.isEmpty()) 0f else high(length, sayLetters(LESSER), 2), author = if (book.author.isEmpty()) 0f else 2f + high(book.author, sayLetters(LESSER), 1),
    ) { size ->
        // A little less than the room: letters are drawn a hair wider than they are measured.
        if (longest * size * density.fontScale > inner * 0.985f) null
        else measurer.measure(book.name, flapName(size), constraints = room).let { it.lineCount to it.size.height / density.density }
    }
}

/** Where the buttons of a flap lie: a press there belongs to them, and only a finger that goes on its way is one of the shelf. */
internal class FlapPlaces {
    var flap: LayoutCoordinates? = null
    val buttons = arrayOfNulls<LayoutCoordinates>(2)

    /** `x` and `y` in pixels from the upper left corner of the flap. */
    fun buttonAt(x: Float, y: Float): Boolean {
        val whole = flap?.takeIf { it.isAttached } ?: return false
        return buttons.any { it != null && it.isAttached && whole.localBoundingBoxOf(it, clipBounds = false).inflate(4f).contains(Offset(x, y)) }
    }
}

@Composable
internal fun BookFlap(frame: Frame, state: ShelfState, slot: RowSlot, art: SpineArt, hands: Hands, comes: Boolean, minutesOf: suspend (Book) -> Int?) {
    val density = LocalDensity.current
    val goal = LocalLook.current.goal
    val own = if (goal.eink) goal else art.own
    val book = slot.book
    val spine = slot.spine
    val pull = state.row.pull
    val grown = pull.grown(spine)
    val high = spine.high * grown
    val letters = density.fontScale
    val inner = pull.flap - FLAP_LEFT - FLAP_RIGHT
    LaunchedEffect(book.id, book.here) { if (book.here && book.id !in state.minutes) minutesOf(book)?.let { state.minutes[book.id] = it } }
    val length = lengthOf(book, state.minutes[book.id])
    val measurer = rememberTextMeasurer(0)
    val plan = remember(book.name, book.author, length, high, inner, density) {
        flapPlan(high, letters, heightsOf(book, length, inner, measurer, density, art.pens.letters.getValue(SpineFace.Serif)))
    }
    val places = remember { FlapPlaces() }
    DisposableEffect(state, slot.key) {
        state.flaps[slot.key] = places
        onDispose { if (state.flaps[slot.key] === places) state.flaps -= slot.key }
    }
    Column(
        Modifier
            .zIndex(2f)
            .graphicsLayer {
                val stand = state.stand(slot)
                val now = between(1f, grown, stand.out)
                translationX = (state.left(slot, frame, stand) + spine.wide * now + SPINE_HINGE * stand.out + spine.cover * now * stand.out) * density.density
                translationY = (frame.floor - high - state.over(slot, stand)) * density.density
                alpha = if (state.inTheAir(book.id) || state.carried?.key == slot.key) 0f else stand.out * (1f - stand.gap)
            }
            // It is as wide from the beginning as it will be, and comes out from under the cover.
            .drawWithContent { clipRect(right = size.width * state.stand(slot).out) { this@drawWithContent.drawContent() } }
            .size(pull.flap.dp, high.dp)
            .onPlaced { places.flap = it }
            .padding(start = FLAP_LEFT.dp, end = FLAP_RIGHT.dp, top = plan.pad.dp, bottom = plan.pad.dp)
    ) {
        // Whatever stands above, the buttons keep their height: they are measured first.
        Column(Modifier.weight(1f)) {
            Told(book.name, flapName(plan.name), own.title, plan.lines)
            if (plan.author) Told(book.author, sayLetters(LESSER), if (goal.eink) own.text else own.quiet, 1, Modifier.padding(top = 2.dp))
        }
        if (plan.state > 0f) Row(verticalAlignment = Alignment.CenterVertically) {
            val far = if (book.way == Way.Reading) "${progress(book.percent)}$NBSP%" else wayOf(book)
            Told(far, figureLetters(plan.state), own.text, 1, Modifier.weight(1f, fill = false))
            if (book.stars > 0) Stars(book.stars, own, plan.state * 0.78f)
            if (book.liked) Mark(Signs.HEART, own.soft, plan.state * 0.7f, Modifier.padding(start = 7.dp))
        }
        if (plan.length) Told(length, sayLetters(LESSER), own.quiet, 2)
        Spacer(Modifier.height(plan.gap.dp))
        FlapButtons(book, own, art.pens.smallLetters.width, inner, letters, comes, hands, places)
    }
}

/** Read it, and about it: both in words where there is room for them, or the second one as a sign. */
@Composable
private fun FlapButtons(book: Book, own: Night, width: (String) -> Float, inner: Float, letters: Float, comes: Boolean, hands: Hands, places: FlapPlaces) {
    val first = if (book.here) "Читать" else "Скачать"
    val about = "О${NBSP}книге"
    // Letters of the button are bold, a little wider than those that are measured.
    val long = width(first) * 1.04f * 15.5f * letters
    val fits = long + width(about) * 14.5f * letters + 28f + 4f + 16f <= inner
    val pad = if (fits || !book.here) 14f else ((inner - long - FLAP_BUTTON - 4f) / 2).coerceIn(7f, 14f)
    Row(Modifier.fillMaxWidth().heightIn(min = FLAP_BUTTON.dp), Arrangement.Start, Alignment.CenterVertically) {
        if (comes) Told("Скачивается…", sayLetters(15f), own.soft, 1)
        else BookButton(first, own, Modifier.onPlaced { places.buttons[0] = it }, pad = pad) { if (book.here) hands.read(book, null) else hands.fetch(book, false) }
        if (book.here) Row(
            Modifier
                .padding(start = 4.dp)
                .onPlaced { places.buttons[1] = it }
                .clip(RoundedCornerShape(19.dp))
                .clickable(role = Role.Button) { hands.about(book) }
                .defaultMinSize(minWidth = FLAP_BUTTON.dp, minHeight = FLAP_BUTTON.dp)
                .padding(horizontal = if (fits) 8.dp else 0.dp)
                .semantics { contentDescription = "О книге" },
            Arrangement.Center, Alignment.CenterVertically
        ) { if (fits) Told(about, sayLetters(14.5f), own.quiet, 1) else Mark(Signs.ABOUT, own.quiet, 23f, filled = false) }
    }
}

/** Words in a colour that belongs to a book. */
@Composable
internal fun Told(text: String, style: TextStyle, colour: Color, lines: Int, modifier: Modifier = Modifier) =
    BasicText(text, modifier, style.copy(color = colour), overflow = TextOverflow.Ellipsis, maxLines = lines)

/** A sign as large as it is meant, however little room there is beside it. */
@Composable
internal fun Mark(sign: String, colour: Color, size: Float, modifier: Modifier = Modifier, filled: Boolean = true) =
    Spacer(modifier.requiredSize(size.dp).drawBehind { drawSign(sign, colour, center, this.size.width, if (filled) 1.4f else 2f, filled) })

/** A figure and one star: five little ones nobody counts. */
@Composable
internal fun Stars(stars: Int, own: Night, size: Float, modifier: Modifier = Modifier) = Row(modifier.padding(start = 9.dp), verticalAlignment = Alignment.CenterVertically) {
    Told("$stars", figureLetters(size * 1.15f), own.soft, 1)
    Mark(Signs.STAR, own.soft, size * 0.86f, Modifier.padding(start = 2.dp))
}

/** The button of a book: its own lamp. */
@Composable
internal fun BookButton(words: String, own: Night, modifier: Modifier = Modifier, high: Float = FLAP_BUTTON, pad: Float = 14f, action: () -> Unit) = Row(
    modifier
        .clip(CircleShape)
        .drawBehind { drawRoundRect(own.lamp, cornerRadius = CornerRadius(size.height / 2)) }
        .clickable(role = Role.Button, onClick = action)
        .defaultMinSize(minHeight = high.dp)
        .padding(horizontal = pad.dp),
    Arrangement.Center, Alignment.CenterVertically
) { Told(words, sayLetters(15.5f, FontWeight.Bold), own.ink, 1) }
