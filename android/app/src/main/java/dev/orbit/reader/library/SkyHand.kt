package dev.orbit.reader.library

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.input.pointer.util.addPointerInputChange
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.positionInWindow
import dev.orbit.reader.look.Look
import dev.orbit.reader.stats.Ticks
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlinx.coroutines.CoroutineScope

// One finger in the sky. It takes the lamp along the ring, brings a neighbour to the middle, turns all covers on to the next book, or only
// taps something. What is shown may change under it, news come when they like: nothing of a gesture holds on to old data, it asks anew
// with every step.

/** What a finger meets in the sky. */
internal enum class Under {
    Ring, Middle, Before, After,
    /** What is written about the open book. */
    Words,
    /** A piece of today, or the lamp of now. */
    Edge,
    /** The words about today and its goal, or the answer that stands in their place. */
    Today,
    Air,
    /** Not the sky any more. */
    Ground,
}

/** A finger is as wide as this on both sides of the ring, and a little more outside, where the ticks are. */
private const val INNER = 20f
private const val OUTER = 28f

/** How near a finger has to be to take the lamp itself. */
internal const val GRIP = 28f

/** Between two lines about the same book a finger still means the book. */
private const val LEADING = 7f

/**
 * `ring`: the open book has chapters. `words`: where something is written about it, and `percent` beside its lamp, unless the finger is so near that it means the
 * lamp. `today`: the place of the words about today. `edge`: something of the day lies there.
 */
internal fun Frame.under(
    x: Float, y: Float, sky: Sky?, ring: Boolean, words: List<Box> = emptyList(), percent: Box? = null, today: Box? = null, edge: (Float) -> Boolean = { false },
): Under {
    if (x > horizon.right) return Under.Ground
    val ground = horizon.y(x)
    val asks = today != null && x > today.left - 12f && x < today.right + 12f && y > today.top && y < today.bottom
    // On the line itself its pieces are meant, a little over it the words that stand there.
    if (abs(y - ground) < (if (asks) 9f else 20f) && edge(x)) return Under.Edge
    if (asks) return Under.Today
    if (y > ground) return Under.Ground
    if (sky == null) return Under.Air
    if (percent != null && x in percent.left - 4f..percent.right + 8f && y in percent.top - 8f..percent.bottom + 8f) return Under.Words
    if (ring && hypot(x - this.x, y - this.y) - r in -INNER..OUTER) return Under.Ring
    if (x in cover.left - 4f..cover.right + 4f && y in cover.top - 4f..cover.bottom + 4f) return Under.Middle
    for ((side, book) in listOf(0 to sky.before, 1 to sky.after)) if (book != null && side < planets.size) {
        val (px, py) = planetAt(side)
        val wide = if (scene == Scene.Wide) width - edges.right else px + planet.first / 2 + 6f
        // On a wide screen the words beside the cover belong to it.
        if (x > px - planet.first / 2 - 6f && x < wide && abs(y - py) < planet.second / 2 + 4f) return if (side == 0) Under.Before else Under.After
    }
    // Only where something is written: the air beside a short name answers nobody.
    if (words.any { x in it.left - 8f..it.right + 8f && y in it.top - LEADING..it.bottom + LEADING }) return Under.Words
    // At the sides the ground falls away from the box of the shelf: what lies between them the shelf takes, and one finger must not move both.
    return if (y > horizon.top) Under.Ground else Under.Air
}

/** Whether a finger that went this way from a point of the ring goes along it, and not across it: across, it wants the next book. */
internal fun along(share: Float, dx: Float, dy: Float, least: Float): Boolean {
    val angle = share * 2 * Math.PI
    return abs(dx * cos(angle) + dy * sin(angle)) >= hypot(dx, dy) * least
}

/** Where things stand in the scene. They tell it when they are placed, and it is asked for only when a finger comes. */
internal class Places {
    var scene: LayoutCoordinates? = null
    /** The words about today, and what stands in their place for a while. */
    var today: LayoutCoordinates? = null
    var answer: LayoutCoordinates? = null
    private class Said(val at: LayoutCoordinates, val name: Named?, val centred: Boolean)
    private val said = HashMap<String, Said>()

    /** A `name` has a place that is wider and higher than what is written in it. */
    fun tell(what: String, at: LayoutCoordinates, name: Named? = null, centred: Boolean = false) {
        said[what] = Said(at, name, centred)
    }

    val inWindow: Offset get() = scene?.takeIf { it.isAttached }?.positionInWindow() ?: Offset.Zero

    /** In dp of the scene. */
    fun boxOf(at: LayoutCoordinates?, density: Float): Box? {
        val scene = scene?.takeIf { it.isAttached } ?: return null
        val it = scene.localBoundingBoxOf(at?.takeIf { it.isAttached } ?: return null, clipBounds = false)
        return Box(it.left / density, it.top / density, it.right / density, it.bottom / density)
    }

