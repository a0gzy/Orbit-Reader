package dev.orbit.reader.stats

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.localDay
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.say.t
import java.time.Duration
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import kotlinx.coroutines.delay

/** How much was read: today, this week, month, year and ever, by days, hours, books and devices. */
@Composable
fun StatsScreen(
    library: OrbitLibrary,
    settings: Settings,
    /** Another number after every exchange with the other devices: there may be more to show. */
    news: Int,
    /** How the last exchange went, see [dev.orbit.reader.data.Cloud.exchange]. */
    exchange: String?,
    open: (String) -> Unit,
    /** Opens a book at the beginning of a chapter; null where the app cannot do that. */
    openAt: ((id: String, from: Long) -> Unit)? = null,
    /** Stars, heart or names of a book were changed on its page: the shelf has to be read anew, and Dropbox told. */
    changed: () -> Unit = {},
    close: () -> Unit,
) {
    val state = viewModel { StatsState(createSavedStateHandle()) }
    SideEffect { state.touched = { if (!settings.statsTouched) settings.statsTouched = true } }
    val today = rememberLearned(library, state, news)
    val tints = LocalTints.current
    // A book that is lit is the light of the whole page, and it stays that when its own page opens.
    InTheLightOf((state.book ?: state.lit)?.takeIf { it in tints.known }, settings.look) {
        Column(Modifier.fillMaxSize()) {
            if (state.sample) {
                // Over every page, the page of a book too, and outside of what scrolls.
                ExampleBand(
                    { state.showExample(false) },
                    Modifier.clearOfBars()
                )
            }
            val taken = if (state.sample) Modifier.consumeWindowInsets(pageInsets.only(WindowInsetsSides.Top)) else Modifier
            Box(Modifier.weight(1f).then(taken)) {
                // Invented books cannot be opened, and nobody has synchronised them.
                val real = !state.sample
                val told = exchange.takeIf { real }
                val book = state.book
                val hues = state.overview?.hues
                if (book != null) BookStats(
                    library, settings, book, news, told, state.page, state.byWords, state::showWords,
                    open.takeIf { real }, openAt.takeIf { real }, changed, close = { state.showBook(null) }, sample = state.sample,
                    openDay = { day -> state.enter(Span.Day, anchor(Span.Day, day, today)) }
                ) else CompositionLocalProvider(LocalBookInks provides rememberBookInks(hues.orEmpty())) {
                    Reports(library, settings, state, today, told, open.takeIf { real }, openAt.takeIf { real }) {
                        state.reset()
                        close()
                    }
                }
            }
        }
    }
}

/**
 * Keeps the state up to date as long as the screen is open, under the page of a book too: what one comes back to is there
 * at once. Gives the number of today.
 */
@Composable
private fun rememberLearned(library: OrbitLibrary, state: StatsState, news: Int): Int {
    var visit by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(Unit) {
        visit++
        onPauseOrDispose { state.keep() }
    }
    val today = rememberToday(visit)
    val tints = LocalTints.current
    LaunchedEffect(visit, news, today, state.sample) {
        if (visit > 0) state.learn(loadOverview(library, tints, today, state.sample))
    }
    // The shelf may tell of its books only after this page has opened, and a volume may get another colour then.
    val overview = state.overview
    LaunchedEffect(tints.known, overview) {
        if (overview != null) state.learn(overview.with(hueBooks(tints, overview.coloured)))
    }
    // The first days open on another period, so the report waits for the overview.
    val known = state.overview?.sample == state.sample
    LaunchedEffect(visit, news, today, state.steps, state.sample, known) {
        if (visit > 0 && known) state.learn(loadAnswer(library, state.span, state.dateOn(today), today, state.sample), today)
    }
    return today
}

/** Today as a number: a new one after midnight too, while the screen stays open. */
@Composable
internal fun rememberToday(visit: Int): Int {
    var today by remember { mutableIntStateOf(localDay().toInt()) }
    LaunchedEffect(visit) {
        while (true) {
            today = localDay().toInt()
            val midnight = LocalDate.now().plusDays(1).atStartOfDay()
            delay(Duration.between(LocalDateTime.now(), midnight).toMillis().coerceAtLeast(0) + 500)
        }
    }
    return today
}

