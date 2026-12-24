package dev.orbit.reader.library

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateDecay
import androidx.compose.animation.core.calculateTargetValue
import androidx.compose.animation.core.spring
import androidx.compose.animation.splineBasedDecay
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.Density
import dev.orbit.reader.look.answering
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** So far something can be pulled over its end. */
private const val STRETCH = 90f

/** One step of a finger over a way from 0 to `most`: over its ends it gives less the further it is pulled, and comes back as fast as the finger. */
internal fun stretched(at: Float, by: Float, most: Float): Float {
    val edge = at.coerceIn(0f, most)
    val over = at - edge
    if (over * by < 0f) {
        val left = over + by
        return if (left * over >= 0f) edge + left else stretched(edge, left, most)
    }
    val base = if (over == 0f) (at + by).coerceIn(0f, most) else edge
    val rest = if (over == 0f) at + by - base else by
    val gives = (1f - abs(over) / STRETCH).coerceAtLeast(0f) * 0.5f
    return (base + over + rest * gives).coerceIn(-STRETCH, most + STRETCH)
}

/** Where a long row or a long page stands, in dp: it follows a finger, flies on when it is let go, and gives a little at its ends. */
@Stable
internal class RowRoll {
    var at by mutableFloatStateOf(0f)
    /** The longest way. */
    var most by mutableFloatStateOf(0f)
        private set
    private var job: Job? = null
    val moving: Boolean get() = job?.isActive == true
    /** The same friction as everywhere on Android: a dp is a pixel of density 1. */
    private val decay by lazy { splineBasedDecay<Float>(Density(1f)) }

    /** Another length. Gives back how far the place had to jump because the way got shorter. */
    fun resize(most: Float): Float {
        this.most = most.coerceAtLeast(0f)
        val before = at
        if (at > this.most) {
            stop()
            at = this.most
        }
        return at - before
    }

    /** Whether it was on its way: then the finger only stops it. */
    fun stop(): Boolean = moving.also {
        job?.cancel()
        job = null
    }

    fun rest() {
        stop()
        at = at.coerceIn(0f, most)
    }

    fun by(way: Float) {
        at = stretched(at, way, most)
    }

    /** Let go with this speed in dp a second. */
    fun fling(scope: CoroutineScope, speed: Float, still: Boolean) {
        stop()
        if (still) {
            // One new picture instead of many.
            at = decay.calculateTargetValue(at.coerceIn(0f, most), speed).coerceIn(0f, most)
            return
        }
        job = scope.launch {
            var left = 0f
            if (at in 0f..most && most > 0f && abs(speed) > 30f) AnimationState(at, speed).animateDecay(decay) {
                if (value in 0f..most) at = value else {
                    at = value.coerceIn(0f, most)
                    left = velocity
                    cancelAnimation()
                }
            }
            val edge = at.coerceIn(0f, most)
            // It runs a little over its end and comes back.
            if (left != 0f || edge != at) animate(at, edge, left * 0.35f, spring(stiffness = 190f)) { value, _ -> at = value.coerceIn(-STRETCH, most + STRETCH) }
        }
    }

    /** Goes to a place by itself; without a movement when `spec` is null. */
    fun glide(scope: CoroutineScope?, to: Float, spec: AnimationSpec<Float>? = answering()) {
        val goal = to.coerceIn(0f, most)
        stop()
        if (spec == null || goal == at || scope == null) at = goal
        else job = scope.launch { animate(at, goal, animationSpec = spec) { value, _ -> at = value } }
    }
}
