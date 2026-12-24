package dev.orbit.reader.stats

import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToLong

// Words around the numbers of the statistics. Plain functions without Android.

/** Keeps a number with its unit on one line. */
const val NBSP = "\u00A0"
/** Between thousands: "14 200". */
const val THIN = "\u202F"
/** Between two facts of equal weight: "54 мин · 12 091 слово". It may end a line, but never begins one. */
const val DOT = "$NBSP\u00B7 "

/** The Russian form for a count: "1 день", "2 дня", "5 дней". */
fun plural(count: Long, one: String, few: String, many: String): String {
    val tens = abs(count) % 100
    val last = tens % 10
    return when {
        tens in 11..14 -> many
        last == 1L -> one
        last in 2..4 -> few
        else -> many
    }
}

/** "5 дней": the number with its word. */
fun counted(count: Long, one: String, few: String, many: String): String =
    "${grouped(count)}$NBSP${plural(count, one, few, many)}"

fun days(count: Int): String = counted(count.toLong(), "день", "дня", "дней")
fun words(count: Long): String = counted(count, "слово", "слова", "слов")

/** Words where there is little room: "940", "45,9 тыс.", "312 тыс.", "5,5 млн"; that they are words is said elsewhere. */
fun shortWords(count: Long, between: String = NBSP): String = when {
    count >= 999_500 -> "${short(Math.round(count / 100_000.0) / 10.0)}${between}млн"
    count >= 99_950 -> "${Math.round(count / 1000.0)}${between}тыс."
    count >= 1000 -> "${short(Math.round(count / 100.0) / 10.0)}${between}тыс."
    else -> grouped(count)
}

/** "5,5 млн слов", "312 тыс. слов", and every digit as long as they are few. */
fun briefWords(count: Long): String = if (count < 99_950) words(count) else "${shortWords(count)}${NBSP}слов"

/** 14200 as "14 200"; four digits are split too, so columns of numbers look the same. */
fun grouped(number: Long): String {
    val digits = abs(number).toString()
    val text = digits.reversed().chunked(3).joinToString(THIN).reversed()
    return if (number < 0) "-$text" else text
}

/** A number and its unit, apart: large figures draw the unit smaller. */
data class Figure(val number: String, val unit: String)

/** Hours and minutes of a time; from 100 hours on, minutes say nothing any more. */
fun durationParts(seconds: Double): List<Figure> {
    val minutes = (seconds.coerceAtLeast(0.0) / 60).toLong()
    val hours = minutes / 60
    val rest = minutes % 60
    return when {
        hours >= 100 -> listOf(Figure(grouped(hours), "ч"))
        hours > 0 && rest == 0L -> listOf(Figure("$hours", "ч"))
        hours > 0 -> listOf(Figure("$hours", "ч"), Figure("$rest", "мин"))
        else -> listOf(Figure("$rest", "мин"))
    }
}

/** Words in large figures; from a million on nobody counts the hundreds: "2,23 млн слов". */
fun wordsParts(count: Long): List<Figure> =
    if (count < 1_000_000) listOf(Figure(grouped(count), plural(count, "слово", "слова", "слов")))
    else listOf(Figure(String.format(Locale.forLanguageTag("ru"), "%.2f", count / 1_000_000.0).trimEnd('0').trimEnd(','), "млн${NBSP}слов"))

/** "5 ч 20 мин", "7 мин", "меньше минуты", "0 мин". */
fun duration(seconds: Double): String =
    if (seconds > 0 && seconds < 60) "меньше минуты"
    else durationParts(seconds).joinToString(NBSP) { "${it.number}$NBSP${it.unit}" }

/** More parts than these nobody adds up in his head; then each rather keeps the number it has on its own page. */
private const val SUMMANDS = 4

/**
 * Times that are read as a sum, "45 мин" and "3 ч 13 мин" under "3 ч 58 мин": in whole minutes that together make those
 * of the whole. Rounded down one by one they would lack a minute or two, and that goes to the ones that lost most.
 */
fun addedUp(parts: List<Double>, whole: Double, most: Int = SUMMANDS): List<Double> {
    if (parts.size !in 2..most) return parts
    // Not all of the whole may be among the parts; a difference of less than a minute is only one of reckoning.
    val sum = parts.sum().let { if (abs(it - whole) < 60) whole else it }
    val minutes = parts.map { (it / 60).toLong() }.toLongArray()
    val lacking = (sum / 60).toLong() - minutes.sum()
    for (index in parts.indices.sortedByDescending { parts[it] % 60 }.take(lacking.coerceAtLeast(0).toInt())) minutes[index]++
    // Less than a minute is said in words.
    return parts.mapIndexed { index, part -> if (minutes[index] == 0L) part else minutes[index] * 60.0 }
}

