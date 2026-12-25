package dev.orbit.reader.stats

import dev.orbit.reader.say.Language
import dev.orbit.reader.say.Say
import dev.orbit.reader.say.decimal
import dev.orbit.reader.say.many
import dev.orbit.reader.say.pick
import dev.orbit.reader.say.t
import kotlin.math.abs
import kotlin.math.roundToLong

// Words around the numbers of the statistics; they stand in text/<language>/app.stats.json. Plain functions without Android.

/** Keeps a number with its unit on one line. */
const val NBSP = "\u00A0"
/** Between thousands: "14 200". */
const val THIN = "\u202F"
/** Between two facts of equal weight: "54 мин · 12 091 слово". It may end a line, but never begins one. */
const val DOT = "$NBSP\u00B7 "

fun days(count: Int): String = many("ui.days", count)
fun words(count: Long): String = many("ui.words", count)

// Large numbers go by thousands and millions. In Chinese they go by ten thousands and by hundred millions, and its words for them mean these.
internal val thousand: Long get() = if (Say.language == Language.Zh) 10_000 else 1000
internal val million: Long get() = thousand * thousand

/** Words where there is little room: "940", "45,9 тыс.", "312 тыс.", "5,5 млн"; that they are words is said elsewhere. */
fun shortWords(count: Long, between: String = NBSP): String = when {
    count >= million - thousand / 2 -> t("ui.million.short", "n" to decimal(count.toDouble() / million))
    count >= thousand * 100 - thousand / 20 -> t("ui.thousand.short", "n" to decimal(count.toDouble() / thousand, 0))
    count >= thousand -> t("ui.thousand.short", "n" to decimal(count.toDouble() / thousand))
    else -> grouped(count)
}.replace(NBSP, between)

/** "5,5 млн слов", "312 тыс. слов", and every digit as long as they are few. */
fun briefWords(count: Long): String = when {
    count < 99_950 -> words(count)
    count < million - thousand / 2 -> t("app.stats.words.thousands", "n" to decimal(count.toDouble() / thousand, 0))
    else -> t("app.stats.words.millions", "n" to decimal(count.toDouble() / million))
}

/** 14200 as "14 200"; four digits are split too, so columns of numbers look the same. */
fun grouped(number: Long): String = dev.orbit.reader.say.grouped(number)

/** A number and its unit, apart: large figures draw the unit smaller. */
data class Figure(val number: String, val unit: String)

/** A phrase taken apart into its number, which is drawn large, and its words, which are not. */
private fun apart(phrase: String, number: String) = listOf(Figure(number, phrase.replace(number, "").trim()))

/** Full hours of a time and the minutes over them; from 100 hours on, minutes say nothing any more. */
private fun clockOf(seconds: Double): Pair<Long, Long> {
    val minutes = (seconds.coerceAtLeast(0.0) / 60).toLong()
    return minutes / 60 to if (minutes >= 6000) 0L else minutes % 60
}

/** Hours and minutes of a time, each with its unit. */
fun durationParts(seconds: Double): List<Figure> {
    val (hours, minutes) = clockOf(seconds)
    return listOfNotNull(
        if (hours > 0) Figure(grouped(hours), t("ui.unit.h")) else null,
        if (hours == 0L || minutes > 0) Figure("$minutes", t("ui.unit.m")) else null,
    )
}

/** Words in large figures; from a million on nobody counts the hundreds: "2,23 млн слов". */
fun wordsParts(count: Long): List<Figure> = when {
    count < 1_000_000 -> grouped(count).let { apart(many("ui.words", count), it) }
    // Only in Chinese: 5 521 102 are 552 times ten thousand.
    count < million -> decimal(count.toDouble() / thousand, 0).let { apart(t("app.stats.words.thousands", "n" to it), it) }
    else -> decimal(count.toDouble() / million, 2).let { apart(t("app.stats.words.millions", "n" to it), it) }
}

/** "5 ч 20 мин", "7 мин", "меньше минуты", "0 мин". */
fun duration(seconds: Double): String {
    if (seconds > 0 && seconds < 60) return t("ui.less.than.minute")
    val (hours, minutes) = clockOf(seconds)
    return when {
        hours == 0L -> t("ui.m", "m" to minutes)
        minutes == 0L -> t("ui.h", "h" to grouped(hours))
        else -> t("ui.hm", "h" to hours, "m" to minutes)
    }
}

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
    return if (value == 0L && fraction > 0) t("ui.percent.less") else t("ui.percent", "n" to value)
}

/** How much of a book is read; 100 % only at the very end, as on the shelf. */
fun progress(fraction: Float): Int {
    val value = fraction.coerceIn(0f, 1f) * 100f
    return if (value >= 99.95f) 100 else value.toInt().coerceAtMost(99)
}