/** The hour of the clock with its minutes, 21.5 for half past nine. It goes on while the screen is seen, and is right at once when the device wakes up. */
@Composable
private fun rememberNow(): Float {
    fun clock() = LocalTime.now().let { it.hour + it.minute / 60f }
    val owner = LocalLifecycleOwner.current
    val now by produceState(clock(), owner) {
        owner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                value = clock()
                delay(60_000 - System.currentTimeMillis() % 60_000)
            }
        }
    }
    return now
}

@Composable
private fun Reports(
    library: OrbitLibrary, settings: Settings, state: StatsState, today: Int, exchange: String?,
    open: ((String) -> Unit)?, openAt: ((String, Long) -> Unit)?, close: () -> Unit,
) {
    // The arrow on the page and the gesture of the system lead to the same place: one step out,
    // then out of the example, then out of the statistics.
    val back = {
        when {
            state.deep -> state.leave()
            state.sample -> state.showExample(false)
            else -> close()
        }
    }
    BackHandler(onBack = back)
    val overview = state.overview
    val answer = state.answer
    BoxWithConstraints(Modifier.fillMaxSize().skyOf().clearOfBars()) {
        val room = roomFor(maxWidth)
        val foot = pageFoot()
        val space = Space(room, sideOf(room), maxWidth, maxHeight - foot, foot)
        LettersFor(room) {
            Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
                Column(Modifier.widthIn(max = PAGE_WIDTH).padding(horizontal = space.side)) {
                    Header(state, overview, today, space, back)
                }
                if (overview == null || answer == null) return@Column
                val turn = rememberTurn(state, today)
                val shown = if (overview.dated) answer.report.books else overview.all.books
                val inks = LocalBookInks.current
                val eink = LocalInks.current.eink
                CompositionLocalProvider(LocalBookInks provides remember(inks, shown, eink) { inks.patterned(shown, eink) }) {
                    if (!overview.dated) EarlyPage(library, settings, state, overview, space, exchange, open, openAt)
                    else Entering(answer, turn, Modifier.weight(1f)) {
                        Page(library, settings, state, overview, answer, space, turn, exchange, open, openAt)
                    }
                }
            }
        }
    }
}

/** Only totals are known: the book of the moment, the pile of those before, and the way into the example. */
@Composable
private fun EarlyPage(
    library: OrbitLibrary, settings: Settings, state: StatsState, overview: Overview, space: Space, exchange: String?,
    open: ((String) -> Unit)?, openAt: ((String, Long) -> Unit)?,
) {
    val today = overview.today
    val example = { state.showExample(true) }
    val current = overview.current?.page
    val goal: @Composable () -> Unit = { Goal(state, settings, overview, uncounted = overview.all.undatedSeconds >= 60) }
    if (current == null) {
        Columns(
            space, state, Modifier, exchange,
            listOf { RoundFigure(state, space, switch = false) { ExamplePicture(library, state, today, if (space.wide) min(420.dp, space.figure) else 280.dp) } },
            listOf({ NothingYet(example) }, goal), share = 1f
        )
        return
    }
    // Beside the pile the orbit shows the book that was taken out of it; on a phone it is out of sight then.
    val lit = if (space.wide) state.lit else null
    val shown by produceState(current, current, lit) {
        value = if (lit == null || lit == current.report.id) current else loadBookPage(library, lit, today, overview.sample) ?: current
    }
    Columns(
        space, state, Modifier, exchange,
        listOf { shown.report.id.let { id -> CurrentPart(shown, settings, space, { state.showBook(id) }, open, openAt) } },
        listOf({ BeforePart(overview.all, state, settings) }, { ExampleOffer(library, state, today) }, goal), share = 1f
    )
}

@Composable
private fun Goal(state: StatsState, settings: Settings, overview: Overview, uncounted: Boolean = false, beads: Boolean = true) {
    GoalBlock(
        // The goal is a real setting, an example does not change it.
        settings.dailyGoal, overview.streak, overview.today, if (overview.sample) null else ({ settings.dailyGoal = it }),
        { state.enter(Span.Day, anchor(Span.Day, it, overview.today)) }, uncounted = uncounted, beads = beads
    )
}

