package dev.orbit.reader.library

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.look.ANSWER_MILLIS
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.TURN_MILLIS
import dev.orbit.reader.look.Weighty
import dev.orbit.reader.look.answering
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.pieces
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.rememberTicks
import kotlin.math.abs
import kotlin.math.sqrt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay

// The sky of the library: the open book hangs in its orbit and is the light of the night, its neighbours stand on the outer orbit, today lies
// on the edge of the ground.
//
// | file | |
// |---|---|
// | OrbitMath, SkyWays, HorizonMath, SkyTexts | reckoning and words, without Android |
// | SkyState | what is remembered; in it SkyRound, the covers as one round, and OrbitLamp, the lamp and the finger on its ring |
// | SkyHand | the finger |
// | SkyAir, SkyCovers, SkyPoster | light and covers |
// | SkyLetters, SkyName, SkyWords, SkyButtons, SkyBeside, SkyEmpty | what is written: sizes, names, the open book, what can be done with it, its neighbours, a sky without a book |
// | OrbitRing, OrbitLabel, OrbitPlate | the ring of the open book, its percent, the chapter under a finger |
// | HorizonLine, HorizonWords, HorizonPlate, HorizonGoal | the ground and its edge, today and what the horizon answers, the goal |

/** The first moment: the light comes up and the lamp runs to its place. */
private const val DAWN_MILLIS = 950

/** So long an answer of the horizon is seen; who needs more time to read or to press gets what the system says. */
private const val TOLD_MILLIS = 4200L

/**
 * The upper half of the library, and the ground under it on which the shelf stands. It fills the window: everything lies where `frame` says.
 * What moves is asked for while drawing, and a still sky draws no frames.
 */
