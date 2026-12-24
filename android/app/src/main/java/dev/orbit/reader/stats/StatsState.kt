package dev.orbit.reader.stats

import androidx.compose.foundation.ScrollState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import dev.orbit.reader.core.ReadingReport

/**
 * A place in the statistics, for the way back and for the time after the system has closed the app: the period, what was
 * chosen on its page, and everything that makes the page as long as it was, for only then its old scroll is the same.
 */
internal data class Place(
    val span: Span, val date: Int = 0, val scroll: Int = 0, val side: Int = 0,
    /** How much of the pile was shown, and the lit book. */
    val more: Int = 0, val lit: String? = null,
    /** What was open in the figures, see [StatsState.day] and the ones after it. */
    val day: Int? = null, val hour: Int? = null, val closed: Boolean = false, val months: Set<Int>? = null,
    /** The page of a book that lay over it, its scroll and the day that was open in its diary. */
    val book: String? = null, val page: Int = 0, val read: Int = 0,
) {
    /** A line for each, an empty one for what there is not. */
    fun write(): String = listOf(
        span.ordinal, date, scroll, side, more, lit ?: "", day ?: "", hour ?: "", closed, months?.joinToString(" ", "+") ?: "", book ?: "", page, read
    ).joinToString("\n")

    companion object {
        /** Null for what was not written here, or by another version of the app. */
        fun read(text: String): Place? = runCatching {
            val lines = text.split('\n').iterator()
            fun word() = lines.next().ifEmpty { null }
            fun number() = lines.next().toInt()
            Place(
                Span.entries[number()], date = number(), scroll = number(), side = number(), more = number(), lit = word(),
                day = word()?.toInt(), hour = word()?.toInt(), closed = word().toBoolean(),
                months = word()?.drop(1)?.split(' ')?.mapNotNull(String::toIntOrNull)?.toSet(), book = word(), page = number(), read = number()
            )
        }.getOrNull()
    }
}

/** The page of a book as one left it: its scroll, and the day that is open in its diary, 0 for the newest. */
@Stable
internal class BookView(scroll: Int = 0, read: Int = 0) {
    val scroll = ScrollState(scroll)
    var read by mutableIntStateOf(read)
}

/**
 * Where the reader is in the statistics. Kept apart from the composition: opening a book from
 * here takes the whole screen away, and coming back must find the same period, book and place
 * on the page. The handle brings it back even after the system has closed the app.
 */
internal class StatsState(private val saved: SavedStateHandle) : ViewModel() {
    /** Where the page will stand as soon as its report is there: the place one goes to, or the one the system has kept. */
    private var landing: Place? = saved.get<String>("place")?.let(Place::read)
    /** Whether the reader has chosen a period himself; until then the first days open on today. */
    private var chosen = landing != null

    var span by mutableStateOf(landing?.span ?: Span.Week)
        private set
    /** A day inside the period; 0 is "now" and stays so when midnight passes. */
    var date by mutableIntStateOf(landing?.date ?: 0)
        private set
    /** Counts the steps to a period. Each asks for its report, one to the same period from the page of a book too. */
    var steps by mutableIntStateOf(0)
        private set
    /** The charts show words instead of time. */
    var byWords by mutableStateOf(saved["words"] ?: false)
        private set
    /** Everything shown is invented. */
    var sample by mutableStateOf(saved["sample"] ?: false)
        private set

    /** The book that is lit in the figure, or null. */
    var lit by mutableStateOf<String?>(null)
        private set
    /** The day chosen in the figure of a week, a month or a year. */
    var day by mutableStateOf<Int?>(null)
        private set
    /** The hour chosen on the dial of a day. */
    var hour by mutableStateOf<Int?>(null)
        private set
    /** Whether the open day of a wide screen was closed by the reader himself: then none opens by itself. */
    var closed by mutableStateOf(false)
        private set
    /** The months that are open under their years, one of each; null until the reader has opened or closed one. */
    var months by mutableStateOf<Set<Int>?>(null)
        private set
    /** How many books more than at first the pile shows. */
    var more by mutableIntStateOf(0)

    var scroll by mutableStateOf(ScrollState(0))
        private set
    /** The second column of a wide screen scrolls by itself. */
    var side by mutableStateOf(ScrollState(0))
        private set

    /** The book whose page lies over the period, and how one left it. */
    var book by mutableStateOf(landing?.book)
        private set
    var page by mutableStateOf(BookView(landing?.page ?: 0, landing?.read ?: 0))
        private set

