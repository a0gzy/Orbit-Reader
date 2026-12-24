package dev.orbit.reader.stats

import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.core.MapChapter
import java.util.Random
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.math.sqrt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BookMathTest {
    private val today = 20261223

    private fun words(count: Int, seed: Long = 5) = Random(seed).let { r -> List(count) { 1500 + r.nextInt(4500) } }
    private fun map(words: List<Int>, chapter: Int, within: Float, speed: Int = 200) =
        BookMap(words.map { MapChapter("", it.toUInt(), 0u) }, chapter.toUInt(), within, speed)
    private fun day(date: Int, minutes: Int, words: Int = minutes * 200) = DayTotal(date.toUInt(), minutes * 60.0, words.toULong())
    private fun plain(text: String) = text.replace(NBSP, " ").replace(THIN, " ")

    @Test
    fun placesAndSharesAreInverse() {
        for (count in listOf(1, 2, 12, 41, 257)) {
            val scale = ChapterScale(words(count))
            assertEquals(0f, scale.share(0f), 0f)
            assertEquals(1f, scale.share(count.toFloat()), 1e-6f)
            for (step in 0..200) {
                val place = count * step / 200f
                assertEquals("$count chapters, place $place", place, scale.place(scale.share(place)), 0.02f)
            }
            for (chapter in 0 until count) assertEquals(chapter, scale.chapter(scale.place(scale.start(chapter) + 1e-6f)))
        }
        // Pictures without words can still be pointed at.
        val empty = ChapterScale(listOf(0, 0, 0, 0))
        assertEquals(0.5f, empty.share(2f), 1e-6f)
    }

    @Test
    fun wideRowNeverLeavesItsEndsAndNeverTurnsBack() {
        val books = listOf(
            words(41), words(97), words(257),
            // A last chapter ten times as long as the others, and one that is nearly the whole book.
            words(40) + 90_000, words(60) + 4_000_000, listOf(3, 0, 1) + words(100),
        )
        for (words in books) for (room in listOf(360f, 716f, 2200f)) {
            val scale = ChapterScale(words)
            val row = ChapterRow(scale, words, room, 26f, 40f, 132f)
            assertEquals(words.size * 26 <= room, row.whole)
            assertTrue(row.length >= room - 0.01f)
            var before = -1f
            for (step in 0..2000) {
                val place = words.size * step / 2000f
                val push = row.push(place)
                assertTrue("${words.size} chapters, room $room, place $place: $push", push >= -0.01f && push <= row.length - room + 0.01f)
                assertTrue(push >= before - 0.001f)
                before = push
                if (row.whole) continue
                // Both rows have the chosen place at the same x, give or take half a chapter or its neighbour.
                val near = (scale.chapter(place) - 1..scale.chapter(place) + 1).filter { it in words.indices }
                val half = near.maxOf { row.left(it + 1) - row.left(it) } / 2 + 0.1f
                assertTrue(abs(row.x(place) - push - scale.share(place) * room) <= half)
            }
            // The first and the last chapter are seen whole when they are chosen.
            assertEquals(0f, row.push(0.5f), 0.01f)
            assertEquals(row.length - room, row.push(words.size - 0.5f), 0.5f)
        }
    }

    @Test
    fun pushAndPlaceAreInverse() {
        val words = words(257)
        val row = ChapterRow(ChapterScale(words), words, 358f, 34f, 40f, 132f)
        assertFalse(row.whole)
        for (chapter in 0 until 257) assertEquals(chapter, row.placeFor(row.push(chapter + 0.5f)).toInt())
        assertEquals(0.5f, row.placeFor(-50f), 1e-3f)
        assertEquals(256.5f, row.placeFor(1e9f), 1e-3f)
    }

    @Test
    fun sharesTheRoomWithoutHidingShortChapters() {
        val widths = chapterWidths(listOf(3000, 3000, 100, 0, 40000), 358f, 26f)
        assertEquals(358f, widths.sum(), 0.01f)
        assertTrue(widths.all { it >= 25.99f })
        assertEquals(widths[0], widths[1], 0f)
        assertTrue(widths[4] > 200)
        // Nobody needs more than the share of the words.
        val even = chapterWidths(listOf(1000, 2000, 1000), 400f, 26f)
        assertEquals(listOf(100f, 200f, 100f), even.toList())
    }

    @Test
    fun takesNumbersFromTheTitles() {
        fun names(vararg titles: String) = chapterNames(titles.toList()).map { it.number to it.name }
        assertEquals(
            listOf("" to "Пролог", "1" to "Начало", "2" to "Дорога", "3" to "", "" to "Послесловие"),
            names("Пролог", "Глава 1. Начало", "Глава 2: Дорога", "ГЛАВА 3", "Послесловие")
        )
        assertEquals(listOf("212" to "Имя", "213" to "Тень", "214" to "Дым"), names("Глава 212 – Имя", "213. Тень", "Том 2. Глава 214. Дым"))
        assertEquals(
            listOf("4.5" to "Интерлюдия", "IV" to "Стена", "12-13" to "Две сразу"),
            names("Глава 4.5. Интерлюдия", "Глава IV. Стена", "Главы 12-13. Две сразу")
        )
        // No numbers of its own: counted here. A year at the beginning is not a number of a chapter.
        assertEquals(listOf("1" to "1984 год", "2" to "Зима", "3" to ""), names("1984 год", "Зима", "  "))
        assertEquals(listOf("1" to "Глава первая", "2" to "Глава вторая"), names("Глава первая", "Глава вторая"))
        assertEquals(listOf("1" to "Начало пути"), names("Глава 1\n Начало   пути"))
    }

    @Test
    fun choosesRoundNumbersOfTheBook() {
        // The number of a part is no number of a chapter, and none is torn in two.
        assertEquals(List(20) { "${it + 1}" to "Часть ${it + 1}" }, chapterNames(List(20) { "Часть ${it + 1}" }).map { it.number to it.name })
        assertEquals(listOf("3" to "Лёд", "4" to "Соль"), chapterNames(listOf("Книга 10. Глава 3. Лёд", "Книга 10. Глава 4. Соль")).map { it.number to it.name })
        // As the contents count them: a title page and the name of a part are none, with numbers of their own or without.
        assertEquals(listOf("" to "Начало", "1" to "Лёд", "" to "Часть вторая", "2" to "Соль"), chapterNames(listOf("Начало", "Лёд", "Часть вторая", "Соль"), listOf(0, 1, 0, 2)).map { it.number to it.name })
        assertEquals(listOf("" to "Начало", "" to "Пролог", "1" to "", "2" to "", "" to "Эпилог"), chapterNames(listOf("Начало", "Пролог", "Глава 1", "Глава 2", "Эпилог"), listOf(0, 1, 2, 3, 4)).map { it.number to it.name })
        val names = chapterNames(List(97) { if (it == 0) "Пролог" else "Глава ${212 + it}" })
        assertEquals(listOf("220", "240", "260", "280", "300"), roundChapters(names, 20).map { names[it].number })
    }

    @Test
    fun countsWhatIsLeft() {
        val map = map(listOf(1000, 2000, 3000, 500), 1, 0.25f)
        assertEquals(1500, map.wordsLeftHere())
        assertEquals(0, map.wordsUntil(0))
        assertEquals(0, map.wordsUntil(1))
        assertEquals(1500, map.wordsUntil(2))
        assertEquals(4500, map.wordsUntil(3))
        assertEquals(5000, map.wordsLeft())
        assertEquals(1.25f, map.place, 1e-6f)
        assertEquals(25, readingMinutes(5000, 200))
        assertEquals(26, readingMinutes(5001, 200))
        assertEquals(0, readingMinutes(5000, 0))
    }

    @Test
    fun tellsAboutAChapter() {
        val map = map(listOf(1000, 2000, 3000, 500), 1, 0.25f)
        assertEquals("Имя" to "5 мин, 1 000 слов · прочитана", chapterLines(map, 0, "Имя").let { plain(it.first) to plain(it.second) })
        assertEquals("Имя" to "осталось 8 из 10 мин", chapterLines(map, 1, "Имя").let { plain(it.first) to plain(it.second) })
        assertEquals("15 мин, 3 000 слов" to "до неё 8 мин", chapterLines(map, 2, "").let { plain(it.first) to plain(it.second) })
        // Without a speed only words are known.
        assertEquals("Имя" to "3 000 слов", chapterLines(map(listOf(1000, 2000, 3000), 1, 0.5f, 0), 2, "Имя").let { plain(it.first) to plain(it.second) })
    }

    @Test
    fun ticksStandApart() {
        assertEquals(1 to 10, chapterTicks(34, 900f, 11f))
        assertEquals(5 to 10, chapterTicks(97, 900f, 11f))
        assertEquals(5 to 10, chapterTicks(257, 900f, 11f))
        assertEquals(10 to 50, chapterTicks(700, 900f, 11f))
    }

    @Test
    fun percentAlwaysFindsAPlaceNearTheLamp() {
        // The orbit of a phone and of a tablet with covers of every shape: everything in dp, as BookOrbit gives it, the label as wide as it is measured there.
        for (size in listOf(220f, 300f, 330f, 340f, 392f)) for (slope in listOf(1.15f, 1.35f, 1.4f, 1.5f, 1.6f, 1.75f)) {
            val unit = (size / 330).coerceIn(0.68f, 1.3f)
            val ring = size / 2 - 21 * unit
            val half = ring * coverPart(unit) / sqrt(1 + slope * slope)
            val room = OrbitRoom(ring - 4, ring + 17 * unit, half + 7, half * slope + 4, size / 2, size / 2)
            for (percent in 1..99) {
                val angle = percent / 100.0 * 2 * PI - PI / 2
                val x = (ring * cos(angle)).toFloat()
                val y = (ring * sin(angle)).toFloat()
                val letters = 36 * unit
                val wide = letters * if (percent < 10) 1.27f else 1.73f
                val about = "size $size, slope $slope, $percent %"
                val spot = percentSpot(room, x, y, listOf(17 * unit, 13 * unit, 10 * unit), wide, letters * FIGURE_HIGH, 1.5f)
                assertNotNull(about, spot)
                // Beside the cover of a book it stands in its full size; only an almost square one leaves less room.
                if (slope in 1.4f..1.6f) assertTrue("$about: ${spot!!.part}", spot!!.part >= 0.84f)
                val width = wide * spot!!.part / 2
                val height = letters * FIGURE_HIGH * spot.part / 2
                val far = hypot((abs(spot.x - x) - width).coerceAtLeast(0f), (abs(spot.y - y) - height).coerceAtLeast(0f))
                assertTrue("$about: $far from the lamp", far in 10 * unit - 0.01f..36 * unit)
                assertTrue(about, abs(spot.x) + width <= size / 2 && abs(spot.y) + height <= size / 2)
                assertFalse("$about: on the cover", abs(spot.x) - width < half && abs(spot.y) - height < half * slope)
            }
        }
        assertNull(percentPlace(OrbitRoom(50f, 60f, 48f, 48f, 60f, 60f), 50f, 0f, listOf(10f), 30f, 14f, 2f))
    }

    @Test
    fun newsTakeNothingOutOfAHand() {
        val words = List(20) { 1000 }
        val cursor = ChapterCursor(map(words, 5, 0.5f), -1)
        assertEquals(5, cursor.chapter)
        // The map shows the place of the reader: it goes along with him.
        cursor.learn(map(words, 6, 0.1f))
        assertEquals(6 to null, cursor.home to cursor.chosen)
        assertEquals(6.5f, cursor.place, 0f)
        // A finger is on another chapter while he reads on elsewhere.
        cursor.follow(11.7f, still = false)
        cursor.learn(map(words, 7, 0f))
        assertEquals(7 to 11, cursor.home to cursor.chosen)
        assertEquals(11.7f, cursor.place, 0f)
        // He arrives at the chapter that is chosen: there is nothing to go back from any more.
        cursor.learn(map(words, 11, 0f))
        assertNull(cursor.chosen)
        assertEquals(11, cursor.chapter)
        // Another text under the same name: a place in the old one means nothing.
        cursor.follow(18.2f, still = false)
        cursor.learn(map(List(12) { 1000 }, 3, 0f))
        assertEquals(12, cursor.scale.count)
        assertTrue(cursor.chapter < 12)
    }

    @Test
    fun aChosenTempoStaysWhenNewsCome() {
        val state = ForecastState(600, 30f, 0f)
        assertEquals(20, state.wait)
        // Nobody has touched it: it follows the present tempo.
        state.learn(500, 25f)
        assertEquals(25f, state.pace, 0f)
        // Under the finger nothing changes, not even the days that are drawn for it.
        state.follow(50f)
        state.learn(400, 20f)
        assertEquals(500 to 50f, state.left to state.pace)
        state.release()
        assertEquals(400 to 50f, state.left to state.pace)
        assertTrue(state.moved)
        assertEquals(20f, state.start, 0f)
        state.learn(300, 22f)
        assertEquals(6, state.wait)
    }

    @Test
    fun sliderGoesThroughEveryMinute() {
        val stops = paceStops(34f)
        assertEquals(5, stops.first())
        assertEquals(240, stops.last())
        for (minutes in listOf(5f, 7f, 34f, 60f, 100f, 240f)) assertEquals(minutes, stopToPace(stops, paceToStop(stops, minutes)).toFloat(), 0.01f)
        assertEquals(5, stopToPace(stops, -3f))
        assertEquals(240, stopToPace(stops, 99f))
        // Who reads four minutes a day, or five hours, finds himself on the slider too.
        assertEquals(listOf(2, 5), paceStops(4f).take(2))
        assertEquals(listOf(1, 5), paceStops(1f).take(2))
        assertEquals(listOf(240, 360), paceStops(300f).takeLast(2))
        assertTrue(paceToStop(paceStops(4f), 4f) in 0.1f..0.9f)
    }

    @Test
    fun countsDaysToTheEndAsTheCoreDoes() {
        assertEquals(1, daysToFinish(10, 30f))
        assertEquals(1, daysToFinish(30, 30f))
        assertEquals(2, daysToFinish(31, 30f))
        assertEquals(16, daysToFinish(520, 34f))
        // Pulled to a day the end stays on that day.
        for (days in 1..400) assertEquals(days, daysToFinish(520, 520f / days))
    }

    @Test
    fun namesTheLastDay() {
        assertEquals("завтра", plain(forecastDay(1, today)))
        assertEquals("7 января", plain(forecastDay(15, today)))
        assertEquals("22 декабря 2029", plain(forecastDay(1095, today)))
        assertEquals("в 2042 году", plain(forecastDay(5600, today)))
    }

    @Test
    fun readsTheTempoOfTwoWeeks() {
        assertEquals(0f, bookTempo(emptyList(), today), 0f)
        // Since the first day, when that is later than two weeks ago: pauses count.
        assertEquals(30f, bookTempo(listOf(day(20261220, 60), day(20261221, 0), day(20261222, 60)), today), 0.01f)
        val long = (0..40).map { day(addDays(today, it - 40), 28) }
        assertEquals(28f, bookTempo(long, today), 0.01f)
        assertEquals(0f, bookTempo(listOf(day(20261101, 90)), today), 0f)
    }

    @Test
    fun theWayEndsOnTheDayOfTheForecast() {
        val today = 20261223
        // Read until yesterday: every day has its place.
        WaySpan(20261215, 8, today, 17).let { assertEquals(listOf(9, 17, 20270109), listOf(it.passed, it.ahead, it.last)) }
        // Put aside for three months: the pause is drawn shorter, the end stays where the forecast has it.
        WaySpan(20260808, 36, today, 160).let { assertEquals(listOf(125, 160, 20270601), listOf(it.passed, it.ahead, it.last)) }
        // Too far to be drawn: the way ends today.
        WaySpan(20261215, 8, today, 900).let { assertEquals(listOf(9, 0, today), listOf(it.passed, it.ahead, it.last)) }
        // Read to the end long ago.
        WaySpan(20260927, 38, today, 0).let { assertEquals(listOf(38, 0, 20261103), listOf(it.passed, it.ahead, it.last)) }
    }

    @Test
    fun tellsTheWayOnlyWhenItLeadsToThePlace() {
        val days = listOf(day(20261220, 10, 2000), day(20261221, 0), day(20261222, 20, 4000))
        val way = wayOf(days, 1000, 20_000, 0.36f)!!
        assertEquals(4, way.size)
        // To the last digit, or the page would say 35 % beside the 36 % of the orbit.
        assertEquals(0.36f, way.last(), 0f)
        for (percent in 1..99) wayOf(days, 1000, 19_444, percent / 100f)?.let { assertEquals(percent / 100f, it.last(), 0f) }
        assertEquals(0.051f, way[0], 0.001f)
        assertEquals(0.154f, way[1], 0.001f)
        assertEquals("a pause", way[1], way[2], 0f)
        // Begun elsewhere, read twice, no text here.
        assertNull(wayOf(days, 0, 20_000, 0.8f))
        assertNull(wayOf(days, 90_000, 20_000, 0.36f))
        assertNull(wayOf(days, 0, 0, 0.36f))
        assertNull(wayOf(emptyList(), 0, 20_000, 0.36f))
    }

    @Test
    fun namesTheChaptersOfADay() {
        val scale = ChapterScale(listOf(1000, 1000, 1000, 1000))
        assertEquals(0..0, scale.chaptersBetween(0f, 0.2f))
        assertEquals(0..1, scale.chaptersBetween(0.1f, 0.5f))
        assertEquals(2..2, scale.chaptersBetween(0.5f, 0.75f))
        assertEquals(3..3, scale.chaptersBetween(0.9f, 1f))
        val names = chapterNames(listOf("Пролог", "Глава 1", "Глава 2", "Глава 3"))
        assertEquals(3, chapterCount(names))
        assertEquals(2, chapterCount(chapterNames(listOf("Пролог", "Море"))))
        assertEquals("глава 1", plain(chaptersInWords(names, 0..1)))
        assertEquals("главы 1–3", plain(chaptersInWords(names, 0..3)))
        assertEquals("", chaptersInWords(names, 0..0))
    }

    @Test
    fun laysOutTheDaysByWeeks() {
        val days = (0..9).map { day(addDays(20261214, it), if (it == 4 || it == 5) 0 else 20) }
        val span = BookSpan(days, 20261223)
        assertEquals(20261214, span.monday)
        assertEquals(2, span.weeks)
        assertEquals(0 to 9, span.first to span.last)
        assertEquals(9, span.lastRead(1))
        assertNull(BookSpan(days, 20261230).lastRead(2))
        assertEquals(20261223, span.date(span.index(20261223)))
        assertEquals(7, span.week(0).size)
        // An empty day gives way to its nearest neighbour, the later one of two.
        assertEquals(3, span.nearest(4))
        assertEquals(6, span.nearest(5))
        assertEquals(9, span.nearest(13))
        assertEquals("с 21 до 23 ч", plain(bookHoursInWords(List(24) { if (it in 21..22) 900.0 else 0.0 })))
        assertEquals("между 8 и 23 ч", plain(bookHoursInWords(List(24) { if (it == 8 || it == 22) 900.0 else 0.0 })))
        assertEquals("", bookHoursInWords(null))
    }

    @Test
    fun showsAPauseButNotAnEmptyYear() {
        val days = listOf(day(20261201, 20), day(20261202, 20))
        assertEquals(20261202, lastBookDay(days, 20261223, true))
        assertEquals(20261202, lastBookDay(days, 20261223, false))
        assertEquals(20261210, lastBookDay(days, 20261210, false))
    }

    @Test
    fun leavesRoomForTheDaysAhead() {
        assertEquals(1 + 9 + 26, ForecastField(520, 34f, 9).count)
        assertEquals(10, ForecastField(20, 34f, 0).ahead)
        // Years ahead leave no room for the days behind.
        assertEquals(0, ForecastField(40_000, 34f, 14).behind)
    }
}
