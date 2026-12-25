package dev.orbit.reader.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.ChapterName
import dev.orbit.reader.stats.NBSP

// The words about the open book: its name as large as there is room, who wrote it, the chapter under the lamp and what is left from there.

/** How the words about a book stand just now. */
internal class Telling(
    /** The lamp is at another place than the reader. */ val away: Boolean = false,
    /** A finger leads it: one chapter follows the other, and all have to be written alike. */ val led: Boolean = false,
    /** A finger lies on the words, 0 to 1. */ val press: () -> Float = { 0f },
    /** Tells where they stand; null for words that are on their way out. */ val places: Places? = null,
    val about: (() -> Unit)? = null,
)

/** Name, origin, chapter and minutes of a book. They stand still; when another book comes the old ones go and the new ones come. */
@Composable
internal fun SkyWords(book: Book, told: Told, frame: Frame, letters: SkyLetters, telling: Telling, light: () -> Float) {
    val box = frame.words
    val centred = frame.centred
    val name = rememberNamed(book.name, letters.wide, letters.names, ::nameLetters)
    val places = telling.places
    Column(
        Modifier
            .absoluteOffset(box.left.dp, box.top.dp)
            .size(box.width.dp, (box.height - letters.button - letters.lift - letters.gaps[3]).dp)
            .graphicsLayer { light().let { alpha = it * (1f - 0.3f * telling.press()); translationY = (1f - it) * 6f * density } },
        verticalArrangement = Arrangement.Bottom, horizontalAlignment = if (centred) Alignment.CenterHorizontally else Alignment.Start,
    ) {
        val leads = Modifier.semantics {
            heading()
            // What holds its words together is only for the eye.
            if (name.cut || '-' in book.name) contentDescription = book.name
            telling.about?.let { act -> onClick(t("ui.about")) { act(); true } }
        }
        Words(
            name.text, name.style, Modifier.width(letters.wide.dp).trimmed(name.extra).onPlaced { places?.tell("name", it, name, centred) }.then(leads),
            if (centred) TextAlign.Center else TextAlign.Start, name.lines
        ) { title }
        // Of a book nobody knows anything about nothing is said here either.
        if (!letters.short && (book.origin.isNotBlank() || book.stars > 0 || book.liked)) {
            Spacer(Modifier.height(letters.gaps[0].dp))
            Origin(book, letters, box.width, centred, Modifier.onPlaced { places?.tell("origin", it) })
        }
        Spacer(Modifier.height(letters.gaps[1].dp))
        Chapter(told, letters, letters.wide, centred, telling)
        if (letters.gaps[2] > 0f) Spacer(Modifier.height(letters.gaps[2].dp))
        val nearer = if (letters.gaps[2] < 0f) Modifier.absoluteOffset(y = letters.gaps[2].dp) else Modifier
        Box(nearer.height(letters.factsHigh.dp), if (centred) Alignment.TopCenter else Alignment.TopStart) {
            Facts(told, letters, centred, Modifier.onPlaced { places?.tell("facts", it) })
        }
    }
}

/** The chapter stands at the foot of a room that is always as high: a short name leaves air above it and moves nothing. The steps from chapter to chapter stand beside it. */
@Composable
private fun Chapter(told: Told, letters: SkyLetters, width: Float, centred: Boolean, telling: Telling) {
    // At both sides of it, or behind it.
    val aside = if (!telling.away) 0f else if (centred) AISLE else AISLE + STEP
    val line = rememberChapter(told.line.ifEmpty { NBSP }, told.chapter, letters, width - if (centred) aside * 2 else aside, telling.led)
    val room = if (centred) Modifier.padding(horizontal = aside.dp) else Modifier.padding(end = aside.dp)
    Box(Modifier.width(width.dp).then(room).height(letters.chapterHigh.dp), if (centred) Alignment.BottomCenter else Alignment.BottomStart) {
        Words(line.text, line.style, Modifier.onPlaced { telling.places?.tell("chapter", it) }, if (centred) TextAlign.Center else TextAlign.Start, letters.lines)
    }
}

