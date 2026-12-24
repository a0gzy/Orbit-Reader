package dev.orbit.reader.library

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Rect
import dev.orbit.reader.look.Out
import java.time.LocalTime
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * What the sky of the library remembers, and everything that moves in it. The page that shows the library makes one with [rememberSkyState]
 * and gives it to [SkyScene]; what is a public `var` here is for that page.
 */
@Stable
class SkyState internal constructor(dawned: Boolean = false, spot: Spot? = null, internal var spotOf: String? = null) {
    /** The lamp was taken to another place of the open book; null: it stands where the reader is. */
    var spot by mutableStateOf(spot)
    /** How much is seen of the cover in the orbit: 0 as long as a flight carries it. Read while drawing. */
    var coverShown by mutableFloatStateOf(1f)
    /** How far the ground has risen over the sky, 0 to 1: under a grid of all books nothing is left of the sky. Read while drawing. */
    var risen by mutableFloatStateOf(0f)
    /** Where the light of the open book falls on the shelf: the middle of the gap it left there, in dp of the window; null without one. Asked while drawing. */
    var gap: () -> Float? = { null }
    /** Finds the book of a piece of today's reading. */
    var find: (String) -> Book? = { null }
    /** Opens the menu of a book after a long press on its cover; the place is in pixels of the window. */
    var menu: ((Book, Rect) -> Unit)? = null
    /** The light of the program is that of the open book, not one that was chosen: then it leans towards a neighbour in the hand. */
    var follows: Boolean = true
    /** Whether the core has answered at all: an empty sky is not called empty before that. */
    var known by mutableStateOf(false)
    /** Files are being added. */
    var adding by mutableStateOf(false)
    /** Books on their way out of Dropbox. */
    var coming by mutableStateOf<Set<String>>(emptySet())
    /** The hour of the day, 19.5 is half past seven. */
    var clock: () -> Float = { LocalTime.now().let { it.hour + it.minute / 60f } }

    /**
     * The book that the sky itself brings to the middle, along its orbit or in the hand. When [Hands.lift] is called for it nothing has to fly:
     * its cover is on its way already, and the one before it goes to its seat among the neighbours.
     */
    val brings: String? get() = round.brought

    /** The page went away in the middle of a movement, with everything that moved it: when it comes back nothing hangs half-way. */
    internal fun settle(): SkyState = apply {
        hasRead()
        round.settle()
        lamp.settle()
        finger.settle()
        pressed = null
        press = 0f
        if (dawn > 0f) dawn = 1f
    }

    internal val round = SkyRound(this)
    internal val lamp = OrbitLamp()
    internal val finger = OrbitFinger()

    /** The cover under a finger, and how far it has answered, 0 to 1. */
    internal var pressed by mutableStateOf<Under?>(null)
        private set
    internal var press by mutableFloatStateOf(0f)
        private set
    private var pressing: Job? = null

    internal fun press(on: Under?, scope: CoroutineScope, still: Boolean) {
        if (on == null && pressed == null) return
        pressing?.cancel()
        if (on != null) pressed = on
        if (still) {
            press = 0f
            pressed = null
        } else pressing = scope.launch {
            animate(press, if (on == null) 0f else 1f, animationSpec = tween(if (on == null) 220 else 110, easing = Out)) { value, _ -> press = value }
            if (on == null) pressed = null
        }
    }

    /** The first moment: the light comes up, the lamp runs to its place. It passes once. */
    internal var dawn by mutableFloatStateOf(if (dawned) 1f else 0f)
    /** What was read today has been told once. */
    internal var dayKnown by mutableStateOf(false)

    /** The reader was opened from the place of the lamp: when he comes back that is the place where he is, and the lamp belongs there. */
    internal var went = false
    internal fun hasRead() {
        if (went) spot = null
        went = false
    }

    internal companion object {
        val Keeper = Saver<SkyState, List<Any>>(
            save = {
                // From a place that was read from already the reader has gone on: closed in the middle of a page the app comes back to where he is now.
                val spot = if (it.went) null else it.spot
                listOf(it.dawn > 0f, it.spotOf.orEmpty(), spot?.chapter ?: -1, spot?.within ?: 0f)
            },
            restore = { (dawned, of, chapter, within) ->
                val spot = if ((chapter as Int) < 0) null else Spot(chapter, within as Float)
                SkyState(dawned as Boolean, spot, (of as String).ifEmpty { null })
            },
        )
    }
}

/** For the page that shows the library. Kept above the reader and the statistics it survives them, and saved it survives the end of the app. */
@Composable
fun rememberSkyState(): SkyState = rememberSaveable(saver = SkyState.Keeper) { SkyState() }
