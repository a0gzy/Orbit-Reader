package dev.orbit.reader.stats

import java.util.Random
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TextsTest {
    private fun plain(text: String?) = text?.replace(NBSP, " ")?.replace(THIN, " ")

    @Test
    fun choosesRussianForms() {
        val forms = listOf(0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 101, 111, 112).map { plain(days(it)) }
        assertEquals(
            listOf(
                "0 дней", "1 день", "2 дня", "4 дня", "5 дней", "11 дней", "12 дней", "14 дней",
                "21 день", "22 дня", "25 дней", "101 день", "111 дней", "112 дней"
            ), forms
        )
        assertEquals("14 201 слово", plain(words(14_201)))
    }

    @Test
    fun groupsThousands() {
        assertEquals("999", grouped(999))
        assertEquals("1${THIN}000", grouped(1000))
        assertEquals("1${THIN}234${THIN}567", grouped(1_234_567))
    }

    @Test
    fun saysDurations() {
        assertEquals("0 мин", plain(duration(0.0)))
        assertEquals("меньше минуты", plain(duration(59.0)))
        assertEquals("7 мин", plain(duration(7 * 60 + 59.0)))
        assertEquals("1 ч", plain(duration(3600.0)))
        assertEquals("5 ч 20 мин", plain(duration(5 * 3600 + 20 * 60.0)))
        assertEquals("1 234 ч", plain(duration(1234 * 3600 + 60.0)))
        assertEquals(listOf(Figure("5", "ч"), Figure("4", "мин")), durationParts(5 * 3600 + 240.0))
    }

    @Test
    fun roundsForecasts() {
        assertEquals("5 ч 20 мин", plain(roughDuration(322)))
        assertEquals("35 мин", plain(roughDuration(33)))
        assertEquals("7 мин", plain(roughDuration(7)))
        assertEquals("12 ч", plain(roughDuration(725)))
    }

    @Test
    fun roundsShares() {
        assertEquals("28 %", plain(percent(0.284)))
        assertEquals("< 1 %", plain(percent(0.001)))
        assertEquals("0 %", plain(percent(0.0)))
        assertEquals(99, progress(0.998f))
        assertEquals(100, progress(1f))
    }

    @Test
    fun comparesWithThePeriodBefore() {
        val hour = 3600.0
        fun say(span: Span, current: Boolean, now: Double, before: Double, earlier: Boolean = true) =
            plain(comparison(span, current, now, before, earlier)?.let(::unmarked))
        assertEquals(
            "на 40 мин больше, чем к этому дню прошлой недели", say(Span.Week, true, hour + 2400, hour)
        )
        assertEquals("на 1 ч меньше, чем месяцем раньше", say(Span.Month, false, hour, 2 * hour))
        assertEquals("до вчерашнего ещё 30 мин", say(Span.Day, true, hour / 2, hour))
        assertEquals("столько же, сколько вчера", say(Span.Day, true, hour, hour + 20))
        assertEquals("вчера чтения не было", say(Span.Day, true, hour, 0.0))
        // Nothing was counted before: there is nothing to be better than.
        assertNull(say(Span.Week, true, hour, 0.0, earlier = false))
        assertNull(say(Span.All, true, hour, 0.0))
        // The number is the only thing that stands out in the sentence.
        assertEquals("на *1 ч* меньше, чем месяцем раньше", plain(comparison(Span.Month, false, hour, 2 * hour, true)))
        assertEquals("на *1 200 слов* больше, чем вчера", plain(comparison(Span.Day, true, 5_000L, 3_800L, true)))
        assertEquals("столько же, сколько вчера", comparison(Span.Day, true, 5_000L, 4_950L, true))
        // The week before is drawn beside its name, but only where there is something to draw.
        assertTrue(COLUMN_SIGN in comparison(Span.Week, false, 2 * hour, hour, true)!!)
        assertTrue(COLUMN_SIGN !in comparison(Span.Week, false, 2 * hour, 0.0, true)!!)
    }

    @Test
    fun saysWhatWasRead() {
        fun told(text: String?) = plain(text)?.let(::unmarked)
        assertEquals("53 566 слов, 224 в минуту", told(wordsText(53_566, 224)))
        assertEquals("1 слово", told(wordsText(1, 0)))
        assertEquals("3 ч 58 мин, 224 слова в минуту", told(timeText(3 * 3600 + 58 * 60.0, 224)))
        assertEquals("Читали 2 дня из 3, в такие дни по 2 ч", told(activeText(2, 3, 4 * 3600.0)))
        assertEquals("Читали каждый день, по 1 ч", told(activeText(7, 7, 7 * 3600.0)))
        // One day of one is said by the number above it.
        assertEquals("", activeText(1, 1, 3600.0))
        assertEquals("Читали 1 день из 5", told(activeText(1, 5, 3600.0)))
        assertEquals("Начато 9 книг, дочитано 3", told(shelfText(9, 3)))
        assertEquals("Начата 1 книга, до конца пока ни одной", told(shelfText(1, 0)))
        assertEquals("Начато 2 книги, дочитано 1", told(shelfText(2, 1)))
        assertEquals("Сегодня 21 мин, до цели 9 мин", told(todayText(21 * 60 + 20.0, 30)))
        assertEquals("Сегодня 31 мин, цель выполнена", told(todayText(31 * 60.0, 30)))
        assertEquals("Сегодня 0 мин", told(todayText(0.0, 0)))
    }

    @Test
    fun turnsWordsIntoPaper() {
        fun told(text: String?) = plain(text)?.let(::unmarked)
        // 250 words a page, a leaf of two pages is a tenth of a millimetre.
        assertEquals("Это около 13 100 страниц, стопка бумаги в 66 см", told(paperText(3_275_000)))
        assertEquals("Это около 750 страниц, стопка бумаги в 4 см", told(paperText(186_480)))
        assertEquals("Это около 40 страниц, стопка бумаги в 2 мм", told(paperText(10_000)))
        assertEquals("1,1 м", plain(paperHeight(5_707_582)))
        assertEquals("1 мм", plain(paperHeight(300)))
        assertEquals("99 см", plain(paperHeight(4_960_000)))
        assertEquals("1 м", plain(paperHeight(4_990_000)))
        assertNull(paperText(3_000))
        assertEquals(listOf(Figure("2,23", "млн${NBSP}слов")), wordsParts(2_230_000))
        assertEquals(listOf(Figure("3", "млн${NBSP}слов")), wordsParts(3_000_000))
        assertEquals("999 999" to "слов", wordsParts(999_999).single().let { plain(it.number) to it.unit })
    }

    @Test
    fun findsTheHabit() {
        fun hours(vararg read: Pair<Int, Double>) = List(24) { hour -> read.firstOrNull { it.first == hour }?.second ?: 0.0 }
        fun told(text: String?) = plain(text)?.let(::unmarked)
        assertEquals(
            "Чаще всего по вечерам, с 21 до 24, это 75 % чтения",
            told(habitText(hours(21 to 900.0, 22 to 900.0, 23 to 900.0, 8 to 900.0)))
        )
        assertEquals("Чаще всего ночью, с 23 до 2, это 100 % чтения", told(habitText(hours(23 to 900.0, 0 to 900.0, 1 to 900.0))))
        assertEquals("Чаще всего по утрам, с 7 до 8, это 100 % чтения", told(habitText(hours(7 to 900.0))))
        assertNull(habitText(hours()))
        val saturday = List(168) { if (it / 24 == 5) 300.0 else 100.0 }
        assertEquals("Больше всего по субботам", favouriteDay(saturday))
        assertNull(favouriteDay(List(168) { 100.0 }))
    }

    @Test
    fun takesTitlesApart() {
        val book = bookName("Долгая серия. Том 4. Наблюдатель звёзд", "Долгая серия", "4")
        assertEquals(BookName("Наблюдатель звёзд", "Долгая серия", "4"), book)
        assertEquals("«Долгая серия», книга 4", plain(book.place()))
        // Said by the title alone, the shelf knows no series.
        assertEquals(BookName("Пепел", "Долгая серия", "6"), bookName("Долгая серия. Том 6. Пепел", "", ""))
        assertEquals(BookName("Северный маяк", "Хроники побережья", "1"), bookName("Северный маяк", "Хроники побережья", "1"))
        assertEquals("Маяки и люди", bookName("Маяки и люди", "Маяк", "2").title)
        // A volume without a name of its own keeps what it has, or all of them would be called alike.
        assertEquals("Дальняя связь. Книга 2", bookName("Дальняя связь. Книга 2", "Дальняя связь", "2").title)
        assertEquals("", bookName("Дальняя связь. Книга 2", "Дальняя связь", "2").place())
        assertEquals("Долгая серия, том 3", bookName("Долгая серия, том 3", "", "").title)
        assertEquals("Книга вторая", bookName("Серия: книга вторая", "Серия", "").title)
        assertEquals("", bookName("Часовщик", "", "").place())
        assertEquals("Письма с${NBSP}орбиты", tied("Письма с орбиты"))
        assertEquals("Дом у${NBSP}реки и${NBSP}на${NBSP}горе", tied("Дом у реки и на горе"))
        // A number inside a name is not a volume.
        assertEquals("Тысяча звёзд над озером", bookName("Тысяча звёзд над озером", "", "").title)
        assertEquals("Атом 7", bookName("Атом 7", "", "").title)
        for (title in listOf("Томск", "Книга джунглей", "Анатомия 2 рассказа")) assertEquals(title, bookName(title, "", "").title)
        // The series is the title itself, or only begins like it.
        assertEquals("Дюна", bookName("Дюна", "Дюна", "1").title)
        assertEquals("Дюна 10", bookName("Дюна 10", "Дюна", "10").title)
        assertEquals("Серия", bookName("Серия", "Сер", "").title)
    }

    @Test
    fun namesDaysInSentences() {
        assertEquals("сегодня", dayWhen(20261222, 20261222, Span.Week))
        assertEquals("в понедельник", plain(dayWhen(20261221, 20261222, Span.Week)))
        assertEquals("11 декабря", plain(dayWhen(20261211, 20261222, Span.Month)))
    }

    @Test
    fun namesDevices() {
        val names = deviceNames(
            listOf("desktop-7" to false, "android-b" to false, "android-a" to true, "android-c" to false, "0f3" to false)
        ).mapValues { plain(it.value) }
        assertEquals("Это устройство", names["android-a"])
        assertEquals("Компьютер", names["desktop-7"])
        assertEquals("Другой Android 1", names["android-b"])
        assertEquals("Другой Android 2", names["android-c"])
        assertEquals("Другое устройство", names["0f3"])
    }

    @Test
    fun partsMakeTheWhole() {
        fun minutes(vararg parts: Double, whole: Double = parts.sum()) = addedUp(parts.toList(), whole).map { it / 60 }
        // 45:30 and 3:12:50 are 3 h 58 min, not 3 h 57 min: the one that lost most gets the minute.
        assertEquals(listOf(45.0, 193.0), minutes(45 * 60.0 + 30, 192 * 60.0 + 50))
        assertEquals(listOf(46.0, 192.0), minutes(45 * 60.0 + 50, 192 * 60.0 + 10))
        assertEquals(listOf(10.0, 20.0, 30.0), minutes(600.0, 1200.0, 1800.0))
        // A moment lost in reckoning is not a minute.
        assertEquals(listOf(30.0, 30.0), minutes(1799.9999, 1800.0, whole = 3600.0))
        assertEquals(listOf(30.0, 30.0), minutes(1800.0, 1800.0, whole = 3599.9999))
        // Seconds stay what they are, to be said in words.
        assertEquals(listOf(600.0, 20.0), addedUp(listOf(600.0, 20.0), 620.0))
        // Nobody adds up five books, and each has the number of its own page.
        val many = List(5) { 659.0 }
        assertEquals(many, addedUp(many, 3295.0))
        assertEquals(listOf(59.0), addedUp(listOf(59.0), 59.0))
        val random = Random(3)
        repeat(100) {
            val parts = List(2 + random.nextInt(3)) { 60 + random.nextInt(20_000).toDouble() }
            assertEquals((parts.sum() / 60).toInt(), addedUp(parts, parts.sum()).sumOf { (it / 60).toInt() })
        }
    }

    @Test
    fun saysWhatHasNoMonth() {
        assertEquals("До 27 февраля вы читали ещё 14 ч, по месяцам это время не разложено.", plain(unmarked(undatedText(false, 50_400.0, 186_480, "27 февраля"))))
        assertEquals("До 27 февраля вы прочли ещё 186 480 слов, по месяцам они не разложены.", plain(unmarked(undatedText(true, 50_400.0, 186_480, "27 февраля"))))
    }

    @Test
    fun saysHoursAndStreaks() {
        assertEquals("21–22 ч", plain(hourRange(21)))
        assertEquals("23–24 ч", plain(hourRange(23)))
        assertEquals("23–2 ч", plain(hourRange(23, 3)))
        assertEquals("Рекорд 31 день", plain(streakText(4, 31, true)))
        assertEquals("Начнётся заново с первой минуты чтения, рекорд 31 день", plain(streakText(0, 31, false)))
        // One day is not a row of days.
        assertEquals(
            listOf("Серия дней", "Серия началась сегодня", "Серия: 1 день", "2 дня подряд"),
            listOf(streakTitle(0, false), streakTitle(1, true), streakTitle(1, false), streakTitle(2, false)).map(::plain)
        )
        assertEquals("Это ваш рекорд", streakText(5, 5, true))
        // The day after the first one: skipping it would break the row.
        assertEquals("Почитайте сегодня, и серия вырастет", streakText(1, 1, false))
        assertEquals("Почитайте завтра, и серия вырастет", streakText(1, 1, true))
    }
}
