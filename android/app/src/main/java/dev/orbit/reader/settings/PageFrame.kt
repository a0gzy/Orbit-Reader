package dev.orbit.reader.settings

import androidx.compose.runtime.Immutable
import kotlin.math.min

// Where the text stands on the screen while somebody reads, which piece of the book the living page shows, and from where it is looked at. Without
// Android.

/** The screen of the reader in dp, with the same numbers as in ReaderScreen: what is seen in the settings is what will be read. */
@Immutable
internal data class PageFrame(
    val width: Float, val height: Float, val columns: Int,
    /** Margins at both sides, above and below, and between the two pages. */
    val side: Float, val top: Float, val foot: Float, val gutter: Float,
    /** The text of one page. */
    val wide: Float, val high: Float,
) {
    fun left(column: Int): Float = side + column * (wide + gutter)

    /** The line of the book lies under the clock: only a margin that has room for both gets it. */
    val lined: Boolean get() = foot >= 40f
}

/** `roomy`: the margins of a large screen, also for a page of it that is shown narrower than it is. */
internal fun pageFrame(
    width: Float, height: Float, spread: Boolean, scroll: Boolean, margins: Float, gutter: Float, topBottom: Float, roomy: Boolean = width >= 600f,
): PageFrame {
    val columns = if (width >= SPREAD && width > height && spread && !scroll) 2 else 1
    val side = (if (roomy) 44f else 22f) * margins
    val between = 56f * gutter
    val top = 46f * topBottom
    val foot = FOOT * topBottom
    val wide = (width - 2 * side - between * (columns - 1)) / columns
    return PageFrame(width, height, columns, side, top, foot, between, wide.coerceAtLeast(40f), (height - top - foot).coerceAtLeast(40f))
}

private const val FOOT = 42f

/** Whether the margin below, set so, leaves room for the line of the book. */
internal fun lineFits(topBottom: Float): Boolean = FOOT * topBottom >= 40f

/** So wide has a screen to be that two pages lie on it. */
internal const val SPREAD = 840f

/**
 * The page that is shown as a sheet in a room of this size. Where two lie side by side it is one of them as it is; a page that would have to be made
 * too small for its letters to be read gets narrower instead: its lines break elsewhere then, everything else about it is true.
 */
internal fun sheetFrame(real: PageFrame, wide: Float, high: Float, narrow: (Float, Float) -> PageFrame): PageFrame =
    if (real.columns == 2 || min(wide / real.width, high / real.height) >= LEAST) real else narrow(min(real.width, wide / GOOD), min(real.height, high / GOOD))

/** Smaller than this nobody likes to read the letters of a page, so large they are seen well. */
private const val LEAST = 0.62f
private const val GOOD = 0.72f

/**
 * A piece of the screen and where it lies in the window of the living page, all in dp: what of the page is seen (`left` to `bottom`), its upper left
 * corner in the window (`x`, `y`), and how large it is there.
 */
@Immutable
internal data class Sight(val left: Float, val top: Float, val right: Float, val bottom: Float, val x: Float, val y: Float, val scale: Float) {
    val wide: Float get() = (right - left) * scale
    val high: Float get() = (bottom - top) * scale

    /** On the way to another one of the same page: the paper goes straight from place to place in the window, and never out of it. */
    fun towards(to: Sight, share: Float): Sight {
        if (share <= 0f) return this
        if (share >= 1f) return to
        fun mid(a: Float, b: Float) = a + (b - a) * share
        val size = mid(scale, to.scale)
        val (l, t) = mid(left, to.left) to mid(top, to.top)
        return Sight(l, t, l + mid(wide, to.wide) / size, t + mid(high, to.high) / size, mid(x, to.x), mid(y, to.y), size)
    }

    companion object {
        /** As large as it will be, from edge to edge of a phone: the page goes on below. */
        fun close(frame: PageFrame, wide: Float, high: Float) = Sight(0f, 0f, min(frame.width, wide), min(frame.height, high), 0f, 0f, 1f)

        /** One whole page; of two that lie side by side the left one, with its half of the margin between them. */
        fun sheet(frame: PageFrame, wide: Float, high: Float) = fitted(if (frame.columns == 2) frame.width / 2 else frame.width, frame.height, wide, high, 0f)

        /** The whole screen like a small picture, with some air around it. */
        fun far(frame: PageFrame, wide: Float, high: Float, air: Float) = fitted(frame.width, frame.height, wide, high, air)

        private fun fitted(width: Float, height: Float, wide: Float, high: Float, air: Float): Sight {
            val scale = min((wide - 2 * air) / width, (high - 2 * air) / height).coerceAtLeast(0.01f)
            return Sight(0f, 0f, width, height, (wide - width * scale) / 2, (high - height * scale) / 2, scale)
        }
    }
}

/** A piece of a book for the living page: the name of its chapter, and paragraphs with an empty line between them, as the core gives them. */
internal data class Sample(
    val title: String, val text: String,
    /** It is the beginning of the chapter, with its heading. */
    val opens: Boolean = false,
    /** Where the chapter begins and ends in the book. */
    val from: Float = 0f, val to: Float = 0f,
    /** The title that is printed in the text; the book may have a better name for the chapter. */
    val heading: String = title,
)

/** The sign the core puts where a picture stands. */
private const val PICTURE = '\uFFFC'

/**
 * About `most` letters of a chapter from the paragraph on in which the reader is (`within`, a part of the chapter). Near its end the piece
 * begins earlier, so that the page is never half empty; pictures are left out. Null when the chapter has too little to show.
 */
