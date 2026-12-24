package dev.orbit.reader.look

import android.provider.Settings
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import kotlin.math.pow

// How things move here. They have a weight: they answer at once and come to rest slowly. The same curves and times as on the PC.

/** Another book becomes the light: covers, lamp, title and all colours take this time together. */
const val TURN_MILLIS = 620

/** A book comes out of the shelf or goes back into it. */
const val PULL_MILLIS = 260

/** The answer to a finger. */
const val ANSWER_MILLIS = 200

/** Starts at full speed and comes to rest. */
val Out = Easing { t -> 1f - (1f - t).pow(3) }

/** What travels because it was sent: a little slower at first than [Out]. */
val Weighty = Easing { t -> Out.transform(t.pow(1.3f)) }

/** Leaves softly and arrives softly: strips that sink, pages that turn. */
val Both = Easing { t -> if (t < 0.5f) 4f * t * t * t else 1f - (2f - 2f * t).pow(3) / 2f }

fun <T> turning(): TweenSpec<T> = tween(TURN_MILLIS, easing = Weighty)
fun <T> pulling(): TweenSpec<T> = tween(PULL_MILLIS, easing = Out)
fun <T> answering(): TweenSpec<T> = tween(ANSWER_MILLIS, easing = Out)

/** From 0 to 1 between two values, softly at both ends. */
fun soft(value: Float, from: Float = 0f, to: Float = 1f): Float = ((value - from) / (to - from)).coerceIn(0f, 1f).let { it * it * (3f - 2f * it) }

fun between(from: Float, to: Float, share: Float): Float = from + (to - from) * share

/** Whether the system is told to show no movements; e-ink shows none either, see [Look.still]. */
@Composable
internal fun rememberSystemStill(): Boolean {
    val context = LocalContext.current
    return remember(context) { runCatching { Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }.getOrDefault(false) }
}
