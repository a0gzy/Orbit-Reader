package dev.orbit.reader.settings

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Updates
import dev.orbit.reader.library.Bow
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Weighty
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.between
import dev.orbit.reader.look.fittingTitle
import dev.orbit.reader.look.rememberHalo
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sky
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.reader.Fonts
import dev.orbit.reader.say.t

/** The room a part has. */
@Immutable
internal class Place(
    val room: Room, /** Margin of words and controls at both sides. */ val side: Dp, /** What the system covers at the foot. */ val foot: Dp,
    /** The air above the part, and its height with it. */ val top: Dp, val high: Dp, /** The whole window: that is the screen of the reader. */ val screen: DpSize,
    /** Where the part begins in the window, and how wide it is with its margins. */ val left: Dp, val wide: Dp,
    /** The edge of the ground over the foot of the part, in dp of the window; on a phone every part has a ground of its own at its end. */ val land: Bow? = null,
) {
    /** The part stands beside the list. */
    val beside: Boolean get() = room == Room.Wide
    /** Between its margins. */
    val inner: Dp get() = wide - side * 2
    /** So much of the foot lies under the ground or under the system. */
    val sunk: Dp get() = if (land == null) foot else screen.height - land.top.dp
    /** There is room for controls and a page side by side. */
    val lying: Boolean get() = beside && wide >= 640.dp
}

/**
 * All settings: what a reader wants, not what the code has. On a wide screen the list of the parts stays at the left and the open one is at
 * its right; on a phone one follows the other. `start` opens a part at once, where something else leads to it. `lift` hangs another book into
 * the sky of the library, so that its cover gives the light; without it the books on the horizon stay away. `speak`: another language was chosen, and
 * everything is to be said anew in it.
 */
