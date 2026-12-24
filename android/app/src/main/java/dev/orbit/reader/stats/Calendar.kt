package dev.orbit.reader.stats

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import java.time.temporal.TemporalAdjusters

// Calendar numbers of the core (yyyymmdd, yyyymm) and how they are named for the reader.
// Plain functions without Android, so that they can be tested.

/** The same five spans as `ReportSpan` of the core, in the order of the switch. */
enum class Span { Day, Week, Month, Year, All }

private val MONTHS = listOf(
    "январь", "февраль", "март", "апрель", "май", "июнь",
    "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"
)
private val MONTHS_OF = listOf(
    "января", "февраля", "марта", "апреля", "мая", "июня",
    "июля", "августа", "сентября", "октября", "ноября", "декабря"
)
private val MONTHS_SHORT = listOf(
    "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"
)
private val WEEKDAYS = listOf(
    "понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"
)
val WEEKDAYS_SHORT = listOf("Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс")

fun dateOf(number: Int): LocalDate =
    LocalDate.of(number / 10000, number / 100 % 100, number % 100)

fun numberOf(date: LocalDate): Int = date.year * 10000 + date.monthValue * 100 + date.dayOfMonth

fun addDays(number: Int, days: Int): Int = numberOf(dateOf(number).plusDays(days.toLong()))

/** Whole days from one date to another, negative when `to` is earlier. */
fun daysBetween(from: Int, to: Int): Int = ChronoUnit.DAYS.between(dateOf(from), dateOf(to)).toInt()

/** 0 for Monday .. 6 for Sunday. */
fun weekday(number: Int): Int = dateOf(number).dayOfWeek.value - 1

/** First and last day of the period with this day inside. */
fun boundsOf(span: Span, date: Int): Pair<Int, Int> {
    val day = dateOf(date)
    return when (span) {
        Span.Day, Span.All -> date to date
        Span.Week -> {
            val monday = day.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
            numberOf(monday) to numberOf(monday.plusDays(6))
        }
        Span.Month -> numberOf(day.withDayOfMonth(1)) to numberOf(YearMonth.from(day).atEndOfMonth())
        Span.Year -> day.year * 10000 + 101 to day.year * 10000 + 1231
    }
}

/** A day inside the period `step` periods later (or earlier, when negative). */
fun shift(span: Span, date: Int, step: Int): Int {
    // From the first day: the 31st has no neighbour in a month of 30 days.
    val start = dateOf(boundsOf(span, date).first)
    val by = step.toLong()
    return numberOf(
        when (span) {
            Span.Day -> start.plusDays(by)
            Span.Week -> start.plusWeeks(by)
            Span.Month -> start.plusMonths(by)
            Span.Year -> start.plusYears(by)
            Span.All -> start
        }
    )
}

/** Whether the period is the one that is going on now. */
fun isCurrent(span: Span, date: Int, today: Int): Boolean =
    span == Span.All || boundsOf(span, date).let { (from, to) -> today in from..to }

fun monthShort(month: Int): String = MONTHS_SHORT[month - 1]

/** "22 декабря", with the year when it is not the year of `today`. */
fun dayMonth(number: Int, today: Int): String {
    val year = number / 10000
    val text = "${number % 100}$NBSP${MONTHS_OF[number / 100 % 100 - 1]}"
    return if (year == today / 10000) text else "$text$NBSP$year"
}

/** "22 дек" for the edges of charts. */
fun dayMonthShort(number: Int): String = "${number % 100}$NBSP${monthShort(number / 100 % 100)}"

/** "среда, 16 декабря" */
fun fullDay(number: Int, today: Int): String = "${WEEKDAYS[weekday(number)]}, ${dayMonth(number, today)}"

/** "Ср, 16 декабря" where there is no room for more. */
fun shortDay(number: Int, today: Int): String = "${WEEKDAYS_SHORT[weekday(number)]}, ${dayMonth(number, today)}"

/** "Декабрь 2026" from yyyymm. */
fun monthTitle(month: Int): String =
    MONTHS[month % 100 - 1].replaceFirstChar(Char::uppercase) + NBSP + month / 100

/** A name of a period: the line to read first, and a quieter one that may be empty. */
data class PeriodName(val title: String, val detail: String)

fun periodName(span: Span, date: Int, today: Int): PeriodName {
    val current = isCurrent(span, date, today)
    val (from, to) = boundsOf(span, date)
    return when (span) {
        Span.Day -> when (daysBetween(date, today)) {
            0 -> PeriodName("Сегодня", fullDay(date, today))
            1 -> PeriodName("Вчера", fullDay(date, today))
            else -> PeriodName(dayMonth(date, today), WEEKDAYS[weekday(date)])
        }
        Span.Week -> when {
            current -> PeriodName("Эта неделя", range(from, to, today))
            isCurrent(span, shift(span, date, 1), today) -> PeriodName("Прошлая неделя", range(from, to, today))
            else -> PeriodName(range(from, to, today), "неделя")
        }
        Span.Month -> PeriodName(monthTitle(date / 100), if (current) "этот месяц" else "")
        Span.Year -> PeriodName("${date / 10000}${NBSP}год", if (current) "этот год" else "")
        Span.All -> PeriodName("Всё время", "")
    }
}

/** "15–21 декабря", "30 ноября – 6 декабря". */
fun range(from: Int, to: Int, today: Int): String = when {
    from / 100 == to / 100 -> "${from % 100}–${dayMonth(to, today)}"
    from / 10000 == to / 10000 ->
        "${from % 100}$NBSP${MONTHS_OF[from / 100 % 100 - 1]} – ${dayMonth(to, today)}"
    // Over the New Year both years are said.
    else -> "${dayMonth(from, 0)} – ${dayMonth(to, 0)}"
}
