package dev.orbit.reader.reader

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos

// The chapters along the horizon as arithmetic: how wide every one of them is, and how a magnifying glass opens the narrow ones under a
// finger. The same reckoning as on the PC (lens.rs), all in dp. No Android here.
//
// The glass is a glass and not a new order of things: what lies under its middle stays where it is, and so does everything far from
// it. The room for the wide chapters is taken from those around them. So the chapter somebody aims at is the one that opens.

/** Narrower than this no chapter is drawn when there is room. */
private const val LEAST = 5f

/** So many chapters on each side of the middle are wide open, and after so many nothing is left of the glass. */
private const val FLAT = 1.6f
private const val REACH = 7.5f

/** With less room than this to one end of the book the glass reaches less far there, and close to it fewer are wide open: rather a few wide than many a little. */
private const val FREE = 300f
private const val CLOSE = 110f

/** How far the squeezed part goes, and how much of its width may be taken at most. */
private const val RIM = 560f
private const val SQUEEZE = 0.65f

/** So many chapters may be on their way up or down at once: who steps quickly through a book leaves a few behind. */
private const val MOST = 8

/**
 * The chapters that stand up, each with the part of its height it has now: the one that is read, and those that were read a moment ago and are
 * still on their way down. Whatever happens in the middle of a movement, all of them go on from where they are seen.
 */
internal class Risen(chapter: Int = -1, weight: Float = 1f) {
    private val chapters = IntArray(MOST)
    private val from = FloatArray(MOST)
    private val weights = FloatArray(MOST)
    private var count = 0

    /** The one that is read. */
    var goal = chapter
        private set

    init {
        if (chapter >= 0) set(chapter, weight)
    }

    /** Only this one stands, at once. */
    fun set(chapter: Int, weight: Float = 1f) {
        goal = chapter
        count = 1
        chapters[0] = chapter
        weights[0] = weight
    }

    /** Another one is read now: it will rise from where it is, the others will sink. */
    fun turn(to: Int) {
        goal = to
        var kept = 0
        for (at in 0 until count) if (weights[at] > 0.002f || chapters[at] == to) put(kept++, chapters[at], weights[at])
        count = kept
        if ((0 until count).none { chapters[it] == to }) {
            // The lowest of too many is nearly down: nobody sees it go.
            if (count == MOST) put((0 until count).minBy { weights[it] }, to, 0f) else put(count++, to, 0f)
        }
        weights.copyInto(from)
    }

    private fun put(at: Int, chapter: Int, weight: Float) {
        chapters[at] = chapter
        weights[at] = weight
    }

    /** So far they have gone since the last [turn], 0 to 1. */
    fun go(share: Float) {
        for (at in 0 until count) {
            val to = if (chapters[at] == goal) 1f else 0f
            weights[at] = from[at] + (to - from[at]) * share
        }
    }

    fun of(chapter: Int): Float {
        for (at in 0 until count) if (chapters[at] == chapter) return weights[at]
        return 0f
    }

    /** Takes over what the other says; true when that is news. */
    fun take(other: Risen): Boolean {
        var news = count != other.count
        count = other.count
        goal = other.goal
        for (at in 0 until count) if (chapters[at] != other.chapters[at] || weights[at] != other.weights[at]) {
            put(at, other.chapters[at], other.weights[at])
            news = true
        }
        return news
    }
}

/**
 * The widths of all chapters in one frame. Nothing is made anew while a finger runs over hundreds of them: [edges] is filled again.
 * `open` is the width to which a chapter opens, under the glass and while it is the one that is read: its number has room then.
 */
internal class Lens(words: IntArray, val width: Float, val open: Float) {
    val count: Int = words.size

    // A chapter that is only a picture has no words, but it must be seen.
    private val weights = FloatArray(count) { words[it].coerceAtLeast(1).toFloat() }
    private val sum = weights.sum()
    private val least = if (count == 0) 0f else minOf(LEAST, width / count * 0.7f)

    private val plain = FloatArray(count + 1)
    private val wishes = FloatArray(count + 1)
    private val spares = FloatArray(count + 1)
    private var settled = false
    private val risen = Risen()

    /** Left edges of the chapters, the gap behind each of them included, and the end of the last one. */
    val edges = FloatArray(count + 1)

    /** How much a chapter is open because it is read, 0 to 1. */
    fun standing(chapter: Int): Float = risen.of(chapter)

    /** Lays the chapters. The one that is read is open anyway. The middle of the glass is at `glass`, its strength is `power`, 0 to 1. */
    fun lay(stand: Risen, glass: Float = 0f, power: Float = 0f) {
        if (risen.take(stand) || !settled) {
            settle()
            settled = true
        }
        if (power <= 0f || count == 0) plain.copyInto(edges) else magnify(glass.coerceIn(0f, width), power)
    }