@Composable
fun SkyScene(frame: Frame, sky: Sky?, today: Today, hands: Hands, state: SkyState, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val scope = rememberCoroutineScope()
    val round = remember(state) { state.settle() }.round
    round.tints = LocalTints.current
    // What moves is looked at there too: watched, it would compose the scene anew in every frame.
    if (Snapshot.withoutReadObservation { round.accept(sky) }) SideEffect { round.start(scope, look) }
    // What is shown may be behind what was given: a finger holds it.
    val shown = round.sky
    val paths = remember { Paths() }
    val path = paths.of(shown)
    val empty = shown == null && state.known
    SideEffect { round.bare = empty }
    Dawns(state, ready = state.known || shown != null)
    LampGoes(state, shown, path, scope)

    val letters = rememberSkyLetters(frame)
    val hour = rememberHour(state)
    val asked = remember { Asked() }
    val patience = LocalAccessibilityManager.current?.calculateRecommendedTimeoutMillis(TOLD_MILLIS, containsText = true, containsControls = true) ?: TOLD_MILLIS
    LaunchedEffect(asked.mark) { asked.show(look.still, patience) }
    var goal by remember { mutableStateOf(false) }
    val ticks = rememberTicks()
    val density = LocalDensity.current.density
    val places = remember { Places() }
    val hangs = remember { PlatePlace() }
    val answer = asked.shown?.let { answerOf(today, it, if (it == NOW) hour() else 0f, shown?.book?.id, state.find) }
    // On a wide screen the words about today stand far from most of what can be asked about: there the answer has a plate of its own and does not take their place.
    val wide = frame.scene == Scene.Wide
    fun setGoal() {
        asked.mark = null
        goal = true
    }

    val acts = SkyActs(
        read = {
            shown?.book?.let { book ->
                if (book.here) {
                    state.went = state.spot != null
                    hands.read(book, state.spot)
                } else if (book.id !in state.coming) hands.fetch(book, false)
            }
        },
        about = { shown?.book?.let(hands.about) },
        lift = hands.lift,
        ask = { x ->
            val mark = frame.horizon.markAt(today, hour(), x)
            // Asked twice a piece brings its book to the sky.
            val book = if (mark == null || mark != asked.mark) null else answerOf(today, mark, 0f, shown?.book?.id, state.find)?.book
            asked.mark = if (book == null) mark else null
            book?.let(hands.lift)
        },
        hush = { asked.mark = null },
        answer = {
            asked.mark = null
            if (answer?.mark == NOW) setGoal() else answer?.book?.let(hands.lift)
        },
        today = ::setGoal,
        menu = { under ->
            val book = when (under) { Under.Middle -> shown?.book; Under.Before -> shown?.before; Under.After -> shown?.after; else -> null }
            val at = frame.placeOf(under).run { Rect(Offset(left, top) * density, Size(width, height) * density).translate(places.inWindow) }
            if (book != null) state.menu?.invoke(book, at)
        },
        clouds = hands.clouds, toClouds = hands.toClouds, add = hands.add, home = { state.spot = null },
    )
    val label = rememberLabel(frame, shown, path, state)
    val inPlace = answer.takeIf { !wide }
    val touch = SkyTouch(
        frame, state, path, label, look, scope, ticks, { places.words(density) }, { places.boxOf(if (inPlace == null) places.today else places.answer, density) }, inPlace != null,
        { x -> frame.horizon.markAt(today, hour(), x) != null }, acts,
    )
    // Under a grid of all books nothing of the sky is there, for those who hear the page neither.
    val gone by remember(state) { derivedStateOf { state.risen >= 1f } }
    val words = @Composable { if (!gone) HorizonToday(frame, today, state, places, inPlace, { asked.light.value }, acts) }
    Box(modifier.fillMaxSize().onPlaced { places.scene = it }.skyHand(touch)) {
        SkyAir(frame, state)
        if (frame.scene != Scene.Low) words()
        if (!gone) {
            Hanging(touch, shown, paths.of(round.last), letters, places)
            if (empty || round.first) SkyEmpty(frame, letters, state, hands.add) { round.lightOfEmpty * state.sunk * state.dawned(0.1f, 0.7f) }
            if (shown != null || empty) {
                val away by remember(state) { derivedStateOf { state.spot != null } }
                SkyButtons(shown?.book, shown?.book?.let { path?.percent(path.home) ?: progress(it.percent) } ?: 0, away, frame, letters, state, acts)
            }
            if (wide) Besides(frame, state)
        }
        HorizonLand(frame, state)
        HorizonEdge(frame, today, hour, state, { asked.shown }, { asked.light.value }) { x ->
            // On a phone that lies the answer needs the place of the hours too.
            if (frame.scene == Scene.Low || wide && hangs.covers(x)) asked.light.value else 0f
        }
        if (!gone) HorizonSaid(frame, today, hour, shown?.book?.id, state.find, hands.lift)
        // On a phone that lies they stand on the ground.
        if (frame.scene == Scene.Low) words()
        if (path != null) OrbitPlate(frame, state, path)
        if (answer != null && wide) {
            val at = { today.pieceOf(answer.mark)?.let { frame.horizon.span(it).run { (first + second) / 2 } } ?: frame.horizon.now(hour()) }
            HorizonPlate(frame, answer, at, hangs, { asked.light.value * state.sunk }, acts.answer)
        }
    }
    if (goal) GoalQuestion(today, hands.goal) { goal = false }
}

/** What fingers can do in the sky; for those who hear the page the same. */
internal class SkyActs(
    val read: () -> Unit, val about: () -> Unit, val lift: (Book) -> Unit, /** What lies at this place of the horizon, in dp. */ val ask: (Float) -> Unit,
    /** The answer has been heard. */ val hush: () -> Unit, /** Where the answer leads. */ val answer: () -> Unit, /** The goal of the day. */ val today: () -> Unit,
    val menu: (Under) -> Unit, val clouds: List<CloudKind>, val toClouds: () -> Unit,
    val add: () -> Unit, /** The lamp goes back to the place of the reader. */ val home: () -> Unit,
)