    fun words(density: Float): List<Box> = said.values.mapNotNull { one ->
        val box = boxOf(one.at, density) ?: return@mapNotNull null
        val name = one.name ?: return@mapNotNull box
        val left = if (one.centred) box.x - name.wide / 2 else box.left
        box.copy(left = left, top = box.top + name.air, right = left + name.wide)
    }
}

/** Everything a gesture may need, as it is just now. */
internal class SkyTouch(
    val frame: Frame, val state: SkyState, val path: OrbitPath?, val label: OrbitLabel, val look: Look, val scope: CoroutineScope, val ticks: Ticks,
    /** What is written about the open book. */ val words: () -> List<Box>,
    /** Where the words about today stand, or for a while the answer of the horizon in their place. */ val today: () -> Box?, val answered: Boolean,
    /** Whether something of the day lies at this place of the horizon. */ val edge: (Float) -> Boolean, val acts: SkyActs,
) {
    fun under(at: Offset): Under {
        val lamp = frame.onOrbit(state.lamp.at)
        val percent = label.box?.takeIf { label.light > 0.5f && hypot(at.x - lamp.first, at.y - lamp.second) > GRIP }
        return frame.under(at.x, at.y, state.round.sky, path != null, words(), percent, today(), edge)
    }
}

@Composable
internal fun Modifier.skyHand(touch: SkyTouch): Modifier {
    val now by rememberUpdatedState(touch)
    return pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            // Under a grid of all books there is no sky.
            if (now.state.risen > 0.1f) return@awaitEachGesture
            val at = down.position / density
            // On a button only a swipe may still become of it.
            val under = if (down.isConsumed) Under.Air.takeIf { now.frame.under(at.x, at.y, null, false) == Under.Air } ?: Under.Ground else now.under(at)
            // What the horizon was asked about is answered once; whoever goes on to something else does not want to hear it any more.
            if (under != Under.Edge && under != Under.Today) now.acts.hush()
            when (under) {
                Under.Ground -> {}
                Under.Ring -> onRing(down) { now }
                else -> inTheAir(down, under) { now }
            }
        }
    }
}

/** So long a finger rests before the lamp comes to it. */
private const val REST = 180L

private fun shareOf(touch: SkyTouch, at: Offset, density: Float): Float = shareUnder(at.x / density - touch.frame.x, at.y / density - touch.frame.y)

/** The chapters rise at once; whose the finger is gets clear when it moves, rests or goes. */
private suspend fun AwaitPointerEventScope.onRing(down: PointerInputChange, now: () -> SkyTouch) {
    val first = now()
    val finger = first.state.finger
    val start = shareOf(first, down.position, density)
    finger.share = start
    finger.lay(true, first.scope, first.look.still)
    val beside = apart(start, first.state.lamp.at)
    val holds = abs(beside) * first.frame.length < GRIP
    val slop = viewConfiguration.touchSlop
    var last = down
    // Null: nobody knows yet; a finger that rests takes the lamp.
    val leads = withTimeoutOrNull(REST) {
        var known: Boolean? = null
        while (known == null) {
            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: return@withTimeoutOrNull false
            last = change
            if (change.isConsumed) return@withTimeoutOrNull false
            val way = change.position - down.position
            if (change.changedToUp()) {
                change.consume()
                known = true
            } else if (way.getDistance() > slop) known = along(start, way.x, way.y, if (holds) 0.35f else 0.55f)
        }
        known
    } ?: true
    if (!leads) {
        finger.lay(false, now().scope, now().look.still)
        if (last.pressed && !last.isConsumed) inTheAir(down, Under.Air, last) { now() }
        return
    }
    val held = if (holds) beside else 0f
    val was = first.state.spot
    val book = first.state.spotOf
    // A finger that the system takes for itself, or that loses its page, comes as a lifted one that somebody has consumed already.
    var lifted = !last.pressed
    // Laid down at the top a finger means the beginning, on whichever side of the long tick it lies; only led there from the end it means the end.
    var top = !holds && atTheTop(start, first.frame.length)
    var before = first.state.lamp.at
    if (abs(before - start) > 0.5f && !holds) before = start
    finger.leads = true
    try {
        before = now().lead(start, held, before, first = true, top)
        while (last.pressed) {
            val under = shareOf(now(), last.position, density)
            if (top && !atTheTop(under, now().frame.length)) {
                top = false
                before = under
            }
            before = now().lead(under, held, before, first = false, top)
            last = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
            if (!last.pressed) lifted = !last.isConsumed
            last.consume()
        }
    } finally {
        finger.leads = false
        finger.lay(false, now().scope, now().look.still)
        // Broken off it has meant nothing: the lamp goes back.
        if (!lifted) now().state.run { if (spotOf == book) spot = was }
    }
}