@Composable
fun SettingsScreen(
    library: OrbitLibrary, settings: Settings, cloud: Cloud, updates: Updates, start: SettingsPart? = null, lift: ((String) -> Unit)? = null, speak: () -> Unit,
    close: () -> Unit,
) {
    val look = LocalLook.current
    val direction = LocalLayoutDirection.current
    val context = LocalContext.current
    val (fontKey, font) = remember(settings.font) { Fonts.find(context, settings.font) }
    var part by rememberSaveable { mutableStateOf(start) }
    // Where somebody was last, there the lamp stays.
    var last by rememberSaveable { mutableStateOf(start ?: SettingsPart.Look) }
    val opened = rememberOpened(library, cloud.shelfVersion)
    val kept = rememberSaveableStateHolder()
    val days = remember { Fortnight() }
    val scroll = rememberScrollState()
    val edges = WindowInsets.safeDrawing.exclude(WindowInsets.ime).asPaddingValues()
    fun open(to: SettingsPart) {
        last = to
        part = to
    }

    BoxWithConstraints(Modifier.fillMaxSize().sky()) {
        val whole = DpSize(maxWidth, maxHeight)
        val room = roomOf(maxWidth.value, maxHeight.value)
        val beside = room == Room.Wide
        val shown = if (beside) part ?: last else part
        val flight = remember { Flight(last, open = part != null && !beside) }
        val foot = edges.calculateBottomPadding()
        val top = edges.calculateTopPadding().let { if (beside) it + airOf((whole.height - foot - it).value).dp else it }
        val left = edges.calculateStartPadding(direction)
        val right = edges.calculateEndPadding(direction)
        val bar = if (beside) 78.dp else if (room == Room.Low) 50.dp else 60.dp
        val letters = LocalDensity.current.fontScale
        // Larger letters need a wider list, but the part beside it more so.
        val list = when {
            !beside -> whole.width - right
            whole.width >= 1000.dp -> (whole.width * 0.275f).coerceIn(318.dp, 352.dp) * (1f + (letters - 1f).coerceIn(0f, 0.4f) * 0.25f) + left
            else -> whole.width * 0.4f
        }
        val side = if (whole.width >= 1200.dp) 30.dp else if (whole.width >= 1000.dp) 26.dp else 21.dp
        val land = remember(whole, beside, foot) { if (beside) landOf(whole.width.value, (whole.height - foot).value, landHigh(room, whole.height.value)) else null }
        val orbit = remember(whole, room, top, foot, left, list, letters) {
            val end = if (land != null) land.y((left + 80.dp).value) - 6f else (whole.height - foot).value - if (room == Room.Phone) landHigh(room, whole.height.value) + 13f else 0f
            orbitOf(room, SettingsPart.entries.size, left.value, list.value, (top + bar).value, end, letters)
        }
        // The tablet horizon overlays the list; on phones the footer scrolls with it.
        val bottom = if (land == null) foot else whole.height - land.y(list.value).dp
        val density = LocalDensity.current
        LaunchedEffect(shown, orbit, bottom, scroll.maxValue, density) {
            if ((!beside && shown != null) || scroll.maxValue !in 1 until Int.MAX_VALUE) return@LaunchedEffect
            val target = with(density) {
                val visible = (scroll.viewportSize.toDp() - bottom).value.coerceAtLeast(0f)
                orbit.reveal(last.ordinal, scroll.value.toDp().value, visible, scroll.maxValue.toDp().value).dp.roundToPx()
            }
            if (target != scroll.value) {
                if (look.still) scroll.scrollTo(target) else scroll.animateScrollTo(target, turning())
            }
        }
        BackHandler { if (beside || part == null) close() else part = null }

        LaunchedEffect(shown, beside) {
            if (beside) {
                flight.depth.snapTo(0f)
                return@LaunchedEffect
            }
            if (shown != null) {
                flight.rising = shown
                flight.lamp.snapTo(shown.ordinal.toFloat())
            }
            val to = if (shown == null) 0f else 1f
            if (look.still) flight.depth.snapTo(to) else flight.depth.animateTo(to, tween(FLY_MILLIS, easing = Weighty))
        }

        // The light of the lamp in the air: beside the open planet, and with it when it rises.
        val halo = rememberHalo()
        val beam = remember { Path() }
        val above = Offset((left + 72.dp).value, (top + bar / 2).value)
        fun DrawScope.lamp(): Offset {
            val (x, y) = orbit.spot(flight.lamp.value)
            val depth = flight.depth.value
            val home = Offset(x.dp.toPx(), y.dp.toPx() - scroll.value)
            return Offset(between(home.x, above.x.dp.toPx(), depth), between(home.y, above.y.dp.toPx(), depth))
        }
        Spacer(Modifier.fillMaxSize().drawBehind {
            val c = look.now
            clipRect(top = orbit.from.dp.toPx()) {
                drawOrbit(orbit, scroll.value.toFloat(), c, 1f - flight.depth.value, flight.lamp.value)
            }
            if (c.eink || !c.dark) return@drawBehind
            val at = lamp()
            with(halo) { draw(at, 20.dp.toPx(), if (beside) 370.dp.toPx() else 300.dp.toPx(), c.glow.copy(alpha = 0.72f)) }
            if (beside) drawBeam(at, (list + 250.dp).toPx(), beam, c)
        })

        val planets: @Composable (SettingsPart?) -> Unit = { chosen ->
            Column(Modifier.width(list).fillMaxHeight()) {
                // Beside a part both headings stand on one line.
                Row(Modifier.padding(top = top, start = left + if (beside) 20.dp else 6.dp).height(bar), verticalAlignment = Alignment.CenterVertically) {
                    RoundButton(Signs.BACK, t("app.settings.back.spoken"), action = close)
                    Words(t("ui.nav.settings"), titleLetters(if (room == Room.Low) 23f else 27f), Modifier.padding(start = 6.dp).semantics { heading() }, maxLines = 1)
                }
                Column(Modifier.fillMaxSize().orbitScroll(scroll, bottom).verticalScroll(scroll).heightIn(min = whole.height - top - bar)) {
                    Spacer(Modifier.height((orbit.top.dp - top - bar).coerceAtLeast(0.dp)))
                    PlanetList(orbit, flight, scroll, chosen, { told(it, if (list < 360.dp) fontTold(fontKey, font) else font, settings, cloud, updates) }, ::open)
                    when {
                        land != null -> Spacer(Modifier.height(bottom + LAST_AIR))
                        room == Room.Low -> Spacer(Modifier.height(foot + 12.dp))
                        else -> {
                            Spacer(Modifier.weight(1f))
                            LandEnd(whole.width, 20.dp + left, foot, atOnceTold())
                        }
                    }
                }
            }
        }
        @Composable
        fun Content(part: SettingsPart, place: Place) = kept.SaveableStateProvider(part) { PartContent(part, library, settings, cloud, updates, opened, days, place, lift, speak, ::open) }

        if (beside) {
            Row(Modifier.fillMaxSize()) {
                planets(shown)
                AnimatedContent(
                    shown!!, Modifier.weight(1f).fillMaxHeight(), transitionSpec = { if (look.still) atOnce() else past(targetState.ordinal > initialState.ordinal) }, label = "part",
                ) { one ->
                    // Keep scrolling previews and text below the status icons without moving the heading.
                    Box(Modifier.fillMaxSize().padding(end = right).drawWithContent {
                        clipRect(top = edges.calculateTopPadding().toPx()) { this@drawWithContent.drawContent() }
                    }) {
                        Content(one, Place(room, side, foot, top + 5.dp, whole.height, whole, list, whole.width - list - right, land))
                    }
                }
            }
            // The ground lies over everything: what is longer than the sky sinks behind it.
            Land(land!!, atOnceTold(), list + side, foot, Modifier.fillMaxSize()) { lamp() }
            // The days of the goal stand in the page, their names lie on the ground.
            val named = shown == SettingsPart.Goal && opened.hasDays
            val seen by animateFloatAsState(if (named) 1f else 0f, if (look.still) snap() else tween(if (named) 420 else 110, if (named) 160 else 0), label = "names")
            if (opened.hasDays) DayNames(Opened.DAYS, opened.today.dayOfWeek.value - 1, days, land, list + side, whole.width - list - right - side * 2) { seen }
        } else AnimatedContent(
            shown, Modifier.fillMaxSize(), transitionSpec = { if (look.still) atOnce() else deeper(targetState != null) }, label = "part",
        ) { one ->
            if (one == null) planets(null) else Column(Modifier.fillMaxSize().imePadding()) {
                Row(Modifier.fillMaxWidth().padding(top = top, start = left + 6.dp, end = right + 12.dp).height(bar), verticalAlignment = Alignment.CenterVertically) {
                    RoundButton(Signs.BACK, t("app.settings.all.spoken")) { part = null }
                    Spacer(Modifier.width(36.dp + 16.dp))
                    BoxWithConstraints(Modifier.weight(1f)) {
                        val (title, _) = fittingTitle(one.label, maxWidth, if (room == Room.Low) LOW_BARS else BARS) { titleLetters(it, FontWeight.Normal) }
                        Words(one.label, title, Modifier.semantics { heading() }, maxLines = 1) { this.title }
                    }
                }
                Content(one, Place(room, 20.dp + maxOf(left, right), foot, 8.dp, whole.height - top - bar, whole, 0.dp, whole.width))
            }
        }

        // The planet that rises to the bar of its part, or stands in it.
        if (!beside) Spacer(Modifier.fillMaxSize().drawBehind {
            val one = flight.rising ?: return@drawBehind
            val depth = flight.depth.value
            if (depth <= 0f) return@drawBehind
            val at = lamp()
            drawPlanet(one, at, 1f, look.now, at.y, between(PLANET, PLANET_ABOVE, depth))
        })
    }
}