/** Everything that hangs over the ground: the open book in its orbit, its neighbours, its words. */
@Composable
private fun Hanging(touch: SkyTouch, sky: Sky?, last: OrbitPath?, letters: SkyLetters, places: Places) {
    val frame = touch.frame
    val state = touch.state
    val round = state.round
    val path = touch.path
    val acts = touch.acts
    val label = touch.label
    // Only whether the lamp is away: its place is asked for while drawing, or everything would be composed anew with every step of a finger.
    val away by remember(state) { derivedStateOf { state.spot != null } }
    OrbitDisc(frame, state)
    OrbitTrail(frame, state, path, last, sky?.book?.way == Way.Finished) { label.box.takeIf { label.light > 0.3f } }
    if (path != null) OrbitSlider(frame, path, state)
    for (rider in round.ordered()) key(rider.book.id, rider.part == Part.Leaves) {
        val book = rider.book
        val open = rider.seat == 0
        val under = if (open) Under.Middle else if (rider.seat < 0) Under.Before else Under.After
        val does = if (open) actOf(book, away, coming = book.id in state.coming) else t("app.library.sky.show.spoken")
        SkyCover(
            rider, frame, state, { if (state.pressed == under) state.press else 0f },
            said = if (open) t("app.library.sky.cover.spoken", "title" to book.name) else saidOf(book), does = does,
            act = { if (open) acts.read() else round.send(rider.seat, touch.scope, touch.look)?.let(acts.lift) }, menu = if (state.menu == null) null else ({ acts.menu(under) }),
        )
    }
    EdgesOfScreen(frame, sky)
    round.last?.let { before ->
        key(before.book.id) {
            val told = remember(last, before) { toldOf(before.book, last, round.lastSpot) }
            Box(Modifier.clearAndSetSemantics { }) { SkyWords(before.book, told, frame, letters, remember { Telling() }) { round.lightOfLast * state.sunk } }
        }
    }
    if (sky != null) {
        key(sky.book.id) { OpenWords(sky.book, path, away, frame, letters, state, places, acts.about) }
        if (path != null) SkySteps(path, away, frame, letters, state) { spot ->
            state.spot = spot
            touch.ticks.light()
        }
    }
    OrbitPercent(label, state)
}

/** The words about the open book. They follow the lamp, so only they are composed anew while a finger leads it. */
@Composable
private fun OpenWords(book: Book, path: OrbitPath?, away: Boolean, frame: Frame, letters: SkyLetters, state: SkyState, places: Places, about: () -> Unit) {
    val told by remember(book, path) { derivedStateOf { toldOf(book, path, state.spot) } }
    val telling = Telling(away, state.finger.leads, { if (state.pressed == Under.Words) state.press else 0f }, places, about)
    SkyWords(book, told, frame, letters, telling) { state.round.light * state.sunk * state.dawned(0.1f, 0.7f) }
}

/** The ring for those who hear the page: a slider through the chapters. */
@Composable
private fun OrbitSlider(frame: Frame, path: OrbitPath, state: SkyState) {
    val at by remember(path) { derivedStateOf { state.spot?.chapter ?: path.chapter } }
    Spacer(
        Modifier.absoluteOffset((frame.x - frame.r).dp, (frame.y - frame.r).dp).size((frame.r * 2).dp).semantics {
            val percent = t("ui.percent", "n" to path.percent(state.spot?.let(path::share) ?: path.home))
            contentDescription = t("app.library.sky.orbit.spoken", "chapter" to path.title(at), "percent" to percent)
            pieces(path.count, at) { state.spot = if (it == path.chapter) null else Spot(it) }
        }
    )
}

/** On a phone the neighbours look in over the edges of the screen. There the system takes a finger for the way back; these two small places are ours. */
@Composable
private fun EdgesOfScreen(frame: Frame, sky: Sky?) {
    if (frame.scene != Scene.Phone && frame.scene != Scene.Tall) return
    for ((under, book) in listOf(Under.Before to sky?.before, Under.After to sky?.after)) if (book != null) {
        val place = frame.placeOf(under)
        val left = place.left.coerceAtLeast(0f)
        val right = place.right.coerceAtMost(frame.width)
        Spacer(Modifier.absoluteOffset(left.dp, place.top.dp).size((right - left).dp, place.height.dp).systemGestureExclusion())
    }
}

/** Where a cover hangs at rest. */
internal fun Frame.placeOf(under: Under): Box {
    if (under == Under.Middle || planets.isEmpty()) return cover
    val (x, y) = planetAt(if (under == Under.Before) 0 else 1)
    val (w, h) = planet
    return Box(x - w / 2, y - h / 2, x + w / 2, y + h / 2)
}