/** A forecast is not known to the minute: "около" goes with round numbers. */
fun roughDuration(minutes: Int): String {
    val step = when {
        minutes >= 600 -> 60
        minutes >= 120 -> 10
        minutes >= 20 -> 5
        else -> 1
    }
    return duration((minutes.toDouble() / step).roundToLong() * step * 60.0)
}

/** "28 %"; a share that is there but rounds to nothing is "< 1 %". */
fun percent(fraction: Double): String {
    val value = (fraction * 100).roundToLong()
    return if (value == 0L && fraction > 0) "<${NBSP}1$NBSP%" else "$value$NBSP%"
}

/** How much of a book is read; 100 % only at the very end, as on the shelf. */
fun progress(fraction: Float): Int {
    val value = fraction.coerceIn(0f, 1f) * 100f
    return if (value >= 99.95f) 100 else value.toInt().coerceAtMost(99)
}

/** Stands before the name of the week before: the page draws one of its pale columns there, so that the words explain the figure. */
const val COLUMN_SIGN = "\uFFFC"

/** The period before, as it goes after "чем" and "сколько". */
private fun before(span: Span, current: Boolean): String = when (span) {
    Span.Day -> if (current) "вчера" else "накануне"
    // A period that goes on is compared with the same elapsed part of the one before.
    Span.Week -> if (current) "к${NBSP}этому дню $COLUMN_SIGN${NBSP}прошлой недели" else "$COLUMN_SIGN${NBSP}неделей раньше"
    Span.Month -> if (current) "к${NBSP}этому числу прошлого месяца" else "месяцем раньше"
    Span.Year -> if (current) "к${NBSP}этому дню прошлого года" else "годом раньше"
    Span.All -> ""
}

/**
 * The time against the period before in plain words, or null when there is nothing to say.
 * `earlier`: something was read before this period at all.
 */
fun comparison(span: Span, current: Boolean, seconds: Double, previous: Double, earlier: Boolean): String? =
    compared(span, current, seconds, previous, earlier, 60.0, ::duration)

/** The same for words. */
fun comparison(span: Span, current: Boolean, words: Long, previous: Long, earlier: Boolean): String? =
    compared(span, current, words.toDouble(), previous.toDouble(), earlier, 100.0) { words(it.toLong()) }

/** `least`: a smaller difference is none. */
private fun compared(
    span: Span, current: Boolean, amount: Double, previous: Double, earlier: Boolean, least: Double, say: (Double) -> String,
): String? {
    if (span == Span.All || !earlier && previous <= 0) return null
    val name = before(span, current)
    // Then there are no columns to explain either.
    if (previous < least) return if (amount < least) null else "${name.replace("$COLUMN_SIGN$NBSP", "")} чтения не было"
    val difference = amount - previous
    return when {
        abs(difference) < least -> "столько же, сколько $name"
        // The day is not over: "less than yesterday" at breakfast would be a reproach.
        span == Span.Day && current && difference < 0 -> "до вчерашнего ещё *${say(-difference)}*"
        difference > 0 -> "на *${say(difference)}* больше, чем $name"
        else -> "на *${say(-difference)}* меньше, чем $name"
    }
}

/** Names of the devices of a report by id: phones and tablets cannot be told apart. */
fun deviceNames(devices: List<Pair<String, Boolean>>): Map<String, String> {
    val names = LinkedHashMap<String, String>()
    val others = devices.filter { (id, own) -> if (own) names[id] = "Это устройство"; !own }
        .map { it.first }.sorted()
    for ((kind, ids) in others.groupBy(::deviceKind)) {
        ids.forEachIndexed { index, id -> names[id] = if (ids.size == 1) kind else "$kind$NBSP${index + 1}" }
    }
    return names
}

private fun deviceKind(id: String): String = when {
    id.startsWith("desktop") -> "Компьютер"
    id.startsWith("android") -> "Другой Android"
    else -> "Другое устройство"
}

/** "21–22 ч": one hour of the day, or a longer stretch when `length` says so. */
fun hourRange(hour: Int, length: Int = 1): String = "$hour–${(hour + length - 1) % 24 + 1}${NBSP}ч"

/** The heading of the block with the goal; one day is not a row yet. */
fun streakTitle(current: Int, readToday: Boolean): String = when {
    current > 1 -> "${days(current)} подряд"
    current == 0 -> "Серия дней"
    readToday -> "Серия началась сегодня"
    else -> "Серия: ${days(1)}"
}

