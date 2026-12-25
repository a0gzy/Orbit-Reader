package dev.orbit.reader.stats

import dev.orbit.reader.core.BookMap
import dev.orbit.reader.core.BookReport
import dev.orbit.reader.core.DayTotal
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReadingStreak
import dev.orbit.reader.core.ReportBook
import dev.orbit.reader.core.ReportDevice
import dev.orbit.reader.core.ReportQuery
import dev.orbit.reader.core.ReportSpan
import dev.orbit.reader.data.Saver
import dev.orbit.reader.look.BookFace
import dev.orbit.reader.look.Tints
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// What the pages ask the library for, and the answers as they keep them. All of it runs beside the screen.

/** What does not depend on the period: the streak, everything ever read, the devices and the colours. */
internal class Overview(
    val today: Int, val streak: ReadingStreak, val all: ReadingReport,
    /** Books begun and read to the end, on whatever device. */
    val begun: Int, val finished: Int,
    /** The colour of every book, see [hueBooks]. */
    val hues: Map<String, HueChoice>,
    /** The book that is being read; null before the first one. */
    val current: CurrentBook?,
    /** An invented year of reading, see Example.kt. */
    val sample: Boolean,
    /** The books that got a colour, in the order of [booksToColour]. */
    val coloured: List<ReportBook> = emptyList(),
) {
    /** Shades belong to devices and not to places in a list, which change with the period. */
    val slots: Map<String, Int> = slotsOf(all.devices)
    val names: Map<String, String> get() = deviceNames(all.devices.map { it.device to it.own })
    /** Whether any reading has a day; right after the update only totals are known. */
    val dated: Boolean = all.bars.any { it.seconds > 0 }
    /** Days with reading so far. */
    val counted: Int = all.activeDays.toInt()
    /** The first counted day. */
    val since: Int = all.from.toInt()

    /** The same with other colours: a cover was seen, or the shelf has told of a new volume. */
    fun with(hues: Map<String, HueChoice>) = Overview(today, streak, all, begun, finished, hues, current, sample, coloured)

    /** Whether it says what the one before said; then the page stays as it is. */
    fun same(other: Overview?): Boolean = other != null && today == other.today && streak == other.streak && all == other.all && begun == other.begun &&
        finished == other.finished && hues == other.hues && current?.book == other.current?.book && sample == other.sample
}

/** The book of the moment, and in the first days its page: its chapters and what is left of it need no history. */
internal class CurrentBook(val book: ReportBook, val page: BookPage?)

/** Everything the page of a book tells, loaded at once so that nothing jumps in later. */
internal class BookPage(
    val today: Int, val report: BookReport, val map: BookMap?,
    /** Minutes a day in the last two weeks, 0 when nobody knows, and whether they are about this book. */
    val pace: Float, val ofBook: Boolean,
) {
    /** Minutes of reading that are left. Without a speed of its own the map cannot tell; the core may know one from other books. */
    val left: Int = if (report.percent >= DONE) 0
    else map?.let { readingMinutes(it.wordsLeft(), it.wordsPerMinute) }?.takeIf { it > 0 } ?: report.minutesLeft?.toInt() ?: 0
}

/** A report with the question it answers. A week knows the one before it, too, and a year what was read of every book on every day. */
internal class Answer(
    val span: Span, val date: Int, val report: ReadingReport, val sample: Boolean, val before: ReadingReport? = null, val year: YearBooks? = null,
) {
    fun same(other: Answer?): Boolean =
        other != null && span == other.span && date == other.date && sample == other.sample && report == other.report && before == other.before
}

/** The books of a year by days: with them the ring has the colours of the books, and a lit book its days. */
internal class YearBooks(months: List<ReadingReport>) {
    /** The book read longest on a day, for at least a minute. */
    val top: Map<Int, String>
    val days: Map<String, List<DayTotal>>