/** The first moment, once, as soon as somebody knows what hangs in the sky. */
@Composable
private fun Dawns(state: SkyState, ready: Boolean) {
    val look = LocalLook.current
    LaunchedEffect(ready) {
        if (!ready || state.dawn >= 1f) return@LaunchedEffect
        if (look.still) state.dawn = 1f else animate(0f, 1f, animationSpec = tween(DAWN_MILLIS, easing = LinearEasing)) { value, _ -> state.dawn = value }
    }
}

/** Brings the lamp to where it belongs: to the place of the reader, or to the one it was sent to. */
@Composable
private fun LampGoes(state: SkyState, sky: Sky?, path: OrbitPath?, scope: CoroutineScope) {
    val look = LocalLook.current
    val book = sky?.book
    // Until its chapters are known the percent of the shelf have to do.
    val home = path?.home ?: when (book?.way) { Way.Finished -> 1f; Way.Reading -> book.percent; else -> 0f }
    fun placeOf(spot: Spot?): Float = spot?.let { path?.share(it) } ?: home
    // On paper, and when the app was started again, it is there with the very picture that shows the book: an effect would come one picture later.
    fun atOnce() = look.still || state.round.back
    if (atOnce()) SideEffect {
        if (state.finger.leads) state.lamp.homeGoes(home, scope, still = true) else state.lamp.go(home, placeOf(if (state.went) null else state.spot), scope, still = true)
    }
    LaunchedEffect(path, home, book?.id) {
        state.hasRead()
        val first = state.dawn < 0.1f
        snapshotFlow { state.spot to state.finger.leads }.collect { (spot, leads) ->
            // A finger leads the lamp itself. The reader may get on elsewhere meanwhile, and the mark of his place goes there under the finger too.
            if (leads) {
                state.lamp.homeGoes(home, scope, look.still)
                return@collect
            }
            val to = placeOf(spot)
            // To the next chapter it only takes a step.
            val far = maxOf(abs(to - state.lamp.at), abs(home - state.lamp.home)).coerceAtMost(0.5f) * 2f
            val time = if (first) DAWN_MILLIS else (ANSWER_MILLIS + (TURN_MILLIS - ANSWER_MILLIS) * sqrt(far)).toInt()
            state.lamp.go(home, to, scope, still = atOnce(), tween(time, easing = Weighty))
        }
    }
}

/** What was asked on the horizon: it is told for a while and is seen until it has faded. */
@Stable
private class Asked {
    var mark by mutableStateOf<Mark?>(null)
    var shown by mutableStateOf<Mark?>(null)
        private set
    val light = Animatable(0f)

    suspend fun show(still: Boolean, patience: Long) {
        suspend fun go(to: Float) = if (still) light.snapTo(to) else light.animateTo(to, answering()).let { }
        if (mark != null) {
            shown = mark
            go(1f)
            delay(patience)
            mark = null
        } else {
            go(0f)
            shown = null
        }
    }
}

/** The hour of the day; it moves on while somebody looks, on paper of electronic ink less often. */
@Composable
private fun rememberHour(state: SkyState): () -> Float {
    val still = LocalLook.current.still
    var hour by remember { mutableFloatStateOf(state.clock()) }
    LaunchedEffect(still) {
        while (true) {
            hour = state.clock()
            delay(if (still) 600_000L else 60_000L)
        }
    }
    return { hour }
}

/** The path of the open book and of the one before it: a book of hundreds of chapters is not gone through anew for every percent. */
private class Paths {
    private var kept = emptyList<Pair<Sky, OrbitPath?>>()
    fun of(sky: Sky?): OrbitPath? {
        if (sky == null) return null
        fun same(known: Sky) = known.map === sky.map && known.book.run { id == sky.book.id && percent == sky.book.percent && way == sky.book.way }
        kept.firstOrNull { same(it.first) }?.let { return it.second }
        return pathOf(sky).also { kept = (listOf(sky to it) + kept).take(3) }
    }
}