/** The row of days in words, for the block with the goal. */
fun streakText(current: Int, best: Int, readToday: Boolean): String = when {
    current == 0 && best == 0 -> "Она начнётся с первой минуты чтения"
    current == 0 -> "Начнётся заново с${NBSP}первой минуты чтения, рекорд$NBSP${days(best)}"
    current >= best && best > 1 -> "Это ваш рекорд"
    best > current -> "Рекорд$NBSP${days(best)}"
    readToday -> "Почитайте завтра, и серия вырастет"
    else -> "Почитайте сегодня, и серия вырастет"
}

private val SMALL_WORD = Regex("""(?<![\p{L}\d])(\p{L}{1,2}) """)

/** Keeps "с" and "на" with the word they belong to, not alone at the end of a line. */
fun tied(text: String): String = text.replace(SMALL_WORD, "$1$NBSP")

/** A book of a series says its series, its number and then its name; here they are apart. */
data class BookName(val title: String, val series: String, val number: String)

private val VOLUME = Regex(
    """^(.*?)[\s.,:—–-]*(?<!\p{L})(?:том|книга|кн\.|т\.|vol\.?|volume|book)\s*(\d+(?:[.,]\d+)?)(?!\d)[\s.,:—–-]*(.*)$""",
    RegexOption.IGNORE_CASE
)

/** "Долгая серия. Том 4. Наблюдатель звёзд" is "Наблюдатель звёзд", the fourth of "Долгая серия". */
fun bookName(title: String, series: String, number: String): BookName {
    val whole = title.trim()
    var name = whole
    var from = series
    var place = number
    VOLUME.find(name)?.let { found ->
        val (before, volume, after) = found.destructured
        if (place.isEmpty()) place = volume
        if (from.isEmpty()) from = before
        // A volume without a name of its own keeps all it has, or all volumes would be called alike.
        if (after.isNotEmpty()) name = after
    }
    if (from.isNotEmpty() && name.length > from.length + 2 && name.startsWith(from, ignoreCase = true)) {
        val rest = name.substring(from.length)
        // "Маяк" is not a series of "Маяки", and "10" is not the name of "Маяк 10".
        if (!rest.first().isLetterOrDigit() && VOLUME.find(name) == null && rest.any(Char::isLetter)) name = rest.trimStart(' ', '.', ',', ':', '—', '–', '-')
    }
    return BookName(if (name.isEmpty() || name == whole) whole else name.replaceFirstChar(Char::uppercase), from, place)
}

/** "«Долгая серия», книга 4", or nothing for a book on its own and for one whose title says it already. */
fun BookName.place(): String =
    if (series.isEmpty() || title.startsWith(series, ignoreCase = true)) "" else "«$series»" + if (number.isEmpty()) "" else ", книга$NBSP$number"

// ---- Sentences with numbers in them -----------------------------------------
// The numbers stand between asterisks: the page sets them in stronger letters.

/** What a screen reader says, and what the tests compare. */
fun unmarked(text: String): String = text.replace("*", "").replace("$COLUMN_SIGN$NBSP", "")

/** "*53 566* слов, *224* в минуту"; without a speed only the words. */
fun wordsText(words: Long, speed: Int): String =
    strong(words, "слово", "слова", "слов") + if (speed > 0) ", *$speed* в${NBSP}минуту" else ""

/** "1 ч 11 мин · 15 820 слов". */
fun amounts(seconds: Double, words: Long): String = "${duration(seconds)}$DOT${words(words)}"

/** What was read before days were counted: it belongs to the total, but to no month. */
fun undatedText(byWords: Boolean, seconds: Double, words: Long, since: String): String =
    if (byWords) "До${NBSP}$since вы${NBSP}прочли ещё *${words(words)}*, по${NBSP}месяцам они не${NBSP}разложены."
    else "До${NBSP}$since вы${NBSP}читали ещё *${duration(seconds)}*, по${NBSP}месяцам это время не${NBSP}разложено."

/** The same the other way round, when the words stand in large figures above. */
fun timeText(seconds: Double, speed: Int): String =
    "*${duration(seconds)}*" + if (speed > 0) ", *$speed* ${plural(speed.toLong(), "слово", "слова", "слов")} в${NBSP}минуту" else ""

/** What the large figures leave out: the words while they show time, the time while they show words. */
fun otherText(byWords: Boolean, seconds: Double, words: Long, speed: Int): String =
    if (byWords) timeText(seconds, speed) else wordsText(words, speed)

/** "Читали *16* дней из *23*, в такие дни по *52 мин*". */
fun activeText(active: Int, days: Int, seconds: Double): String {
    if (active <= 0) return ""
    val each = if (active > 1) ", в${NBSP}такие дни по${NBSP}*${duration(seconds / active)}*" else ""
    if (active >= days) return if (days == 1) "" else "Читали каждый день, по${NBSP}*${duration(seconds / active)}*"
    return "Читали$NBSP*$active*$NBSP${plural(active.toLong(), "день", "дня", "дней")} из$NBSP*$days*$each"
}