    init {
        val longest = HashMap<Int, String>()
        val read = LinkedHashMap<String, ArrayList<DayTotal>>()
        for (month in months) for (bar in month.bars) {
            var most = 0.0
            month.books.forEachIndexed { index, book ->
                val seconds = bar.books.getOrNull(index) ?: 0.0
                if (seconds <= 0) return@forEachIndexed
                read.getOrPut(book.id) { ArrayList() } += DayTotal(bar.key, seconds, bar.bookWords.getOrNull(index) ?: 0uL)
                if (seconds > most) {
                    most = seconds
                    if (seconds >= 60) longest[bar.key.toInt()] = book.id
                }
            }
        }
        top = longest
        days = read
    }
}

/** This device is always the first shade, the others follow in the order of their ids. */
internal fun slotsOf(devices: List<ReportDevice>): Map<String, Int> {
    val others = devices.filterNot { it.own }.map { it.device }.sorted()
    return devices.filter { it.own }.associate { it.device to 0 } +
        others.mapIndexed { index, id -> id to index + 1 }
}

private fun Span.core(): ReportSpan = when (this) {
    Span.Day -> ReportSpan.DAY
    Span.Week -> ReportSpan.WEEK
    Span.Month -> ReportSpan.MONTH
    Span.Year -> ReportSpan.YEAR
    Span.All -> ReportSpan.ALL
}

internal suspend fun loadReport(
    library: OrbitLibrary, span: Span, date: Int, today: Int, book: String? = null, sample: Boolean = false,
): ReadingReport = withContext(Dispatchers.IO) {
    // The last page of a book that was just closed may still be on its way to the disk.
    Saver.flush()
    val report = library.readingReport(ReportQuery(span = span.core(), date = date.toUInt(), today = today.toUInt(), bookId = book, sample = sample))
    report.oneComputer().addedUp().let { if (span == Span.Day) it.hoursAddedUp() else it }
}

/** The books and the devices of a period are read as a sum. */
internal fun ReadingReport.addedUp(): ReadingReport {
    val times = addedUp(books.map { it.seconds }, seconds)
    val shares = addedUp(devices.map { it.seconds }, seconds)
    return copy(
        books = books.mapIndexed { index, book -> book.copy(seconds = times[index]) },
        devices = devices.mapIndexed { index, device -> device.copy(seconds = shares[index]) }
    )
}

/** So are the hours of a day: those of a book make up its time, one by one on the dial and several in a row in the diary. */
internal fun ReadingReport.hoursAddedUp(): ReadingReport {
    val times = books.mapIndexed { index, book -> addedUp(bars.map { it.books[index] }, book.seconds, most = bars.size) }
    return copy(bars = bars.mapIndexed { hour, bar ->
        val read = times.map { it[hour] }
        bar.copy(seconds = read.sum(), books = read)
    })
}

/**
 * The report of a period. A week asks for the one before it, to stand behind it for comparison. A year asks for its
 * months: their bars are days, and a month costs the core next to nothing.
 */
internal suspend fun loadAnswer(library: OrbitLibrary, span: Span, date: Int, today: Int, sample: Boolean): Answer {
    val report = loadReport(library, span, date, today, null, sample)
    val before = if (span != Span.Week || !report.hasEarlier) null else loadReport(library, span, shift(span, date, -1), today, null, sample)
    val months = if (span != Span.Year || report.seconds < 1) null
    else report.bars.filter { it.seconds > 0 }.map { loadReport(library, Span.Month, it.key.toInt() * 100 + 1, today, null, sample) }
    return Answer(span, date, report, sample, before, months?.let { withContext(Dispatchers.Default) { YearBooks(it) } })
}