/** A period: its figure first, large and alone, then what else is known about it, each part a quieter answer to one question. */
@Composable
private fun Page(
    library: OrbitLibrary, settings: Settings, state: StatsState, overview: Overview, answer: Answer, space: Space,
    turn: Turn, exchange: String?, open: ((String) -> Unit)?, openAt: ((String, Long) -> Unit)?,
) {
    val today = overview.today
    val report = answer.report
    val span = answer.span
    val read = report.seconds >= 1
    val current = isCurrent(span, answer.date, today)
    val early = overview.counted < EARLY_DAYS
    val enterDay = { day: Int -> state.enter(Span.Day, anchor(Span.Day, day, today)) }
    // A month as the core names it, 202612, and a year.
    val enterMonth = { month: Int -> state.enter(Span.Month, anchor(Span.Month, month * 100 + 1, today)) }
    val enterYear = { year: Int -> state.enter(Span.Year, anchor(Span.Year, year * 10000 + 101, today)) }
    val about = { id: String -> state.showBook(id) }

    val goal: @Composable () -> Unit = { if (current) Goal(state, settings, overview, beads = span != Span.Week) }
    val books: @Composable () -> Unit = {
        if (report.books.isNotEmpty()) Section(booksHeading(span), count = report.books.size.takeIf { it > 1 } ?: 0) {
            Pile(state, settings, report, large = false)
        }
    }
    val hours: @Composable () -> Unit = {
        // Two evenings are not a habit yet, and the days above already show them.
        if (report.activeDays >= 3u) Section(t("app.charts.when")) { WhenYouRead(report) }
    }
    val devices: @Composable () -> Unit = {
        if (report.devices.size > 1) Section(t("app.charts.devices")) { DeviceShares(deviceTimes(overview, report)) }
    }
    val offer: @Composable () -> Unit = {
        if (!overview.sample && overview.counted < OFFER_DAYS) ExampleOffer(library, state, today)
    }
    val months: @Composable () -> Unit = {
        if (report.bars.count { it.seconds > 0 } > 1) Section(monthsHeading(state.byWords)) {
            // A wide screen has the room for one open month from the start: the best one.
            val opened = state.months ?: if (space.wide) bestMonth(report, state.byWords) else emptySet()
            MonthColumns(report, state.lit, state.byWords, opened, state::chooseMonth, enterMonth, about, onOpenYear = enterYear)
            if (report.undatedSeconds >= 60) {
                Spacer(Modifier.height(8.dp))
                Facts(undatedText(state.byWords, report.undatedSeconds, report.undatedWords.toLong(), dayMonth(overview.since, today)))
            }
        }
    }
    val speed: @Composable () -> Unit = {
        if (hasSpeed(report)) Section(t("app.charts.speed")) { SpeedLine(report) { kind, day -> state.enter(kind, anchor(kind, day, today)) } }
    }
    // Nothing was read yet in the present period: then the book to go on with is there, beside the figure of a wide screen in
    // full size, else in one line. In the first days the page of the day has it in any case.
    val waiting = current && !read
    val book: @Composable () -> Unit = {
        val page = overview.current?.page
        if (page != null && (early && span == Span.Day || space.wide && waiting)) CurrentPart(page, settings, space, { about(page.report.id) }, open, openAt)
    }
    val readOn: @Composable () -> Unit = {
        if (waiting && !space.wide && !early) overview.current?.let {
            Spacer(Modifier.height(12.dp))
            ReadOnLine(it.book, { about(it.book.id) }, open)
        }
    }
    val swipe = Modifier.swipes(turn)
    when (span) {
        Span.Day -> {
            val circle: @Composable () -> Unit = {
                RoundFigure(state, space, read) {
                    DayCircle(
                        // Invented reading of today goes on until late, whatever the clock says.
                        report, settings.dailyGoal, if (current && !overview.sample) rememberNow() else null,
                        state.lit, state.byWords, state.hour, state::chooseHour,
                        Modifier.widthIn(max = if (space.wide) min(560.dp, space.figure) else if (space.room == Room.Middle) 520.dp else 350.dp),
                        hint = !settings.statsTouched, unknown = answer.date < overview.knownSince, alone = space.wide
                    )
                    Spacer(Modifier.height(14.dp))
                    if (!settings.statsTouched) Hint(t("app.charts.day.hint"), Modifier.padding(bottom = 10.dp))
                    if (read) LitLine(litBook(state, answer), state, named = true) { Details(state, overview, answer, TextAlign.Center) }
                    else NothingRead(state, overview, answer)
                    readOn()
                }
            }
            val diary: @Composable () -> Unit = { if (read) Section(t("app.charts.diary")) { DayDiary(report, state.hour, about) } }
            val before: @Composable () -> Unit = { if (early && overview.all.undatedSeconds >= 60) BeforePart(overview.all, state, settings) }
            Columns(
                space, state, swipe, exchange, listOf(circle),
                // What was read comes first; on an empty day the book that waits.
                (if (read) listOf(diary, goal, book) else listOf(book, goal)) +
                    listOf(if (report.books.size > 1 && !early) books else ({}), before, offer, devices)
            )
        }
        Span.Week, Span.Month -> {
            val columns: @Composable () -> Unit = {
                Column {
                    // A week that has just begun has a figure all the same: the pale columns of the last one.
                    if (read || waiting && weekBefore(overview, answer) != null) DaysFigure(library, settings, state, overview, answer, space, enterDay, about)
                    else NothingRead(state, overview, answer)
                    readOn()
                }
            }
            // Beside the book that waits the goal stands under the columns, where there is room for it.
            val aside = space.wide && waiting
            Columns(
                space, state, swipe, exchange,
                if (aside) listOf(columns, goal) else listOf(columns),
                listOf(book, books, { YearBeside(library, state, overview, answer, enterDay, enterMonth, enterYear) }, if (aside) ({}) else goal, hours, devices, offer)
            )
        }
        Span.Year -> {
            val ring: @Composable () -> Unit = {
                RoundFigure(state, space, read) {
                    YearRing(
                        report, overview.since, today, state.lit, state.lit?.let { answer.year?.days?.get(it).orEmpty() }, state.byWords, state.day,
                        state::chooseDay, enterDay, enterMonth, Modifier.widthIn(max = if (space.wide) space.figure else 620.dp),
                        dayBooks = remember(answer) { answer.year?.let { year -> report.byDay.map { year.top[it.date.toInt()] } } }, alone = space.wide
                    ) { noted -> if (read) Caption(state, settings, overview, answer, noted) }
                    Spacer(Modifier.height(6.dp))
                    if (read) Details(state, overview, answer, TextAlign.Center) else NothingRead(state, overview, answer)
                    readOn()
                }
            }
            Columns(space, state, swipe, exchange, listOf(ring), listOf(book, books, months, hours, speed, devices, offer), share = 1.15f)
        }
        Span.All -> Columns(
            space, state, swipe, exchange,
            listOf { Together({ Total(state, overview, space.number) }, { Pile(state, settings, report, large = true) }) },
            listOf(
                months,
                { if (overview.counted >= OFFER_DAYS && hasRecords(report)) Section(t("app.charts.records")) { Records(report, overview.streak, today, enterDay, enterMonth) } },
                hours, speed, devices, offer
            )
        )
    }
}

