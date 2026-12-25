package dev.orbit.reader.stats

import dev.orbit.reader.say.list
import dev.orbit.reader.say.pick
import dev.orbit.reader.say.sentence
import dev.orbit.reader.say.t
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import java.time.temporal.TemporalAdjusters

// Calendar numbers of the core (yyyymmdd, yyyymm) and how they are named for the reader: the order of a date stands in
// text/<language>/ui.json. Plain functions without Android, so that they can be tested.

/** The same five spans as `ReportSpan` of the core, in the order of the switch. */
enum class Span { Day, Week, Month, Year, All }

/** "Пн" .. "Вс", as they begin a line; inside of one they stand as "ui.weekdays.short" has them. */
val WEEKDAYS_SHORT: List<String> get() = list("ui.weekdays.short").map(::sentence)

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

/** "декабрь" for 12, as it stands in the middle of a line. */
fun monthName(month: Int): String = pick("ui.months", month - 1)

fun monthShort(month: Int): String = pick("ui.months.short", month - 1)

/** "среда" */
fun weekdayName(number: Int): String = pick("ui.weekdays", weekday(number))

/** The day as it stands before its month: in some languages the first has an ending. */
private fun dayOf(number: Int): String = if (number % 100 == 1) t("ui.day.first") else "${number % 100}"

/** "декабря" */
private fun ofMonth(number: Int): String = pick("ui.months.of", number / 100 % 100 - 1)

/** "22 декабря", with the year when it is not the year of `today`. */
fun dayMonth(number: Int, today: Int): String =
    if (number / 10000 == today / 10000) t("ui.date", "day" to dayOf(number), "month" to ofMonth(number))
    else t("ui.date.year", "day" to dayOf(number), "month" to ofMonth(number), "year" to number / 10000)

/** "22 дек" for the edges of charts. */
fun dayMonthShort(number: Int): String = t("ui.date.short", "day" to number % 100, "month" to pick("ui.months.of.short", number / 100 % 100 - 1))

/** "среда, 16 декабря" */
fun fullDay(number: Int, today: Int): String = t("ui.date.week", "weekday" to weekdayName(number), "date" to dayMonth(number, today))

/** "Ср, 16 декабря" where there is no room for more. */
fun shortDay(number: Int, today: Int): String =
    sentence(t("ui.date.week", "weekday" to pick("ui.weekdays.short", weekday(number)), "date" to dayMonth(number, today)))

/** "декабрь" from yyyymm as it stands in the middle of a line, with the year when it is not the year of `today`. */
fun monthYear(month: Int, today: Int): String =
    if (month / 100 == today / 10000) monthName(month % 100) else t("ui.month.year", "month" to monthName(month % 100), "year" to month / 100)

/** "Декабрь 2026" from yyyymm. */
fun monthTitle(month: Int): String = sentence(monthYear(month, 0))

/** A name of a period: the line to read first, and a quieter one that may be empty. */
data class PeriodName(val title: String, val detail: String)

fun periodName(span: Span, date: Int, today: Int): PeriodName {
    val current = isCurrent(span, date, today)
    val (from, to) = boundsOf(span, date)
    return when (span) {
        Span.Day -> when (daysBetween(date, today)) {
            0 -> PeriodName(sentence(t("ui.today")), fullDay(date, today))
            1 -> PeriodName(sentence(t("ui.yesterday")), fullDay(date, today))
            else -> PeriodName(dayMonth(date, today), weekdayName(date))
        }
        Span.Week -> when {
            current -> PeriodName(t("app.stats.title.this.week"), range(from, to, today))
            isCurrent(span, shift(span, date, 1), today) -> PeriodName(t("app.stats.title.last.week"), range(from, to, today))
            else -> PeriodName(range(from, to, today), t("app.stats.title.week.under"))
        }
        Span.Month -> PeriodName(monthTitle(date / 100), if (current) t("app.stats.title.month.under") else "")
        Span.Year -> PeriodName(t("app.stats.title.year", "year" to date / 10000), if (current) t("app.stats.title.year.under") else "")
        Span.All -> PeriodName(t("ui.span.all"), "")
    }
}

/** "15–21 декабря", "30 ноября – 6 декабря"; a year that is not the one of `today` is said once, at the end. */
fun range(from: Int, to: Int, today: Int): String {
    val year = to / 10000
    val present = year == today / 10000
    val month = ofMonth(to)
    return when {
        from / 100 == to / 100 && present -> t("ui.range.days", "a" to from % 100, "b" to to % 100, "month" to month)
        from / 100 == to / 100 -> t("ui.range.days.year", "a" to from % 100, "b" to to % 100, "month" to month, "year" to year)
        // Over the New Year both years are said.
        from / 10000 != year -> t("ui.range", "from" to dayMonth(from, 0), "to" to dayMonth(to, 0))
        present -> t("ui.range", "from" to dayMonth(from, from), "to" to dayMonth(to, to))
        else -> t("ui.range.year", "from" to dayMonth(from, from), "to" to dayMonth(to, to), "year" to year)
    }
}
