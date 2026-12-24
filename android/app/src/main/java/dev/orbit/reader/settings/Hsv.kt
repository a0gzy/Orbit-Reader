package dev.orbit.reader.settings

import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

// Colours as the sliders of the own theme move them. Plain arithmetic without Android, so that it can be tested.

/** Hue in degrees, how strong the colour is and how light, 0 to 1. */
internal data class Hsv(val hue: Float, val strong: Float, val light: Float) {
    val argb: Int
        get() {
            val c = light * strong
            val part = (hue % 360f + 360f) % 360f / 60f
            val x = c * (1 - abs(part % 2 - 1))
            val (r, g, b) = when (part.toInt()) {
                0 -> Triple(c, x, 0f)
                1 -> Triple(x, c, 0f)
                2 -> Triple(0f, c, x)
                3 -> Triple(0f, x, c)
                4 -> Triple(x, 0f, c)
                else -> Triple(c, 0f, x)
            }
            fun channel(value: Float) = ((value + light - c) * 255).roundToInt().coerceIn(0, 255)
            return 0xFF000000.toInt() or (channel(r) shl 16) or (channel(g) shl 8) or channel(b)
        }

    /** The same place on the sliders for a colour: where it has no hue of its own, the one that was there stays, and does not jump to red. */
    fun towards(argb: Int): Hsv {
        val new = of(argb)
        return Hsv(if (new.strong == 0f || new.light == 0f) hue else new.hue, if (new.light == 0f) strong else new.strong, new.light)
    }

    companion object {
        fun of(argb: Int): Hsv {
            val r = (argb shr 16 and 255) / 255f
            val g = (argb shr 8 and 255) / 255f
            val b = (argb and 255) / 255f
            val most = maxOf(r, g, b)
            val span = most - minOf(r, g, b)
            val hue = when {
                span == 0f -> 0f
                most == r -> 60 * (((g - b) / span + 6) % 6)
                most == g -> 60 * ((b - r) / span + 2)
                else -> 60 * ((r - g) / span + 4)
            }
            return Hsv(hue, if (most == 0f) 0f else span / most, most)
        }
    }
}

/** "F2EEE6". */
internal fun hexOf(argb: Int): String = String.format(Locale.ROOT, "%06X", argb and 0xFFFFFF)

/** What somebody typed as a code: only its digits, at most six of them; and the colour once there are six. */
internal fun hexTyped(text: String): Pair<String, Int?> {
    val digits = text.uppercase(Locale.ROOT).filter { it in "0123456789ABCDEF" }.take(6)
    return digits to if (digits.length == 6) (0xFF000000 or digits.toLong(16)).toInt() else null
}