/** The lamp follows the finger, falls into the notches of the chapters, and every chapter is felt. Gives where the finger has led it. */
private fun SkyTouch.lead(under: Float, held: Float, before: Float, first: Boolean, top: Boolean): Float {
    val path = path ?: return before
    val to = if (top) 0f else if (first && held == 0f) under else ledTo(before, under, held)
    val old = state.spot
    val spot = path.rest(to, frame.length, whole = look.goal.eink)
    val share = spot?.let(path::share) ?: path.home
    if (spot != old) {
        state.spot = spot
        if (spot == null) ticks.firm() else if (spot.chapter != (old?.chapter ?: path.chapter)) ticks.light()
    }
    state.finger.share = share
    state.lamp.follow(share, scope, look.still)
    return to
}

/** Covers and empty sky: a tap, a long press, or the round is turned on. */
private suspend fun AwaitPointerEventScope.inTheAir(down: PointerInputChange, under: Under, begun: PointerInputChange? = null, now: () -> SkyTouch) {
    val round = now().state.round
    val slop = viewConfiguration.touchSlop
    val cover = under == Under.Middle || under == Under.Before || under == Under.After
    val answers = cover || under == Under.Words || under == Under.Today
    // A finger that catches covers in full flight means them and nothing that lies under it.
    val flying = round.pull != 0f
    var last = begun ?: down
    if (answers) now().press(under)
    if (begun == null) {
        val moved = withTimeoutOrNull(if (cover) viewConfiguration.longPressTimeoutMillis else Long.MAX_VALUE / 2) {
            while (true) {
                val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: return@withTimeoutOrNull false
                last = change
                if (change.isConsumed) return@withTimeoutOrNull false
                if (change.changedToUp()) {
                    now().press(null)
                    // On a neighbour one tap after the other leads from book to book, however fast they come.
                    if (!flying || under == Under.Before || under == Under.After) {
                        if (answers || under == Under.Edge) change.consume()
                        now().tapped(under, down.position / density)
                    }
                    return@withTimeoutOrNull false
                }
                if ((change.position - down.position).getDistance() > slop) return@withTimeoutOrNull true
            }
            @Suppress("UNREACHABLE_CODE") false
        }
        now().press(null)
        if (moved == null) {
            if (flying) return
            now().ticks.firm()
            now().acts.menu(under)
            // Until it is lifted this finger means nothing more.
            while (last.pressed) {
                last = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                last.consume()
            }
            return
        }
        if (!moved) return
    }
    val way = last.position - down.position
    val side = if (under == Under.Before) -1 else if (under == Under.After) 1 else 0
    val upright = abs(way.y) > abs(way.x)
    val wide = now().frame.scene == Scene.Wide
    if (round.sky == null) return
    // On a phone a finger that goes up or down is not one for the covers.
    if (side == 0 && upright && !(wide && down.position.x / density > now().frame.x - now().frame.r)) return
    last.consume()
    val from = down.position + way * (slop / way.getDistance().coerceAtLeast(slop))
    fun ways(d: Offset): Float = (d / density).let { (dx, dy) -> if (side != 0) now().frame.pulledIn(side, dx, dy) * side else now().frame.swiped(dx, dy, upright) }
    val speed = VelocityTracker()
    speed.addPointerInputChange(down)
    round.take(side)
    var lifted = false
    try {
        while (last.pressed) {
            speed.addPointerInputChange(last)
            round.drag(ways(last.position - from), now().look)
            last = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
            // See above: on phones the way back of the system begins at the edge where the neighbours look in.
            if (!last.pressed) lifted = !last.isConsumed
            last.consume()
        }
    } finally {
        val fast = if (lifted) speed.calculateVelocity().let { ways(Offset(it.x, it.y)) } else 0f
        now().apply { round.letGo(fast, scope, look, broken = !lifted)?.let { ticks.firm(); acts.lift(it) } }
    }
}

private fun SkyTouch.press(on: Under?) = state.press(on, scope, look.still)

private fun SkyTouch.tapped(under: Under, at: Offset) {
    val round = state.round
    when (under) {
        Under.Middle -> if (!round.moves) acts.read()
        Under.Before, Under.After -> round.send(if (under == Under.Before) -1 else 1, scope, look)?.let { ticks.firm(); acts.lift(it) }
        Under.Words -> if (!round.moves) acts.about()
        Under.Today -> if (answered) acts.answer() else acts.today()
        Under.Edge -> acts.ask(at.x)
        else -> {}
    }
}