/** The name of a part in the bar of a phone: as large as it fits. */
private val BARS = listOf(25f to 1, 23f to 1, 21f to 1, 19f to 1, 17f to 1, 15f to 1)
private val LOW_BARS = listOf(23f to 1, 21f to 1, 19f to 1, 17f to 1)

/** A planet on its way from the list to the bar of its part. */
private const val FLY_MILLIS = 460

private fun atOnce(): ContentTransform = EnterTransition.None togetherWith ExitTransition.None

/** Another part beside the list: it comes from where the lamp goes. */
private fun past(down: Boolean) = ContentTransform(
    fadeIn(tween(260, 70, Out)) + slideInVertically(tween(330, 70, Out)) { (if (down) 1 else -1) * it / 22 }, fadeOut(tween(110)), sizeTransform = SizeTransform(clip = false),
)

/** Into a part and back on a phone. */
private fun deeper(into: Boolean) = ContentTransform(
    fadeIn(tween(260, 90, Out)) + slideInHorizontally(tween(340, 60, Out)) { (if (into) 1 else -1) * it / 9 },
    fadeOut(tween(150)) + slideOutHorizontally(tween(240, easing = Out)) { (if (into) -1 else 1) * it / 14 }, sizeTransform = SizeTransform(clip = false),
)