    var overview by mutableStateOf<Overview?>(null)
        private set
    var answer by mutableStateOf<Answer?>(null)
        private set
    /** The invented year as the small ring that invites to it, once it was asked for. */
    var invitation by mutableStateOf<Invitation?>(null)
    /** Reports of single days that were opened under a chart, the latest ones. */
    private val days = object : LinkedHashMap<Int, ReadingReport>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Int, ReadingReport>) = size > 40
    }

    /** Years whose ring was shown beside a month: from month to month they are asked for once. */
    private val years = HashMap<Int, Answer>()
    fun yearOf(year: Int): Answer? = years[year]
    fun keepYear(year: Int, answer: Answer) {
        if (answer.sample == sample) years[year] = answer
    }

    /** Takes over what was loaded, unless it says the same: charts would be made anew for nothing. */
    fun learn(fresh: Overview) {
        // It was asked for before the example was opened or left.
        if (fresh.sample != sample) return
        if (!fresh.same(overview)) {
            days.clear()
            years.clear()
            overview = fresh
        }
        if (!chosen && span == Span.Week && first(fresh) != span) place(first(fresh), 0)
        chosen = true
    }

    /** What the statistics open with: in the first days a week would be six empty columns. */
    private fun first(known: Overview?): Span = if (known != null && known.dated && known.counted < EARLY_DAYS) Span.Day else Span.Week

    fun learn(fresh: Answer, today: Int) {
        // It was asked for before one went on to somewhere else.
        if (fresh.sample != sample || fresh.span != span || fresh.date != dateOn(today)) return
        if (!fresh.same(answer)) {
            // Perhaps the same period with other numbers: then its single days have others, too.
            days.clear()
            answer = fresh
        }
        land()
    }

    /** The day to ask the report for. */
    fun dateOn(today: Int): Int = if (date == 0) today else date

    /**
     * Puts the page where one goes to, all at once with its report. Not before, for the page one leaves is seen until then
     * and would light up for a moment. And not after it, for a finger may have begun to scroll the new page by then.
     */
    private fun land() {
        val place = landing ?: return
        landing = null
        scroll = ScrollState(place.scroll)
        side = ScrollState(place.side)
        more = place.more
        lit = place.lit
        day = place.day
        hour = place.hour
        closed = place.closed
        months = place.months
    }

    suspend fun reportOf(day: Int, load: suspend () -> ReadingReport): ReadingReport =
        days[day] ?: load().also { days[day] = it }

    fun known(day: Int): ReadingReport? = days[day]

    /** The places one came from by going inside. */
    private var trail by mutableStateOf(saved.get<Array<String>>("trail")?.mapNotNull(Place::read).orEmpty())
    val deep: Boolean get() = trail.isNotEmpty()

    /** A period from the switch: a new start at the top of its page, not a step inside. */
    fun choose(span: Span, date: Int) {
        if (span != this.span) keepTrail(emptyList())
        go(Place(span, date))
    }

    /** The neighbour period from an arrow or a swipe; the page stays as it is scrolled. */
    fun turn(date: Int) {
        landing = null
        place(span, date)
    }

    /** From a piece of a chart into the day or the month it stands for; also from the page of a book, which one comes back to. */
    fun enter(span: Span, date: Int) {
        // Already there: a step to nowhere would only have to be taken back.
        if (book == null && span == this.span && date == this.date) return
        keepTrail(trail + here())
        showBook(null)
        go(Place(span, date))
    }

    fun leave() {
        val back = trail.last()
        keepTrail(trail.dropLast(1))
        if (back.book != null) showBook(back.book, back.page, back.read)
        go(back)
    }

    fun showBook(id: String?, at: Int = 0, day: Int = 0) {
        if (id != null) page = BookView(at, day)
        book = id
    }

    fun showWords(on: Boolean) {
        byWords = on
        saved["words"] = on
    }

    /** Called when a figure was used for the first time ever. */
    var touched: () -> Unit = {}

    /** The same book again puts its light out. */
    fun light(id: String?) {
        touched()
        lit = if (id == lit) null else id
    }

    /** One moment at a time: a day of this period or an hour of this day. */
    fun chooseDay(day: Int?) {
        touched()
        this.day = day
        closed = day == null
        hour = null
    }

    fun chooseHour(hour: Int?) {
        touched()
        this.hour = hour
        day = null
    }

    /** Opens a month (yyyymm) under the columns of its year, or closes the one that is open there. */
    fun chooseMonth(year: Int, month: Int?) {
        touched()
        months = months.orEmpty().filter { it / 100 != year }.toSet() + listOfNotNull(month)
    }

    /** Opens the invented year, or goes back to what was really read and to the place one came from. */
    fun showExample(on: Boolean) {
        if (on == sample) return
        val from = if (on) here().copy(book = null) else saved.get<String>("before")?.let(Place::read)
        sample = on
        saved["sample"] = on
        saved["before"] = if (on) from?.write() else null
        overview = null
        answer = null
        keepTrail(emptyList())
        showBook(null)
        // The ring of the year is what one comes for.
        go(if (on) Place(Span.Year) else from ?: Place(Span.Day))
    }

    /** Where one is now, or will be in a moment: under the page of a book the period may still be on its way. */
    private fun here(): Place = (landing ?: Place(span, date, scroll.value, side.value, more, lit, day, hour, closed, months))
        .copy(book = book, page = page.scroll.value, read = page.read)

    /** For the time after the system has closed the app; called whenever the screen goes out of sight. */
    fun keep() {
        if (chosen) saved["place"] = here().write()
    }

    /** The next visit from the shelf starts from the beginning. */
    fun reset() {
        // What was read stays known for the next visit, what was invented does not.
        if (overview?.sample == true) overview = null
        answer = null
        keepTrail(emptyList())
        showBook(null)
        sample = false
        go(Place(first(overview)))
        land()
        chosen = false
        for (key in listOf("place", "before", "sample")) saved.remove<Any>(key)
    }

    private fun go(to: Place) {
        landing = to
        place(to.span, to.date)
    }

    private fun place(span: Span, date: Int) {
        this.span = span
        this.date = date
        steps++
        lit = null
        day = null
        hour = null
        closed = false
        months = null
        more = 0
        chosen = true
    }

    private fun keepTrail(places: List<Place>) {
        trail = places
        saved["trail"] = places.map(Place::write).toTypedArray()
    }
}

/** The date for the state: 0 while the period is the present one. */
internal fun anchor(span: Span, date: Int, today: Int): Int = if (isCurrent(span, date, today)) 0 else date
