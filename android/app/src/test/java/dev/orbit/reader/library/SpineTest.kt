package dev.orbit.reader.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SpineTest {
    /** Every letter is half as wide as it is high, a blank a quarter. */
    private val width: (String) -> Float = { text -> text.sumOf { if (it == ' ') 0.25 else 0.5 }.toFloat() }
    private val narrow = SpineLetters(0.66f) { width(it) * 0.76f }
    private val serif = SpineLetters(0.66f) { width(it) * 1.1f }
    private val plain = SpineLetters(0.7f) { width(it) }
    private val cuts = mapOf(SpineFace.Narrow to narrow, SpineFace.Serif to serif, SpineFace.Plain to plain)

    private fun book(title: String, series: String = "", number: String = "", chapters: Int = 40, author: String = "Лев Островский") =
        SpineKey(title, author, series, number, chapters)
    private fun spines(vararg books: SpineKey, tall: Float = 213f, wide: Float = 1f) = spinesOf(books.toList(), SpineForm(tall, wide), cuts)

    private val long = "Наместник Ночи и другие удивительные истории о потерянном городе"

    @Test
    fun titlesBreakWhereTheyAreNarrowest() {
        val letters: (String) -> Float = { it.length.toFloat() }
        assertEquals(listOf("aaa bbb", "ccc ddd"), wrapTitle("aaa bbb ccc ddd".split(' '), 2, letters)!!.lines)
        // A line does not end with a short word when there is another way.
        assertEquals(listOf("letters", "on a table"), wrapTitle("letters on a table".split(' '), 2, letters)!!.lines)
        assertNull(wrapTitle(listOf("one"), 2, letters))
        // And none is nothing but a preposition.
        assertEquals(listOf("Письма", "с орбиты"), wrapTitle("Письма с орбиты".split(' '), 2, letters)!!.lines)
        assertTrue(wrapTitle("Письма с орбиты".split(' '), 3, letters)!!.dear > 1.3f)
        val three = wrapTitle("звёзды над самым тихим озером мира".split(' '), 3, letters)!!
        assertEquals(3, three.lines.size)
        assertEquals("звёзды над самым тихим озером мира", three.lines.joinToString(" "))
        assertEquals(three.lines.maxOf { it.length }.toFloat(), three.em, 0.01f)
    }

    @Test
    fun aTitleTooLongIsShortenedAtAWordAndSaysSo() {
        val lines = shortenTitle(long.split(' '), 3, 20f) { it.length.toFloat() }
        assertEquals(3, lines.size)
        assertTrue(lines.toString(), lines.all { it.length <= 20 } && lines.last().endsWith("…"))
        assertTrue(lines.toString(), long.startsWith(lines.joinToString(" ").dropLast(1)))
        // One endless word is broken, there is no other way.
        assertEquals("Дос…", shortenTitle(listOf("Достопримечательности"), 1, 4f) { it.length.toFloat() }.single())
        // And nothing follows it: dots in the middle of a title would tell a wrong one.
        assertEquals(listOf("Наблюд…"), shortenTitle(listOf("Наблюдатель", "звёзд"), 3, 7f) { it.length.toFloat() })
        assertEquals(listOf("Все", "дост…"), shortenTitle(listOf("Все", "достопримечательности", "моря"), 3, 5f) { it.length.toFloat() })
        // What fits stays as it is.
        assertEquals(listOf("Июль"), shortenTitle(listOf("Июль"), 2, 20f) { it.length.toFloat() })
    }

    @Test
    fun everyWordOfASpineStandsOnIt() {
        val titles = listOf("Июль", "Часовщик", "Соляной тракт", "Тысяча звёзд над озером", "Ёлки", long)
        for (tall in listOf(56f, 72f, 88f, 100f, 118f, 136f, 187f, 213f, 249f)) for (title in titles) {
            val spine = spines(book(title, "Хроники", "2"), book("Маяк", "Хроники", "1"), tall = tall).getValue(book(title, "Хроники", "2"))
            val where = "$title at $tall: $spine"
            assertTrue(where, spine.lines.isNotEmpty() && spine.lines.size <= 4)
            assertTrue(where, spine.high <= tall && spine.high >= tall * 0.85f && spine.wide >= SPINE_LEAST)
            assertTrue(where, spine.size >= SMALLEST && spine.size <= maxOf(tall * 0.171f, 16f))
            // What is seen of it keeps clear of both sides, tails and signs above the capitals, too, and stands in the middle.
            val cut = cuts.getValue(spine.face)
            val left = spine.lines.first().let { it.x - cut.above(it.text) * spine.size }
            val right = spine.wide - spine.lines.last().let { it.x + cut.below(it.text) * spine.size }
            assertTrue("$where: $left $right", left >= 4f && right >= 4f && kotlin.math.abs(left - right) < 0.1f)
            // Dots only where the title has lost its end, and only there.
            assertTrue(where, spine.lines.dropLast(1).none { it.text.endsWith("…") } && spine.lines.last().text.endsWith("…") == !spine.whole)
            // Between the strip and the number.
            val widest = spine.lines.maxOf { cuts.getValue(spine.face).width(it.text) } * spine.size
            assertTrue(where, spine.foot - widest >= spine.strip - 1f)
            assertTrue(where, spine.foot <= spine.numberFoot - 0.66f * spine.numberSize && spine.numberFoot < spine.high)
            assertTrue(where, spine.left > 0f && spine.right > 0f && maxOf(spine.left, spine.right) == spine.strip)
        }
    }

    @Test
    fun theCoverGivesWayBeforeATitleLosesItsEnd() {
        for (tall in listOf(84f, 95f, 109f, 129f, 190f)) {
            val spine = spines(book("Наблюдатель звёзд", "Хроники", "4"), tall = tall).values.single()
            assertTrue("$tall: $spine", spine.whole && spine.lines.none { it.text.endsWith("…") })
            assertTrue("$tall: $spine", spine.strip >= spine.cut + 6f)
        }
        // Where there is room enough the strip is as high as ever.
        assertTrue(spines(book("Маяк")).values.single().let { it.strip > it.high * 0.34f })
        // Four words may have four lines when that makes them larger.
        val four = spines(book("Невидимые Экспедиции Старого Шкипера", "Хроники", "10", 200), tall = 129f).values.single()
        assertEquals("Невидимые Экспедиции Старого Шкипера", four.lines.joinToString(" ") { it.text })
    }

    @Test
    fun onALowShelfTheNumberGoesBeforeTheTitle() {
        fun of(tall: Float) = spines(book("Город под отливом", "Хроники", "3"), tall = tall).values.single()
        assertEquals("3", of(136f).number)
        val low = of(88f)
        assertEquals("", low.number)
        assertTrue(low.lines.toString(), low.lines.first().text.startsWith("3  Город"))
        assertEquals("3 Город под отливом", low.lines.joinToString(" ") { it.text }.replace("  ", " "))
        // Before a very long word it has a line of its own: that word stays whole.
        assertEquals("4 Наблюдатель звёзд", spines(book("Наблюдатель звёзд", "Хроники", "4"), tall = 84f).values.single().lines.joinToString(" ") { it.text }.replace("  ", " "))
        // Nothing is written before a book without a series.
        assertEquals("Маяк", spines(book("Маяк"), tall = 88f).values.single().lines.single().text)
    }

    @Test
    fun booksOfASeriesHaveOneFaceAndOneThatCannotTakeATitleGivesWay() {
        val series = listOf(book("Маяк", "Хроники", "1"), book("Соль", "Хроники", "2"), book("Достопримечательности побережья", "Хроники", "3"))
        val faces = spines(*series.toTypedArray(), tall = 136f).values.map { it.face }.distinct()
        assertEquals(listOf(SpineFace.Narrow), faces)
        val short = spines(book("Маяк", "Хроники", "1"), book("Соль", "Хроники", "2"))
        assertEquals(1, short.values.map { it.face }.distinct().size)
        assertEquals(1, short.values.map { it.falls }.distinct().size)
    }

    @Test
    fun longBooksAreThickAndNobodyIsTooThinForAFinger() {
        assertEquals(SPINE_LEAST, spineWidth(5, 213f), 0.01f)
        assertTrue(spineWidth(257, 213f) > spineWidth(97, 213f) && spineWidth(97, 213f) > spineWidth(30, 213f))
        assertEquals(spineWidth(250, 136f), spineWidth(1500, 136f), 0.01f)
    }

    @Test
    fun aBookOfUnknownLengthIsAsThickAsItsSeries() {
        val all = spines(book("Один", "Серия", "1", 250), book("Два", "Серия", "2", 250), book("Три", "Серия", "3", 0))
        assertEquals(all.getValue(book("Один", "Серия", "1", 250)).wide, all.getValue(book("Три", "Серия", "3", 0)).wide, 0.01f)
    }

    @Test
    fun inALongSeriesTheNumberIsLarge() {
        val few = spines(*(1..3).map { book("Том$it", "Серия", "$it") }.toTypedArray()).values.first().numberSize
        val many = spines(*(1..11).map { book("Том$it", "Серия", "$it") }.toTypedArray())
        assertTrue(many.values.first().numberSize > few * 1.3f)
        for (spine in many.values) assertTrue(narrow.width(spine.number) * spine.numberSize <= spine.wide - 9f)
        // Without a series there is no number, whatever the title says.
        assertEquals("", spines(book("Маяк", "", "3")).values.single().number)
    }

    @Test
    fun spinesGetWiderOnlyWhereAllOfThemStillFit() {
        val eleven = (1..11).map { book("Том $it", "Серия", "$it", 200) }
        val share = spareWidth(eleven, 213f, 1208f, 330f)
        assertTrue("$share", share in 1f..1.15f)
        assertTrue(eleven.sumOf { spineWidth(it.chapters, 213f).toDouble() } * share + 11 * 5 <= 1208)
        assertEquals(1f, spareWidth(eleven, 136f, 371f, 270f), 0f)
        assertEquals(1f, spareWidth(emptyList(), 136f, 371f, 270f), 0f)
    }

    @Test
    fun theStripShowsTheBusiestWindowAndNeverLeavesTheCover() {
        for ((wide, high) in listOf(60f to 60f, 50f to 30f, 90f to 76f)) for (measure in listOf(null, dev.orbit.reader.look.CoverMeasure(20f, 10f, 0.4f, 0.05f, 0.6f, 0.4f))) {
            val piece = stripOf(360, 540, measure, wide, high)
            assertTrue("$piece", piece.left >= 0 && piece.top >= 0 && piece.right <= 360 && piece.bottom <= 540)
            assertEquals(wide / high, (piece.right - piece.left).toFloat() / (piece.bottom - piece.top), 0.05f)
        }
        assertEquals(Piece4(0, 30, 200, 330), wholeOf(200, 360))
        assertEquals(Piece4(50, 0, 250, 300), wholeOf(300, 300))
    }

    /** Heights as the letters of the app have them: a line of the name is a little higher than its letters ask for. */
    private fun heights(title: String, wide: Float, letters: Float) = FlapHeights(20.5f * letters, { it * 1.08f * letters }, 17.2f * letters, 19.2f * letters) { size ->
        (1..9).firstNotNullOfOrNull { lines -> wrapTitle(title.split(' '), lines, width)?.takeIf { it.em * size * letters <= wide }?.let { lines to size * 1.14f * lines * letters + 4f } }
    }

    @Test
    fun nothingOnAFlapIsSqueezed() {
        for (high in listOf(99f, 112f, 129f, 145f, 152f, 177f, 213f)) for (letters in listOf(1f, 1.3f)) for (wide in listOf(107f, 125f, 155f)) for (title in listOf("Маяк", "Соляной тракт", "Смотритель Маяка", long)) {
            val has = heights(title, wide, letters)
            val plan = flapPlan(high, letters, has)
            val name = has.name(plan.name)
            val told = (if (plan.state > 0f) has.state(plan.state) else 0f) + (if (plan.length) has.length else 0f) + if (plan.author) has.author else 0f
            val where = "$title, $high x $wide at $letters: ${plan.name} x ${plan.lines}, ${plan.state} ${plan.length} ${plan.author}"
            // The button has its whole height whatever else is told.
            val left = high - 2 * plan.pad - plan.gap - FLAP_BUTTON - told
            if (name != null && name.first == plan.lines) assertTrue(where, name.second <= left)
            else assertTrue(where, plan.lines == 1 || plan.lines * plan.name * 1.14f * letters <= left)
            // The length never without the state, the author never without both.
            assertTrue(where, (plan.state > 0f || !plan.length) && (plan.length || !plan.author))
        }
        // The higher it is the more it tells.
        flapPlan(213f, 1.3f, heights("Соляной тракт", 165f, 1.3f)).let { assertTrue(it.state > 0f && it.length) }
        flapPlan(152f, 1f, heights("Соляной тракт", 155f, 1f)).let { assertTrue(it.state > 0f && it.length && it.name >= 17f) }
        flapPlan(177f, 1f, heights("Соляной тракт", 165f, 1f)).let { assertTrue(it.author && it.name >= 19f) }
        // Words that there are none are not told.
        flapPlan(213f, 1f, FlapHeights(20f, { 25f }, 0f, 0f) { 1 to 30f }).let { assertTrue(!it.length && !it.author && it.state > 0f) }
    }

    @Test
    fun aDrawnCoverTakesEveryTitle() {
        assertEquals(1, posterTitle(listOf("Часовщик"), 170f, narrow.width).second.size)
        assertTrue(posterTitle(listOf("Часовщик"), 170f, narrow.width).first >= 54f)
        val (size, lines) = posterTitle(long.split(' '), 170f, narrow.width)
        assertTrue(lines.all { narrow.width(it) * size <= 170.5f })
    }
}