/** How a part is set now, in one line. */
internal fun told(part: SettingsPart, font: String, settings: Settings, cloud: Cloud, updates: Updates): String = when (part) {
    SettingsPart.Look -> lookTold(settings.look)
    SettingsPart.Page -> pageTold(font, settings.fontSize, settings.margins)
    SettingsPart.Control -> controlTold(settings.scrollMode, settings.effectiveTurn)
    SettingsPart.Auto -> autoTold(settings.autoFollowsPace, settings.autoSpeed(0))
    SettingsPart.Dropbox -> cloud.worst.let { cloudTold(cloud.signedIn, it?.refused == true, cloud.syncing, cloud.went, it?.kind ?: CloudKind.DROPBOX) }
    SettingsPart.Goal -> goalTold(settings.dailyGoal)
    SettingsPart.Move -> moveTold(updates.latest?.version, settings.checkUpdates)
    SettingsPart.About -> "Orbit Reader ${updates.version}"
}

/** The heading of a part beside the list, as on the PC: its name large in the light, and one quiet sentence. */
@Composable
internal fun Head(part: SettingsPart, wide: Dp, modifier: Modifier = Modifier, about: String = part.about) {
    // Such large letters need not grow as much as small ones do.
    val density = LocalDensity.current
    val more = density.fontScale.coerceAtMost(LARGER)
    val (letters, _) = fittingTitle(part.label, wide, HEADS) { titleLetters(with(density) { (it * more).dp.toSp().value }, FontWeight.Light) }
    // A line of the serif has half of its size as air above and below: that much sky is not to be given away.
    val high = with(density) { letters.fontSize.toDp() } * 1.2f
    Column(modifier) {
        Box(Modifier.height(high).wrapContentHeight(unbounded = true)) { Words(part.label, letters, Modifier.semantics { heading() }, maxLines = 1) { title } }
        Words(about, sayLetters(15f, FontWeight.Medium), Modifier.padding(start = 2.dp, top = 3.dp)) { quiet }
    }
}

/** So high is a heading with its sentence and the air under it, where it is as large as it can be. */
internal fun headHigh(letters: Float): Dp = (55.2f * minOf(letters, LARGER) + 3f + 20f * letters + 22f).dp

private const val LARGER = 1.12f
private val HEADS = listOf(46f to 1, 42f to 1, 38f to 1, 34f to 1, 30f to 1, 26f to 1, 22f to 1)