internal fun sampleOf(title: String, text: String, within: Float, most: Int = 7000, least: Int = 1500): Sample? {
    class Piece(val at: Int, val words: String)
    val all = ArrayList<Piece>()
    var from = 0
    while (from <= text.length) {
        val end = text.indexOf('\n', from).let { if (it < 0) text.length else it }
        val words = text.substring(from, end).trim()
        if (words.isNotEmpty() && PICTURE !in words) all += Piece(from, words)
        from = end + 1
    }
    val sum = all.sumOf { it.words.length }
    if (sum < 300) return null
    val place = (text.length * within.coerceIn(0f, 1f)).toInt()
    var first = all.indexOfLast { it.at <= place }.coerceAtLeast(0)
    var rest = all.drop(first).sumOf { it.words.length }
    while (first > 0 && rest < min(least, sum)) rest += all[--first].words.length
    val out = StringBuilder()
    for (piece in all.drop(first)) {
        if (out.length >= most) break
        if (out.isNotEmpty()) out.append("\n\n")
        out.append(piece.words)
    }
    return Sample(title, out.toString(), first == 0)
}

/** What is shown as long as there is no book: a letter that tells what it is there for, long enough for two pages of small print. */
internal val OWN_SAMPLE: Sample by lazy {
    val story = """
        Письмо пришло в субботу, когда его уже никто не ждал. Почтальон положил конверт на перила, придавил камнем и ушёл не оглядываясь: дождь собирался с самого утра.

        — Кому? — спросила из окна бабушка.

        — Тому, кто прочтёт, — ответил он уже от калитки.

        Конверт был старый, с лодкой на марке, и пах смолой. Внутри лежал один лист, исписанный мелко и ровно, как пишут люди, которым некуда спешить. Первая строка начиналась со слова «когда», и дальше оторваться было нельзя.

        За окном темнело. Кто-то прошёл по мосту с фонарём, и свет долго качался в воде, пока не погас. Лампа над столом горела тихо, и круга от неё как раз хватало на две страницы.

        «Когда вы это читаете, — писал незнакомец, — здесь, скорее всего, уже утро. Я сижу на крыше почты и жду, пока высохнет краска на перилах. Отсюда видно всю реку до поворота, а за поворотом, говорят, море. Я ни разу не дошёл до него пешком: каждый раз по дороге находилась книга».

        Дальше шло про книги. Одну он нашёл в лодке под скамьёй, другую выменял на компас, третью ему прочли вслух на переправе, и с тех пор он помнил её лучше всех остальных. Он писал, что у хорошей страницы нет краёв: глаз идёт по строке, сам находит начало следующей и не думает о том, как это устроено.

        — Чепуха, — сказала бабушка, но отложила спицы и придвинула стул поближе.

        На второй половине листа буквы стали крупнее, а строки разошлись, будто писавшему принесли ещё одну лампу. Он просил об одном: дочитать, а потом положить письмо в любую книгу и поставить её на полку. Кто-нибудь когда-нибудь снимет её с полки, откроет на этом месте и тоже никуда не будет спешить.

        Дождь начался к полуночи. Он шёл ровно, без ветра, и дом под ним стал меньше и теплее. Лист лежал на столе между чашками, и уже нельзя было сказать, кто из них первым предложил прочесть его ещё раз с самого начала.

        Утром перила оказались сухими. Камень лежал на прежнем месте, а под ним белел угол второго конверта, и марка на нём была другая: маяк и две чайки.

        — Ну вот, — сказала бабушка. — Теперь он пишет с моря.

        Они поставили чайник, достали нож для бумаги и сели так, чтобы свет из окна падал слева. За рекой звонили к завтраку, по мосту провезли бидоны, и день, который должен был стать обыкновенным, начался со слов «когда я всё-таки дошёл».
    """.trimIndent()
    val more = """
        Второе письмо было длиннее. В нём он шёл вдоль берега, считал пристани и сбивался, потому что на каждой кто-нибудь спрашивал дорогу, а он только что сам её узнал. У третьей пристани чинили сети, у пятой красили лодку в тот же синий цвет, что и на марке, а у восьмой сидел мальчик и учил собаку молчать.

        Мальчик взял письмо посмотреть и вернул не сразу. Он сказал, что буквы хорошие, крупные, а вот поля можно было бы сделать и пошире: на полях удобно рисовать. С того дня поля в письмах и правда стали шире, и на каждом сбоку плыла маленькая лодка.

        К осени писем набралась целая полка. Бабушка раскладывала их не по числам, а по погоде: солнечные отдельно, дождливые отдельно, а те, в которых шёл снег, лежали сверху, чтобы всегда были под рукой. Она уверяла, что так быстрее находится нужное.

        Однажды вечером погас свет, и читать пришлось при свече. Страница сразу стала жёлтой и как будто старше, слова сошлись теснее, и оказалось, что вполголоса они звучат совсем по-другому. Договорились, что иногда будут гасить лампу нарочно.

        А весной по мосту прошёл человек с фонарём, хотя было ещё светло. Он остановился у калитки, поправил на плече сумку и долго смотрел на перила, словно проверял, высохла ли краска.

        Он попросил воды, выпил её стоя и спросил, не приходили ли сюда письма с лодкой на марке. Бабушка ничего не ответила. Она сняла с полки верхнюю стопку, ту самую, со снегом, положила на стол и подвинула гостю стул.

        До вечера он читал собственные письма так, словно их прислали ему. Где-то смеялся, где-то хмурился и просил карандаш, а одно место перечёл трижды и сказал, что теперь написал бы его иначе. Бабушка ответила, что иначе не надо: именно это место она знает наизусть.

        Ушёл он затемно, тем же мостом. Фонарь качался у самой воды, и в окнах по обоим берегам один за другим загорались огни, будто кто-то листал большую книгу и на каждой странице оставлял по закладке.
    """.trimIndent()
    Sample("Письмо", story + "\n\n" + more)
}