    /** Each chapter as wide as it is long, and none under its least width. */
    private fun settle() {
        if (count == 0) return
        // First every place holds the width of the chapter before it.
        plain.fill(0f)
        var free = width
        var rest = sum
        // Those that would be too narrow get their least width, the others share what is left: that may make others too narrow.
        while (true) {
            var taken = 0f
            var gone = 0f
            for (chapter in 0 until count) {
                if (plain[chapter + 1] != 0f) continue
                val need = maxOf(least, open * standing(chapter))
                if (weights[chapter] / rest * free >= need) continue
                plain[chapter + 1] = need
                taken += need
                gone += weights[chapter]
            }
            if (taken == 0f) break
            free -= taken
            rest = (rest - gone).coerceAtLeast(1f)
        }
        var x = 0f
        for (chapter in 0 until count) {
            val fixed = plain[chapter + 1]
            x += if (fixed == 0f) weights[chapter] / rest * free else fixed
            plain[chapter + 1] = x
        }
        plain[count] = width
    }

    private fun magnify(glass: Float, power: Float) {
        val middle = chapterAt(plain, glass)
        val from = plain[middle]
        val to = plain[middle + 1]
        // The chapter in the middle belongs to both sides, each has its own part of it. First every place holds a width again.
        weigh(0, middle, middle, from, glass, glass, power, glass)
        for (chapter in 0 until middle) edges[chapter + 1] = opened(chapter, plain[chapter + 1] - plain[chapter])
        val before = opened(middle, glass - from)
        weigh(middle, count - 1, middle, glass, to, glass, power, width - glass)
        for (chapter in middle + 1 until count) edges[chapter + 1] = opened(chapter, plain[chapter + 1] - plain[chapter])
        edges[middle + 1] = before + opened(middle, to - glass)
        edges[0] = 0f
        for (chapter in 0 until count) edges[chapter + 1] += edges[chapter]
        edges[count] = width
    }

    /** How much of its wishes one side gets, and how much of the spare width it pays for that. */
    private var granted = 0f
    private var taken = 0f

    private fun opened(chapter: Int, own: Float) = own + wishes[chapter] * granted - spares[chapter] * taken

    /**
     * What the glass would like to add to the chapters `first` to `last`, and what could be taken from them. The one that is `cut` by
     * the middle of the glass goes only `from` here `to` there. `room` is left to the end of the book.
     */
    private fun weigh(first: Int, last: Int, cut: Int, from: Float, to: Float, glass: Float, power: Float, room: Float) {
        val mean = width / count
        val flat = FLAT * (room / CLOSE).coerceIn(0.5f, 1f)
        val reach = (REACH - FLAT) * (room / FREE).coerceIn(0.1f, 1f)
        var wish = 0f
        var spare = 0f
        for (chapter in first..last) {
            val a = if (chapter == cut) from else plain[chapter]
            val b = if (chapter == cut) to else plain[chapter + 1]
            val whole = plain[chapter + 1] - plain[chapter]
            val away = abs((a + b) / 2 - glass)
            val near = 0.5f + 0.5f * cos(((away / mean - flat) / reach).coerceIn(0f, 1f) * PI.toFloat())
            wishes[chapter] = if (whole <= 0f) 0f else (open - whole).coerceAtLeast(0f) * near * power * (b - a) / whole
            spares[chapter] = (b - a) * (1 - near) * (1 - away / RIM).coerceAtLeast(0f) * (1 - standing(chapter))
            wish += wishes[chapter]
            spare += spares[chapter]
        }
        // Close to the ends of the book there is less to take, so there the glass opens less.
        granted = if (wish <= 0f || spare <= 0f) 0f else (spare * SQUEEZE / wish).coerceAtMost(1f)
        taken = if (granted <= 0f) 0f else wish * granted / spare
    }

    fun chapterAt(x: Float): Int = chapterAt(edges, x)
}

/** The chapter at a place, 0 without any. */
internal fun chapterAt(edges: FloatArray, x: Float): Int {
    var low = 0
    var high = edges.size - 1
    // The last edge that is not behind the place.
    while (high - low > 1) {
        val middle = (low + high) ushr 1
        if (edges[middle] <= x) low = middle else high = middle
    }
    return low
}

/**
 * How far the finger may go from the middle of the glass before it takes the glass along: inside of that nothing moves under it, and
 * every chapter can be hit at its large size. At the ends of the book the glass comes closer.
 */
internal fun followed(glass: Float, finger: Float, width: Float, open: Float): Float {
    val free = open * 1.6f
    val left = minOf(free, finger * 0.5f).coerceAtLeast(0f)
    val right = minOf(free, (width - finger) * 0.5f).coerceAtLeast(0f)
    return glass.coerceIn(finger - right, finger + left)
}