@Composable
private fun PartContent(
    part: SettingsPart, library: OrbitLibrary, settings: Settings, cloud: Cloud, updates: Updates, opened: Opened, days: Fortnight, place: Place,
    lift: ((String) -> Unit)?, speak: () -> Unit, open: (SettingsPart) -> Unit,
) {
    if (part == SettingsPart.Page) return PagePart(settings, opened, place)
    val scroll = rememberScrollState()
    // Shorter than the window it still reaches down to the ground: what belongs to the horizon stands there.
    val window = if (place.land == null) Modifier else Modifier.imePadding().sinking(scroll, place.sunk)
    Column(Modifier.fillMaxSize().then(window).verticalScroll(scroll).heightIn(min = place.high)) {
        Column(Modifier.fillMaxWidth().padding(horizontal = place.side).padding(top = place.top)) {
            if (place.beside) Head(part, place.inner, Modifier.padding(bottom = 22.dp), aboutTold(part, settings.eink))
            when (part) {
                SettingsPart.Look -> {
                    val sky = if (place.land == null) Dp.Infinity else place.high - place.sunk - place.top - headHigh(LocalDensity.current.fontScale) - LAST_AIR - WAITING.dp
                    LookPart(settings, opened, others = lift != null, most = sky, speak = speak)
                }
                SettingsPart.Control -> ControlPart(settings, opened.sample, place.screen)
                SettingsPart.Auto -> AutoPart(settings, opened, place)
                SettingsPart.Dropbox -> CloudPart(cloud, library)
                SettingsPart.Goal -> GoalPart(settings, opened, place, days) { scroll.maxValue == 0 }
                SettingsPart.Move -> MovePart(settings, cloud, updates) { open(SettingsPart.Dropbox) }
                SettingsPart.About -> AboutPart(library, updates)
                SettingsPart.Page -> {}
            }
        }
        End(part, settings, opened, days, place, lift)
    }
}

/**
 * The end of a part: the ground on a phone, room for it beside the list. On the horizon stand, under the lights, some books that wait to give
 * theirs, and under the goal the days of the last two weeks.
 */
@Composable
private fun ColumnScope.End(part: SettingsPart, settings: Settings, opened: Opened, days: Fortnight, place: Place, lift: ((String) -> Unit)?) {
    val from = place.left + place.side
    val high = skylineHigh(place)
    val waits = part == SettingsPart.Look && lift != null && !settings.eink
    // As long as nobody knows the days their place is kept: the horizon must not jump when they come.
    val counts = part == SettingsPart.Goal && opened.mayHaveDays
    val stands: (@Composable (Bow) -> Unit)? = when {
        waits -> ({ bow -> Waiting(opened.books, opened.lit(settings.skyBook)?.id, bow, from, place.side, place.inner, settings.light == LightChoice.Book, lift) })
        counts -> ({ bow ->
            val read = opened.days
            if (read == null) Spacer(Modifier.height(high + bow.rise.dp)) else Skyline(read, settings.dailyGoal, days, bow, from, place.side, place.inner, high)
        })
        else -> null
    }
    Spacer(Modifier.height(LAST_AIR))
    Spacer(Modifier.weight(1f))
    when {
        place.land != null -> if (stands == null) Spacer(Modifier.height(place.sunk)) else {
            stands(place.land)
            Spacer(Modifier.height(place.screen.height - place.land.low.dp))
        }
        place.room == Room.Low -> Spacer(Modifier.height(place.foot + 4.dp))
        else -> LandEnd(
            // Under the days there are their names already.
            place.wide, place.side, place.foot, atOnceTold().takeIf { part in AT_ONCE_PARTS && !counts }, if (waits) WAITING.dp else if (counts) high else 0.dp,
            under = if (counts && opened.days != null) ({ bow -> DayNames(Opened.DAYS, opened.today.dayOfWeek.value - 1, days, bow, from, place.inner) }) else null,
        ) { bow -> stands?.invoke(bow) }
    }
}

/** Where a press is all there is to do. */
private val AT_ONCE_PARTS = listOf(SettingsPart.Look, SettingsPart.Control, SettingsPart.Auto, SettingsPart.Goal)