/** A long chapter stands in slightly smaller letters rather than cut off. Where it has two lines its name always begins on the second: so all of them look alike. */
@Composable
private fun rememberChapter(text: String, chapter: ChapterName?, letters: SkyLetters, width: Float, led: Boolean): Named {
    val apart = if (letters.lines > 1) chapterApart(chapter) else null
    if (led) return remember(text, apart, letters) { Named(apart ?: text, chapterLetters(letters.line), letters.lines) }
    val scale = LocalDensity.current.fontScale
    val sizes = remember(letters, scale) {
        // Letters that the system has made larger may give more of it back: they are still not smaller than usual ones.
        val least = 0.88f / scale.coerceIn(1f, 1.17f)
        generateSequence(1f) { it - 0.06f }.takeWhile { it > least - 0.01f }.map { letters.line * it }.toList()
    }
    @Composable
    fun named(text: String, lines: Int) = rememberNamed(text, width, remember(sizes, lines) { sizes.map { it to lines } }, ::chapterLetters)
    if (apart != null && chapter != null) named(chapter.name, 1).let { if (!it.cut) return Named(chapterApart(chapter.copy(name = it.text)) ?: apart, it.style, letters.lines) }
    return named(text, letters.lines)
}

/** Who wrote it and where it belongs; behind it what the reader thinks of it. */
@Composable
private fun Origin(book: Book, letters: SkyLetters, width: Float, centred: Boolean, modifier: Modifier) {
    val measurer = rememberTextMeasurer(4)
    val density = LocalDensity.current
    val marks = (if (book.liked) letters.origin + 9f else 0f) + if (book.stars > 0) letters.origin * 2f + 9f else 0f
    // A little smaller rather than without its number.
    val (text, style) = remember(book, letters, width, marks, density) {
        val room = Constraints(maxWidth = ((width - marks * density.fontScale) * density.density).toInt().coerceAtLeast(1))
        fun fits(text: String, style: TextStyle, lines: Int = letters.lines) = !measurer.measure(text, style, constraints = room, maxLines = lines).hasVisualOverflow
        val all = listOf(1f, 0.94f, 0.88f, 0.82f).map { sayLetters(letters.origin * it) }
        val apart = if (fits(book.origin, all[0], 1)) null else originApart(book)?.takeIf { letters.lines > 1 }
        val whole = all.firstOrNull { apart != null && fits(apart, it) }?.let { apart!! to it }
        whole ?: (book.origin to (all.firstOrNull { fits(book.origin, it) } ?: all[1]))
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Words(text, style, Modifier.weight(1f, fill = false), if (centred) TextAlign.Center else TextAlign.Start, letters.lines) { quiet }
        val sign = with(density) { style.fontSize.toDp() }
        if (book.stars > 0) {
            Words("${book.stars}", figureLetters(style.fontSize.value * 1.15f), Modifier.padding(start = 9.dp), maxLines = 1, softWrap = false) { soft }
            Sign(Signs.STAR, Modifier.padding(start = 2.dp).semantics { contentDescription = t("app.library.sky.stars.spoken", "n" to book.stars) }, sign * 0.95f, filled = true) { soft }
        }
        if (book.liked) Sign(Signs.HEART, Modifier.padding(start = 8.dp).semantics { contentDescription = t("app.library.book.liked") }, sign, filled = true) { soft }
    }
}

/** Strong numbers with their quiet words. */
@Composable
private fun Facts(told: Told, letters: SkyLetters, centred: Boolean, modifier: Modifier) {
    val figure = figureLetters(letters.figure)
    val about = sayLetters(letters.about)
    val facts = if (letters.narrow) told.facts.takeLast(1) else told.facts
    // Chapters and hours have room for their words beside them; what is left is told in long words, and under a finger it must not change its order.
    val stacked = letters.stacked && told.left
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(if (stacked) 26.dp else SPACE.dp)) {
        for (fact in facts) if (stacked) Column(horizontalAlignment = if (centred) Alignment.CenterHorizontally else Alignment.Start) {
            Words(fact.figure, figure, maxLines = 1, softWrap = false) { title }
            Words(fact.about, about, maxLines = 1, softWrap = false) { quiet }
        } else Row {
            Words(fact.figure, figure, Modifier.alignByBaseline(), maxLines = 1, softWrap = false) { title }
            Spacer(Modifier.width(7.dp))
            Words(fact.about, about, Modifier.alignByBaseline(), maxLines = 1, softWrap = false) { quiet }
        }
    }
}