/** Stands before the name of the week before: the page draws one of its pale columns there, so that the words explain the figure. In the tables "{column}". */
const val COLUMN_SIGN = "\uFFFC"

// The period before in three sentences. One that goes on is compared with the same elapsed part of the one before.

/** "чем вчера", after "на 40 мин больше". */
private fun then(span: Span, current: Boolean): String = when (span) {
    Span.Day -> if (current) t("app.stats.then.yesterday") else t("app.stats.then.day")
    Span.Week -> if (current) t("app.stats.then.this.week", "column" to COLUMN_SIGN) else t("app.stats.then.week", "column" to COLUMN_SIGN)
    Span.Month -> if (current) t("app.stats.then.this.month") else t("app.stats.then.month")
    Span.Year -> if (current) t("app.stats.then.this.year") else t("app.stats.then.year")
    Span.All -> ""
}

/** "столько же, сколько вчера" */
private fun same(span: Span, current: Boolean): String = when (span) {
    Span.Day -> if (current) t("app.stats.same.yesterday") else t("app.stats.same.day")
    Span.Week -> if (current) t("app.stats.same.this.week", "column" to COLUMN_SIGN) else t("app.stats.same.week", "column" to COLUMN_SIGN)
    Span.Month -> if (current) t("app.stats.same.this.month") else t("app.stats.same.month")
    Span.Year -> if (current) t("app.stats.same.this.year") else t("app.stats.same.year")
    Span.All -> ""
}

/** "вчера чтения не было": then there are no columns to explain either. */
private fun none(span: Span, current: Boolean): String = when (span) {
    Span.Day -> if (current) t("app.stats.none.yesterday") else t("app.stats.none.day")
    Span.Week -> if (current) t("app.stats.none.this.week") else t("app.stats.none.week")
    Span.Month -> if (current) t("app.stats.none.this.month") else t("app.stats.none.month")
    Span.Year -> if (current) t("app.stats.none.this.year") else t("app.stats.none.year")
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
    if (previous < least) return if (amount < least) null else none(span, current)
    val difference = amount - previous
    return when {
        abs(difference) < least -> same(span, current)
        // The day is not over: "less than yesterday" at breakfast would be a reproach.
        span == Span.Day && current && difference < 0 -> t("app.stats.until.yesterday", "amount" to say(-difference))
        difference > 0 -> t("app.stats.more", "amount" to say(difference), "then" to then(span, current))
        else -> t("app.stats.less", "amount" to say(-difference), "then" to then(span, current))
    }
}

/** Names of the devices of a report by id: phones and tablets cannot be told apart. */
fun deviceNames(devices: List<Pair<String, Boolean>>): Map<String, String> {
    val names = LinkedHashMap<String, String>()
    val others = devices.filter { (id, own) -> if (own) names[id] = t("app.stats.device.own"); !own }
        .map { it.first }.sorted()
    // By the words themselves: whatever a language calls alike gets numbers.
    for ((kind, ids) in others.groupBy(::deviceKind)) {
        ids.forEachIndexed { index, id -> names[id] = if (ids.size == 1) kind else t("app.stats.device.numbered", "name" to kind, "n" to index + 1) }
    }
    return names
}

private fun deviceKind(id: String): String = when {
    id.startsWith("desktop") -> t("app.stats.device.computer")
    id.startsWith("android") -> t("app.stats.device.android")
    else -> t("app.stats.device.other")
}

/** "21–22 ч": one hour of the day, or a longer stretch when `length` says so. */
fun hourRange(hour: Int, length: Int = 1): String = t("ui.hours.range", "from" to hour, "to" to (hour + length - 1) % 24 + 1)

/** The heading of the block with the goal; one day is not a row yet. */
fun streakTitle(current: Int, readToday: Boolean): String = when {
    current > 1 -> many("app.stats.row.days", current)
    current == 0 -> t("app.stats.row.none")
    readToday -> t("app.stats.row.today")
    else -> t("app.stats.row.yesterday")
}