private fun strong(count: Long, one: String, few: String, many: String): String =
    "*${grouped(count)}*$NBSP${plural(count, one, few, many)}"

/** Words on a page of a printed book. */
private const val PAGE_WORDS = 250.0
/** A leaf has two pages and is a tenth of a millimetre thick. */
private const val PAGE_MILLIMETRES = 0.05

/** Pages of a printed book for these words, not more exact than one can know it. */
fun pagesOf(words: Long): Long {
    val pages = words / PAGE_WORDS
    val step = when { pages >= 2000 -> 100; pages >= 200 -> 10; pages >= 30 -> 5; else -> 1 }
    return (pages / step).roundToLong() * step
}

fun paperMillimetres(words: Long): Double = words / PAGE_WORDS * PAGE_MILLIMETRES

/** How high these words would lie as paper: "66 см", "4 мм", "1,2 м". */
fun paperHeight(words: Long): String {
    val millimetres = paperMillimetres(words)
    return when {
        millimetres < 9.5 -> "${millimetres.roundToLong().coerceAtLeast(1)}${NBSP}мм"
        millimetres < 995 -> "${(millimetres / 10).roundToLong()}${NBSP}см"
        else -> "${short((millimetres / 100).roundToLong() / 10.0)}${NBSP}м"
    }
}

/** "Это около *8 900* страниц, стопка бумаги в *45 см*"; null for the first pages. */
fun paperText(words: Long): String? {
    val pages = pagesOf(words)
    if (pages < 20) return null
    return "Это около ${strong(pages, "страницы", "страниц", "страниц")}, стопка бумаги в$NBSP*${paperHeight(words)}*"
}

/**
 * The habit in words: "Чаще всего по вечерам, с *21* до *24*, это *41 %* чтения".
 * Null while there is too little to speak of a habit.
 */
fun habitText(hours: List<Double>): String? {
    val (from, length) = peakHours(hours) ?: return null
    val end = (from + length - 1) % 24 + 1
    val part = when ((from + length / 2) % 24) {
        in 5..10 -> "по утрам"
        in 11..16 -> "днём"
        in 17..22 -> "по вечерам"
        else -> "ночью"
    }
    val share = (0 until length).sumOf { hours[(from + it) % 24] } / hours.sum()
    return "Чаще всего $part, с${NBSP}*$from* до$NBSP*$end*, это *${percent(share)}* чтения"
}

private val WEEKDAYS_OFTEN = listOf(
    "по понедельникам", "по вторникам", "по средам", "по четвергам", "по пятницам", "по субботам", "по воскресеньям"
)

/** "Больше всего по субботам", when one day of the week really stands out; `week` as in the report, 7 x 24. */
fun favouriteDay(week: List<Double>): String? {
    if (week.size != 168) return null
    val days = week.chunked(24) { it.sum() }
    val best = days.indices.maxBy { days[it] }
    val others = (days.sum() - days[best]) / 6
    return if (others > 0 && days[best] > others * 1.3) "Больше всего ${WEEKDAYS_OFTEN[best]}" else null
}

/** One place after the comma and only when needed: "1,5". */
internal fun short(number: Double): String =
    if (number == Math.rint(number)) grouped(number.toLong())
    else String.format(Locale.forLanguageTag("ru"), "%.1f", number)

private val WEEKDAYS_ON = listOf(
    "в${NBSP}понедельник", "во${NBSP}вторник", "в${NBSP}среду", "в${NBSP}четверг", "в${NBSP}пятницу", "в${NBSP}субботу", "в${NBSP}воскресенье"
)

/** "в понедельник", "во вторник". */
fun onWeekday(day: Int): String = WEEKDAYS_ON[weekday(day)]

/** A day inside a sentence: "сегодня", in a week "в понедельник", in a month "20 декабря". */
fun dayWhen(day: Int, today: Int, span: Span): String = when {
    day == today -> "сегодня"
    span == Span.Week -> onWeekday(day)
    else -> dayMonth(day, today)
}

/** "Начато *9* книг, дочитано *3*". */
fun shelfText(begun: Int, finished: Int): String {
    val verb = if (plural(begun.toLong(), "one", "", "").isEmpty()) "Начато" else "Начата"
    return "$verb ${strong(begun.toLong(), "книга", "книги", "книг")}, " + if (finished > 0) "дочитано$NBSP*$finished*" else "до конца пока ни одной"
}
