package dev.orbit.reader.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HorizonMathTest {
    private val bow = Bow(0f, 1200f, 400f, 26f)
    private val today = Today(listOf(Piece(8f, 8.5f, "a", 1800.0), Piece(20f, 20.03f, "b", 100.0)), 31, 60)

    @Test
    fun hoursLieFromSideToSide() {
        assertEquals(listOf(0f, 300f, 600f, 1200f), listOf(0f, 6f, 12f, 24f).map(bow::x))
        // The lamp of now stays whole at midnight.
        assertEquals(9f to 1191f, bow.now(0f) to bow.now(24f))
    }

    @Test
    fun twoMinutesAreSeenToo() {
        val (from, to) = bow.span(today.pieces[1])
        assertTrue(to - from >= PIECE)
        assertEquals(400f to 425f, bow.span(today.pieces[0]))
    }

    @Test
    fun aFingerFindsTheNearestPiece() {
        fun at(x: Float, hour: Float = 22f) = bow.markAt(today, hour, x)
        val (first, second) = today.pieces.map { it.mark }
        assertEquals(first, at(410f))
        assertEquals(first, at(440f))
        assertNull(at(600f))
        assertEquals(second, at(1010f))
        assertEquals(NOW, at(1095f))
        // A piece that ends just now is meant rather than the lamp beside it.
        assertEquals(second, at(1004f, hour = 20.2f))
        assertEquals(NOW, bow.markAt(Today(), 12f, 610f))
        assertNull(bow.markAt(Today(), 12f, 700f))
    }

    private fun book(id: String, name: String) = Book(id, name, "", "", "", null, Way.Reading, 0.3f, 0, false, 10, null, null)
    private fun plain(text: String) = text.replace('\u00A0', ' ')

    /** News may bring a piece before the one that was asked about: the answer stays with its own. */
    @Test
    fun anAnswerKeepsToItsPiece() {
        val books = listOf(book("a", "Северный маяк"), book("b", "Часовщик")).associateBy { it.id }
        fun answer(today: Today, mark: Mark, open: String? = null) = answerOf(today, mark, 20.25f, open, books::get)
        val asked = today.pieces[1].mark
        val news = today.copy(pieces = listOf(Piece(6f, 6.2f, "a", 700.0)) + today.pieces)
        assertEquals(listOf("20–21 ч, 1 мин", "Часовщик", "b"), answer(news, asked)!!.let { listOf(plain(it.about), it.name, it.book?.id) })
        assertNull(answer(today.copy(pieces = today.pieces.take(1)), asked))
        // The book of the sky does not come to the sky, and one that has gone neither.
        assertNull(answer(today, asked, open = "b")!!.book)
        assertEquals("Книги больше нет на полке", plain(answer(Today(listOf(Piece(8f, 9f, "x", 60.0))), Mark(8f, "x"))!!.name))
        assertEquals("Сейчас 20:15" to "До цели ещё 29 мин", answer(today, NOW)!!.let { plain(it.about) to plain(it.name) })
    }

    @Test
    fun theDayInWords() {
        fun said(today: Today) = plain(dayInWords(today, 20.25f) { mapOf("a" to "Северный маяк")[it] })
        assertEquals("Сегодня: 8–9 ч, «Северный маяк», 30 мин; 20–21 ч, книга не на полке, 1 мин. Сейчас 20:15", said(today))
        assertEquals("Сегодня: ещё не читали. Сейчас 20:15", said(Today()))
    }

    /** What stands about today never needs more room than there is. */
    @Test
    fun theWordsAboutTodayFindTheirRoom() {
        fun told(room: Float, minutes: Float = 100f, aim: Float = 60f, done: Boolean = false) = toldToday(room, 50f, minutes, aim, done)
        assertEquals(TodayTold(named = true, aimed = true), told(210f))
        assertEquals(TodayTold(named = false, aimed = true), told(209f))
        assertEquals(TodayTold(named = true, aimed = false), told(209f, done = true))
        // The goal is worth slightly smaller letters. Without room for it the word has to do, then the minutes alone, and at last they get smaller.
        assertEquals(TodayTold(named = false, aimed = true, size = 0.9f), told(159f))
        assertEquals(TodayTold(named = true, aimed = false), told(150f, aim = 90f))
        assertEquals(TodayTold(named = false, aimed = false), told(149f, aim = 90f))
        assertEquals(TodayTold(named = false, aimed = false, size = 0.8f), told(80f))
        assertEquals(TodayTold(named = true, aimed = false), told(400f, aim = 0f))
    }

    @Test
    fun theCoreCountsByHoursAndNothingMoreIsClaimed() {
        assertEquals("8–9\u00A0ч, 30\u00A0мин", whenRead(today.pieces[0]))
        assertEquals("19–21\u00A0ч, 1\u00A0ч\u00A010\u00A0мин", whenRead(Piece(19f, 20.2f, "a", 4200.0)))
        assertEquals("23–24\u00A0ч, меньше минуты", whenRead(Piece(23f, 23.01f, "a", 30.0)))
        assertEquals(listOf("19:50", "24:00", "9:00", "0:05"), listOf(19.84f, 24f, 8.999f, 0.083f).map(::clockText))
    }

    @Test
    fun theGoalInWords() {
        assertEquals("До цели ещё 29\u00A0мин", goalText(today))
        assertEquals("Цель на сегодня достигнута", goalText(Today(minutes = 60, goal = 60)))
        assertEquals("Цель на день не поставлена", goalText(Today(minutes = 5)))
    }

    @Test
    fun theDialGoesInStepsOfFiveMinutes() {
        for (minutes in LEAST_GOAL..MOST_GOAL step 5) assertEquals(minutes, dialMinutes((dialAngle(minutes.toFloat()) / 360f + 1f) % 1f))
        // The gap below belongs to its nearer end.
        assertEquals(MOST_GOAL to LEAST_GOAL, dialMinutes(0.47f) to dialMinutes(0.53f))
        assertEquals(listOf(65, 55), listOf(goalStep(60, true), goalStep(60, false)))
        assertEquals(listOf(45, 40), listOf(goalStep(42, true), goalStep(42, false)))
        assertEquals(listOf(180, 5, 240), listOf(goalStep(180, true), goalStep(5, false), goalStep(240, true)))
    }
}