/** The row of days in words, for the block with the goal. */
fun streakText(current: Int, best: Int, readToday: Boolean): String = when {
    current == 0 && best == 0 -> t("app.stats.row.none.how")
    current == 0 -> t("app.stats.row.again", "days" to days(best))
    current >= best && best > 1 -> t("app.stats.row.best")
    best > current -> t("app.stats.row.record", "days" to days(best))
    readToday -> t("app.stats.row.tomorrow")
    else -> t("app.stats.row.go.on")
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
fun BookName.place(): String = when {
    series.isEmpty() || title.startsWith(series, ignoreCase = true) -> ""
    number.isEmpty() -> t("app.stats.book.series", "series" to series)
    else -> t("app.stats.book.place", "series" to series, "n" to number)
}

// ---- Sentences with numbers in them -----------------------------------------
// The numbers stand between asterisks: the page sets them in stronger letters.

private val COLUMN = Regex("$COLUMN_SIGN[ $NBSP]?")

/** What a screen reader says, and what the tests compare. */
fun unmarked(text: String): String = text.replace("*", "").replace(COLUMN, "")

/** Two remarks after each other, "Читали каждый день. Больше всего по субботам": the last one has no full stop. */
internal fun List<String>.sentences(): String = reduceOrNull { all, next -> t("app.stats.sentences", "first" to all, "second" to next) }.orEmpty()

/** Parts of a list with commas between them. */
internal fun List<String>.listed(): String = reduceOrNull { all, next -> t("ui.list", "a" to all, "b" to next) }.orEmpty()

/** "*53 566* слов, *224* в минуту"; without a speed only the words. */
fun wordsText(words: Long, speed: Int): String =
    if (speed > 0) many("app.stats.words.read.speed", words, "speed" to speed) else many("app.stats.words.read", words)

/** "1 ч 11 мин · 15 820 слов". */
fun amounts(seconds: Double, words: Long): String = "${duration(seconds)}$DOT${words(words)}"

/** What was read before days were counted: it belongs to the total, but to no month. */
fun undatedText(byWords: Boolean, seconds: Double, words: Long, since: String): String =
    if (byWords) t("app.stats.undated.words", "date" to since, "words" to words(words))
    else t("app.stats.undated.time", "date" to since, "time" to duration(seconds))

/** The same the other way round, when the words stand in large figures above. */
fun timeText(seconds: Double, speed: Int): String =
    if (speed > 0) many("app.stats.time.speed", speed, "time" to duration(seconds)) else "*${duration(seconds)}*"

/** What the large figures leave out: the words while they show time, the time while they show words. */
fun otherText(byWords: Boolean, seconds: Double, words: Long, speed: Int): String =
    if (byWords) timeText(seconds, speed) else wordsText(words, speed)

/** "Читали *16* дней из *23*, в такие дни по *52 мин*". */
fun activeText(active: Int, days: Int, seconds: Double): String {
    if (active <= 0 || days == 1) return ""
    val each = duration(seconds / active)
    return when {
        active >= days -> t("app.stats.active.every", "time" to each)
        active == 1 -> t("app.stats.active.one", "all" to days)
        else -> many("app.stats.active", active, "all" to days, "time" to each)
    }
}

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
        millimetres < 9.5 -> t("app.stats.paper.mm", "n" to millimetres.roundToLong().coerceAtLeast(1))
        millimetres < 995 -> t("app.stats.paper.cm", "n" to (millimetres / 10).roundToLong())
        else -> t("app.stats.paper.m", "n" to decimal(millimetres / 1000))
    }
}

/** "Это около *8 900* страниц, стопка бумаги в *45 см*"; null for the first pages. */
fun paperText(words: Long): String? {
    val pages = pagesOf(words)
    return if (pages < 20) null else many("app.stats.paper", pages, "height" to paperHeight(words))
}

/**
 * The habit in words: "Чаще всего по вечерам, с *21* до *24*, это *41 %* чтения".
 * Null while there is too little to speak of a habit.
 */
fun habitText(hours: List<Double>): String? {
    val (from, length) = peakHours(hours) ?: return null
    val end = (from + length - 1) % 24 + 1
    val part = when ((from + length / 2) % 24) {
        in 5..10 -> 0
        in 11..16 -> 1
        in 17..22 -> 2
        else -> 3
    }
    val share = (0 until length).sumOf { hours[(from + it) % 24] } / hours.sum()
    return t("app.stats.habit", "part" to pick("app.stats.habit.parts", part), "from" to from, "to" to end, "share" to percent(share))
}

/** "Больше всего по субботам", when one day of the week really stands out; `week` as in the report, 7 x 24. */
fun favouriteDay(week: List<Double>): String? {
    if (week.size != 168) return null
    val days = week.chunked(24) { it.sum() }
    val best = days.indices.maxBy { days[it] }
    val others = (days.sum() - days[best]) / 6
    return if (others > 0 && days[best] > others * 1.3) t("app.stats.habit.day", "days" to pick("app.stats.habit.weekdays", best)) else null
}

/** One place after the comma and only when needed: "1,5". */
internal fun short(number: Double): String = decimal(number)

/** "в понедельник", "во вторник". */
fun onWeekday(day: Int): String = pick("app.stats.on.weekday", weekday(day))

/** A day inside a sentence: "сегодня", in a week "в понедельник", in a month "20 декабря". */
fun dayWhen(day: Int, today: Int, span: Span): String = when {
    day == today -> t("ui.today")
    span == Span.Week -> onWeekday(day)
    else -> dayMonth(day, today)
}

/** "Начато *9* книг, дочитано *3*". */
fun shelfText(begun: Int, finished: Int): String =
    if (finished > 0) many("app.stats.shelf", begun, "finished" to finished) else many("app.stats.shelf.none", begun)
