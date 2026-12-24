package dev.orbit.reader.library

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.turning
import kotlin.math.abs
import kotlin.math.exp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/** The lamp on its orbit: where it belongs, and how far it still has to go. The place of the reader and the one of the lamp are shares of the book. */
@Stable
internal class OrbitLamp {
    private var homeGoal by mutableFloatStateOf(0f)
    private var goal by mutableFloatStateOf(0f)
    private var homeGap by mutableFloatStateOf(0f)
    private var gap by mutableFloatStateOf(0f)
    private var going: Job? = null
    private var chase: Job? = null

    /** What is seen in this frame. Ask while drawing. */
    val home: Float get() = (homeGoal + homeGap).coerceIn(0f, 1f)
    val at: Float get() = (goal + gap).coerceIn(0f, 1f)
    /** Where it will stand. */
    val target: Float get() = goal

    /** Both go to their places, from where they are now. */
    fun go(home: Float, to: Float, scope: CoroutineScope, still: Boolean, spec: AnimationSpec<Float> = turning()) {
        if (home == homeGoal && to == goal) return
        stop()
        val fromHome = this.home - home
        val from = at - to
        homeGoal = home
        goal = to
        homeGap = if (still) 0f else fromHome
        gap = if (still) 0f else from
        if (!still) going = scope.launch {
            animate(1f, 0f, animationSpec = spec) { left, _ ->
                homeGap = fromHome * left
                gap = from * left
            }
        }
    }

    /** Under a finger: it goes after it quickly but without a jump, so it falls softly into the notch of a chapter too. */
    fun follow(to: Float, scope: CoroutineScope, still: Boolean) = catchUp(home = homeGoal, to = to, scope, still)

    /** The reader has got on elsewhere while a finger leads the lamp: only the mark of his place goes there. */
    fun homeGoes(home: Float, scope: CoroutineScope, still: Boolean) {
        if (home != homeGoal) catchUp(home, goal, scope, still)
    }

    private fun catchUp(home: Float, to: Float, scope: CoroutineScope, still: Boolean) {
        going?.cancel()
        val fromHome = this.home - home
        val from = at - to
        homeGoal = home
        goal = to
        homeGap = fromHome
        gap = from
        if (still) settle() else if (chase?.isActive != true) chase = scope.launch {
            var last = 0L
            while (isActive && (abs(gap) > 0.0003f || abs(homeGap) > 0.0003f)) withFrameNanos { now ->
                val left = exp(-(if (last == 0L) 16_000_000 else now - last) / 1e9f * 32f)
                last = now
                gap *= left
                homeGap *= left
            }
            gap = 0f
            homeGap = 0f
        }
    }

    /** Wherever it was going, it is there. */
    fun settle() {
        stop()
        homeGap = 0f
        gap = 0f
    }

    private fun stop() {
        going?.cancel()
        chase?.cancel()
    }
}

/** A finger on the ring of the open book. */
@Stable
internal class OrbitFinger {
    /** The share of the book under it: there the chapters rise. Read while drawing. */
    var share by mutableFloatStateOf(0f)
    /** How far they have risen, 0 to 1. */
    var rise by mutableFloatStateOf(0f)
        private set
    /** It holds the lamp and leads it. */
    var leads by mutableStateOf(false)
    /** Where the plate about its chapter stands, in dp: the numbers beside the ring give way to it. */
    var plate by mutableStateOf<Box?>(null)
    private var rising: Job? = null

    fun settle() {
        rising?.cancel()
        rise = 0f
        leads = false
    }

    fun lay(on: Boolean, scope: CoroutineScope, still: Boolean) {
        rising?.cancel()
        if (on) plate = null
        val to = if (on) 1f else 0f
        if (still) rise = to
        else rising = scope.launch { animate(rise, to, animationSpec = tween(if (on) 160 else 260, easing = Out)) { value, _ -> rise = value } }
    }
}