/**
 * A round figure with what stands under it; in a column of its own it lies in the middle of the height. In its corner is
 * the switch to words: on a wide screen as high as beside the large figures of the other pages, on a phone right at the
 * top, for only there the circle leaves the corner free.
 */
@Composable
private fun RoundFigure(state: StatsState, space: Space, switch: Boolean, content: @Composable ColumnScope.() -> Unit) {
    // Large letters have no room in the corner.
    val under = LocalDensity.current.fontScale > 1.3f
    Box(Modifier.fillMaxWidth().heightIn(min = if (space.wide) space.column else 0.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            content()
            if (switch && under) UnitSwitch(state.byWords, show = state::showWords)
        }
        if (switch && !under) {
            val line = if (space.wide) bigLine(space.number) else 48.dp
            Box(Modifier.align(Alignment.TopEnd).height(line), contentAlignment = Alignment.Center) { UnitSwitch(state.byWords, show = state::showWords) }
        }
    }
}

/** The line under the ring: the way back from a lit book, otherwise what a finger can do here or the best day, unless a note at the ring has it. */
@Composable
private fun Caption(state: StatsState, settings: Settings, overview: Overview, answer: Answer, noted: Boolean) {
    val best = answer.report.bestDay
    LitLine(litBook(state, answer), state, named = true) {
        when {
            !settings.statsTouched -> Hint(t("app.charts.year.hint"))
            best != null && !noted -> {
                val day = best.date.toInt()
                val amount = if (state.byWords) words(best.words.toLong()) else duration(best.seconds)
                Link(
                    if (day == overview.today) t("app.charts.year.best.today", "amount" to amount)
                    else t("app.charts.year.best", "day" to dayMonth(day, overview.today), "amount" to amount)
                ) { state.chooseDay(day) }
            }
        }
    }
}

