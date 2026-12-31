package dev.orbit.reader.look

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import kotlin.math.pow
import kotlin.math.roundToInt

// The colours of the whole program by their roles. A cover gives one hue, PaletteTable.kt makes a night of it, and that night
// is the light of everything while the book is open. By day the same hue is very light paper with ink on it. The PC program
// takes the same roles from the same table (reference/THEMES.md).

/** Colours by roles. All of them go over to those of another book in one movement, see [Look]. Take them from there, not from here. */
@Immutable
class Night internal constructor(private val tones: IntArray, val dark: Boolean, val eink: Boolean = false, val lunar: Float = 0f) {
    private fun tone(at: Int) = Color(tones[at])

    // ---- Grounds, from the lowest to the highest, and what is written on them.

    /** The ground of a page without a sky. */
    val room get() = tone(0)
    /** Lower than the room: a field for typing, the foot of the screen. */
    val floor get() = tone(1)
    /** Higher than the room: sheets, dialogs, menus. */
    val shelf get() = tone(2)
    /** What is chosen, a button on a sheet, chapters that are not read. */
    val well get() = tone(3)
    /** Words on all four. */
    val text get() = tone(4)
    /** Lesser words and signs on them. */
    val quiet get() = tone(5)

    // ---- The light of the open book.

    /** The wide and the inner plane of light where it leaves the cover. */
    val beam get() = tone(6)
    val core get() = tone(7)
    /** Large words in the light: the name of the open book, its minutes. */
    val title get() = tone(8)
    /** Small words in the light: ticks, stars. */
    val soft get() = tone(9)
    /** The one bright colour: the lamp on its orbit, the percent, the one main button of a page. */
    val lamp get() = tone(10)
    /** Words on the lamp. */
    val ink get() = tone(11)
    /** Edges that face the lamp; bookmarks. */
    val rim get() = tone(12)

    // ---- A book on the shelf. Books keep their own colours whatever light is on: take these from [ofBook].

    /** Words on a spine. */
    val name get() = tone(14)
    /** The flap of the jacket beside a cover that is pulled out, and a button on it. */
    val tag get() = tone(16)
    val act get() = tone(17)
    /** The cloth of a spine in the half-dark, at its top and at its foot; volumes with odd (0) and even (1) numbers take turns. */
    fun clothTop(tone: Int) = tone(24 + tone * 2)
    fun clothFoot(tone: Int) = tone(25 + tone * 2)
    /** The same in full light. */
    fun clothLit(tone: Int) = tone(28 + tone)
    /** Three tones of a book in a chart. */
    fun bar(which: Int) = tone(30 + which)

    // ---- The page of a book, when it takes the colours of the program.

    val page get() = tone(18)
    val print get() = tone(19)
    /** Words of the controls around a page: never lighter than its letters. */
    val hush get() = tone(20)
    /** The open book in every chart. */
    val open get() = tone(23)

    // ---- The sky and the ground under it.

    /** The sky at the upper edge, and where it meets the horizon. */
    val skyTop get() = tone(33)
    val skyLow get() = tone(34)
    /** The light in the air around the lamp, where it is strongest. */
    val glow get() = tone(35)
    /** The disc behind the cover, its upper and its lower edge. */
    val moonTop get() = tone(36)
    val moonLow get() = tone(37)
    val discInk get() = mix(title, ink, lunar)
    /** The ground, right under the horizon and at the foot of the screen. */
    val landTop get() = tone(38)
    val landLow get() = tone(39)
    /** Circles, the horizon, ticks: thin lines nobody has to read. Take it with an opacity, on e-ink without one: [faint]. */
    val line get() = tone(40)

    // ---- Chapters along an arc.

    /** Read ones: the first, and the one beside the lamp. */
    val readFirst get() = tone(41)
    val readLast get() = tone(42)
    /** What is left of the chapter under the lamp. */
    val left get() = tone(43)
    /** Not read ones, by turns. */
    fun rest(which: Int) = tone(44 + which)
    /** A read and an unread one under the finger. */
    val underRead get() = tone(46)
    val underRest get() = tone(47)
    /** Numbers on what is read, on what is not, and on a read one under the finger. */
    val onRead get() = tone(48)
    val onRest get() = tone(49)
    val onUnder get() = tone(50)
    /** Something went wrong. */
    val wrong get() = tone(51)

    /** A thin line of the sky; on e-ink pale lines vanish, so there it is black. */
    fun faint(alpha: Float): Color = if (eink) text else line.copy(alpha = alpha)