internal suspend fun loadOverview(library: OrbitLibrary, tints: Tints, today: Int, sample: Boolean): Overview {
    val all = loadReport(library, Span.All, today, today, null, sample)
    val summary = withContext(Dispatchers.IO) { library.readingSummary(sample) }
    val streak = withContext(Dispatchers.IO) { library.readingStreak(today.toUInt(), sample) }
    val current = currentBook(all, if (sample) null else withContext(Dispatchers.IO) { library.lastBook() })
    // Chapters and what is left are shown as long as there is little else: in the first days and on
    // a day on which nothing was read yet.
    val early = all.activeDays.toInt() < EARLY_DAYS || streak.todaySeconds < 60
    val coloured = booksToColour(all, if (sample) emptyList() else withContext(Dispatchers.IO) { library.books() })
    return Overview(
        today, streak, all, summary.started.toInt(), summary.finished.toInt(), hueBooks(tints, coloured),
        current?.let { CurrentBook(it, if (early) loadBookPage(library, it.id, today, sample) else null) },
        sample, coloured,
    )
}

/** What decides about the colours of a book, for one that left the shelf or was opened before the library was. */
internal val BookReport.face: BookFace get() = BookFace(id, title, series.ifEmpty { null }, number.replace(',', '.').toFloatOrNull(), coverPath)

/** The page of a book; null when the core knows nothing about it. */
internal suspend fun loadBookPage(library: OrbitLibrary, id: String, today: Int, sample: Boolean): BookPage? {
    Saver.flush()
    return withContext(Dispatchers.IO) {
        val report = runCatching { library.bookReport(id, today.toUInt(), sample) }.getOrNull() ?: return@withContext null
        val map = runCatching { library.bookMap(id, sample) }.getOrNull()?.takeIf { it.chapters.isNotEmpty() }
        // Two evenings are no tempo yet; then the reading of all books says more, or nobody knows.
        val own = steadyBookTempo(report.days, today)
        val any = if (own > 0f) 0f else steadyBookTempo(library.readingStreak(today.toUInt(), sample).days, today)
        BookPage(today, report, map, maxOf(own, any), own > 0f)
    }
}

/** The devices a book was read on, with the names and shades they have in all statistics. */
internal suspend fun loadDevices(library: OrbitLibrary, report: BookReport, today: Int, sample: Boolean): List<DeviceTime> {
    val devices = report.devices.oneComputer()
    if (devices.size < 2) return emptyList()
    val all = loadReport(library, Span.All, today, today, null, sample).devices
    val names = deviceNames(all.map { it.device to it.own })
    val slots = slotsOf(all)
    val times = addedUp(devices.map { it.seconds }, report.seconds)
    return devices.mapIndexed { index, it -> DeviceTime(slots[it.device] ?: Int.MAX_VALUE, names[it.device] ?: it.device, times[index]) }
}

/** The last page is never left, so a finished book stands a little before its end, as on the shelf. */
internal const val DONE = 0.995f

/**
 * The book that is being read: the last opened one, otherwise the unfinished one that was read
 * last. When all are finished, the last of them.
 */
internal fun currentBook(all: ReadingReport, last: String?): ReportBook? {
    val order = all.books.indices.sortedWith(
        compareByDescending<Int> { at -> all.bars.indexOfLast { (it.books.getOrNull(at) ?: 0.0) > 0 } }.thenByDescending { all.books[it].seconds }
    ).map { all.books[it] }
    val reading = order.filter { it.onShelf && it.percent > 0f && it.percent < DONE }
    return reading.firstOrNull { it.id == last } ?: reading.firstOrNull() ?: order.firstOrNull { it.id == last } ?: order.firstOrNull()
}

/** With fewer days than this the page is that of the first days. */
internal const val EARLY_DAYS = 3
/** As long as fewer days are counted, the example is offered. */
internal const val OFFER_DAYS = 7

/** The last day with reading before this one, as far as the calendar of the streak reaches back. */
internal fun Overview.lastRead(before: Int): Int? = streak.days.lastOrNull { it.date.toInt() < before && it.seconds >= 60 }?.date?.toInt()

/** The first counted day where something was read before it, else 0: nobody knows about the days before, "no reading" would be a wrong guess. */
internal val Overview.knownSince: Int get() = if (all.undatedSeconds >= 60) since else 0