/** The columns of a week or a month with the day that was opened under them. */
@Composable
private fun DaysFigure(
    library: OrbitLibrary, settings: Settings, state: StatsState, overview: Overview, answer: Answer, space: Space,
    enterDay: (Int) -> Unit, about: (String) -> Unit,
) {
    val report = answer.report
    val today = overview.today
    val since = overview.knownSince
    val read = report.seconds >= 1
    val month = answer.span == Span.Month
    // A large screen has the room for one open day from the start: the last one with reading. Under the longer page of a
    // month an upright one has not.
    val roomy = space.wide || space.room == Room.Middle && !month
    val first = if (roomy && !state.closed) report.bars.lastOrNull { it.seconds >= 60 }?.key?.toInt() else null
    val parts = DaysParts(
        figure = {
            if (read) Summary(state, overview, answer, space.number) else NothingRead(state, overview, answer)
            Spacer(Modifier.height(if (read) 2.dp else 14.dp))
        },
        columns = { day, within ->
            DayColumns(
                report, settings.dailyGoal, today, state.lit, state.byWords, day, state::chooseDay, since = since, before = weekBefore(overview, answer),
                high = if (space.room == Room.Phone) 150.dp else if (space.wide && read) 220.dp else 200.dp, within = within
            )
        },
        ribbon = { day -> if (month) BookRibbon(report, today, state.lit, day, state::chooseDay, state::light) }, ribbonHigh = if (month) ribbonHigh(report) else 0.dp,
        panel = { day -> OpenedDay(library, state, answer, today, since, day, enterDay, about) }, panelRoom = { DayPanelRoom() },
        sums = {
            Spacer(Modifier.height(14.dp))
            if (!settings.statsTouched) Hint(t("app.charts.days.hint")) else if (read) Details(state, overview, answer)
        }
    )
    if (space.wide && read) return OnOneScreen(space.column, state.day, first, leastDays(!month), parts)
    val day = state.day ?: first
    Column {
        parts.figure()
        parts.columns(day, Dp.Unspecified)
        parts.ribbon(day)
        parts.panel(day)
        parts.sums()
    }
}

/** The day that is open under the columns; its hours are asked for when it opens. */
@Composable
private fun OpenedDay(library: OrbitLibrary, state: StatsState, answer: Answer, today: Int, since: Int, day: Int?, enterDay: (Int) -> Unit, about: (String) -> Unit) {
    val loaded by produceState<ReadingReport?>(null, day, answer) {
        if (day == null || day > today) return@produceState
        // A finger that runs over the days asks only for the one on which it stays.
        if (state.known(day) == null) delay(60)
        value = state.reportOf(day) { loadReport(library, Span.Day, day, today, null, answer.sample) }
    }
    // A day that was open before is there at once.
    DayStrip(day, answer.report, day?.let(state::known) ?: loaded, today, enterDay, about, since = since)
}

private fun booksHeading(span: Span): String = when (span) {
    Span.Day -> t("app.charts.books.day")
    Span.Week -> t("ui.books.week")
    Span.Month -> t("app.charts.books.month")
    else -> t("app.charts.books.year")
}

/** So many books come out of the bundle on top of the pile at once. */
private const val MORE_BOOKS = 20

@Composable
internal fun Pile(state: StatsState, settings: Settings, report: ReadingReport, large: Boolean) = BookPile(
    report.books, if (state.byWords) report.words.toDouble() else report.seconds, state.lit, state::light, state::showBook, large,
    more = state.more, onMore = { state.more += MORE_BOOKS }, hint = !settings.statsTouched, byWords = state.byWords
)

/** The last line of the page: up to when the reading of the other devices is counted. */
@Composable
internal fun Exchange(text: String?) {
    if (text != null) Text(text, style = MaterialTheme.typography.bodySmall, color = LocalInks.current.quiet)
}

private fun deviceTimes(overview: Overview, report: ReadingReport): List<DeviceTime> =
    report.devices.map { DeviceTime(overview.slots[it.device] ?: Int.MAX_VALUE, overview.names[it.device] ?: it.device, it.seconds) }