    /** Half-way to other colours, 0 to 1. Between the channels and not round the circle of hues: red goes to green without passing yellow. */
    internal fun mix(to: Night, share: Float): Night {
        if (share <= 0f || to === this) return this
        if (share >= 1f) return to
        return Night(IntArray(tones.size) { mixed(tones[it], to.tones[it], share) }, if (share < 0.5f) dark else to.dark, if (share < 0.5f) eink else to.eink, lunar + (to.lunar - lunar) * share)
    }

    companion object {
        private const val COUNT = 52
        private val books = arrayOfNulls<Night>(PALETTES.size)

        /** The colours a book has of its own, on its spine and in the light it gives. */
        fun ofBook(palette: Int): Night {
            val at = palette.coerceIn(PALETTES.indices)
            return books[at] ?: dark(at, black = false).also { books[at] = it }
        }

        /** The night while this palette is the light. On a `black` ground the light and the words stay as they are. */
        fun dark(palette: Int, black: Boolean, light: LightChoice = LightChoice.Book): Night {
            val own = PALETTES[palette].colours
            val c = IntArray(COUNT)
            own.copyInto(c)
            val lunar = moonlight(c, light, dark = true)
            if (black) {
                c[ROOM] = BLACK
                c[FLOOR] = BLACK
                // Sheets and menus must still be seen to lie above the ground.
                c[SHELF] = mixed(BLACK, own[SHELF], 0.45f)
            }
            c[33] = mixed(c[FLOOR], c[ROOM], 0.5f)
            c[34] = if (black) mixed(BLACK, c[BEAM], 0.22f) else mixed(c[SHELF], c[BEAM], 0.4f)
            c[35] = c[CORE]
            c[36] = mixed(c[CORE], c[RIM], 0.22f)
            c[37] = mixed(c[BEAM], own[ROOM], 0.2f)
            c[38] = mixed(c[FLOOR], BLACK, 0.25f)
            c[39] = if (black) BLACK else mixed(c[SHELF], c[ROOM], 0.35f)
            c[40] = c[QUIET]
            c[41] = c[CORE]
            c[42] = mixed(c[RIM], c[CORE], 0.1f)
            c[43] = mixed(c[BEAM], c[CORE], 0.45f)
            c[44] = mixed(c[WELL], c[ACT], 0.3f)
            c[45] = mixed(c[WELL], own[SHELF], 0.2f)
            c[46] = mixed(c[RIM], c[LAMP], 0.7f)
            c[47] = mixed(c[ACT], c[NAME], 0.16f)
            c[48] = mixed(c[TITLE], WHITE, 0.3f)
            c[49] = c[TEXT]
            c[50] = c[INK]
            c[51] = 0xFFFFB4A6.toInt()
            return Night(c, dark = true, lunar = if (lunar) 1f else 0f)
        }

        /** The same hue by day: very light paper, ink instead of light words, and the lamp as a strong dark colour that carries light words. */
        fun light(palette: Int, light: LightChoice = LightChoice.Book): Night {
            val own = PALETTES[palette].colours
            val c = IntArray(COUNT)
            own.copyInto(c)
            val paper = mixed(own[PAPER], WHITE, 0.4f)
            fun shade(share: Float) = mixed(paper, own[QUIET], share)
            c[ROOM] = paper
            c[FLOOR] = shade(0.16f)
            c[SHELF] = mixed(paper, WHITE, 0.6f)
            c[WELL] = shade(0.26f)
            c[TEXT] = mixed(own[ROOM], own[WELL], 0.35f)
            c[HUSH] = mixed(own[WELL], own[ROOM], 0.2f)
            c[INK] = WHITE
            // As light as they may be for words of any size on the darkest of the grounds they stand on.
            c[QUIET] = until(mixed(own[WELL], own[QUIET], 0.36f), own[ROOM], c[WELL], 4.6f)
            c[LAMP] = until(mixed(own[RIM], own[LAMP], 0.1f), own[CORE], WHITE, 4.6f)
            c[TITLE] = mixed(own[CORE], own[INK], 0.35f)
            c[SOFT] = own[CORE]
            c[PAGE] = paper
            c[PRINT] = mixed(own[INK], own[ROOM], 0.35f)
            c[OPEN] = own[RIM]
            val cool = moonlight(c, light, dark = false)
            val glow = if (cool) c[CORE] else own[LAMP]
            c[33] = mixed(paper, WHITE, 0.12f)
            c[34] = paper
            // No light in the air by day: what is left of it is a breath of warmth.
            c[35] = mixed(glow, paper, 0.3f)
            c[36] = if (cool) mixed(c[BEAM], c[CORE], 0.6f) else mixed(paper, glow, 0.34f)
            c[37] = if (cool) mixed(c[BEAM], paper, 0.25f) else mixed(paper, glow, 0.12f)
            c[38] = shade(0.13f)
            c[39] = shade(0.08f)
            c[40] = own[QUIET]
            c[41] = mixed(c[RIM], paper, 0.38f)
            c[42] = c[RIM]
            c[43] = mixed(c[RIM], paper, 0.55f)
            c[44] = shade(0.46f)
            c[45] = shade(0.34f)
            c[46] = if (cool) c[LAMP] else mixed(own[RIM], own[CORE], 0.35f)
            c[47] = own[QUIET]
            c[48] = own[INK]
            c[49] = own[ROOM]
            c[50] = WHITE
            c[51] = 0xFFA3261A.toInt()
            return Night(c, dark = false)
        }

        private fun moonlight(c: IntArray, light: LightChoice, dark: Boolean): Boolean {
            if (light != LightChoice.Moon && light != LightChoice.Pearl) return false
            fun tint(blue: Int, violet: Int) = BLACK or (if (light == LightChoice.Pearl) violet else blue)
            c[RIM] = tint(0x658bb7, 0x9977bf)
            c[OPEN] = c[RIM]
            if (dark) {
                c[LAMP] = tint(0x9bd5ff, 0xd8b5ff)
                c[INK] = tint(0x07192b, 0x211432)
                c[TITLE] = tint(0xe5f2ff, 0xf6ebff)
                c[CORE] = tint(0x325986, 0x59417b)
                c[BEAM] = tint(0x183757, 0x382951)
            } else {
                c[LAMP] = tint(0x295880, 0x68428c)
                c[TITLE] = c[LAMP]
                c[CORE] = tint(0x89b6df, 0xb69ad8)
                c[BEAM] = tint(0xc3ddf2, 0xdecdf0)
            }
            c[SOFT] = c[LAMP]
            return true
        }

        /** E-ink knows no colour and no shades: black on white, or white on black in a dark theme. */
        fun ink(dark: Boolean): Night {
            val (ink, paper) = if (dark) WHITE to BLACK else BLACK to WHITE
            val c = IntArray(COUNT) { ink }
            for (ground in intArrayOf(ROOM, FLOOR, SHELF, WELL, BEAM, CORE, INK, TAG, PAGE, PAPER, 24, 25, 26, 27, 28, 29, 33, 34, 35, 36, 37, 38, 39, 43, 44, 45, 47, 48, 50)) c[ground] = paper
            return Night(c, dark, eink = true)
        }

        /** From `from` as far to `to` as it takes until both can be told apart from `ground` this well. */
        private fun until(from: Int, to: Int, ground: Int, least: Float): Int {
            for (step in 0..20) mixed(from, to, step / 20f).let { if (contrast(it, ground) >= least) return it }
            return to
        }

        private const val ROOM = 0
        private const val FLOOR = 1
        private const val SHELF = 2
        private const val WELL = 3
        private const val TEXT = 4
        private const val QUIET = 5
        private const val BEAM = 6
        private const val CORE = 7
        private const val TITLE = 8
        private const val SOFT = 9
        private const val LAMP = 10
        private const val INK = 11
        private const val RIM = 12
        private const val NAME = 14
        private const val TAG = 16
        private const val ACT = 17
        private const val PAGE = 18
        private const val PRINT = 19
        private const val HUSH = 20
        private const val PAPER = 21
        private const val OPEN = 23
        private const val BLACK = 0xFF000000.toInt()
        private const val WHITE = 0xFFFFFFFF.toInt()
    }
}

/** Two packed colours mixed by their channels. */
internal fun mixed(from: Int, to: Int, share: Float): Int {
    fun channel(shift: Int): Int {
        val a = from ushr shift and 255
        return (a + ((to ushr shift and 255) - a) * share).roundToInt() shl shift
    }
    return 0xFF000000.toInt() or channel(16) or channel(8) or channel(0)
}

/** Contrast of two packed colours as WCAG counts it: words need 4.5, large figures and signs 3. */
internal fun contrast(a: Int, b: Int): Float {
    fun light(colour: Int): Double {
        fun linear(shift: Int) = ((colour ushr shift and 255) / 255.0).let { if (it <= 0.04045) it / 12.92 else ((it + 0.055) / 1.055).pow(2.4) }
        return 0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0) + 0.05
    }
    val (x, y) = light(a) to light(b)
    return (maxOf(x, y) / minOf(x, y)).toFloat()
}
