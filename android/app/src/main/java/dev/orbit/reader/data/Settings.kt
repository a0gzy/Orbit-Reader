package dev.orbit.reader.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

enum class ThemeMode { System, Light, Dark }

/** Reader preferences of this device; they are not synchronised. */
class Settings(context: Context) {
    private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)

    private var storedFont by mutableFloatStateOf(prefs.getFloat(FONT, DEFAULT_FONT))
    private var storedTheme by mutableStateOf(
        ThemeMode.entries.getOrElse(prefs.getInt(THEME, 0)) { ThemeMode.System }
    )
    private var storedSpread by mutableStateOf(prefs.getBoolean(SPREAD, true))
    private var storedJustify by mutableStateOf(prefs.getBoolean(JUSTIFY, true))

    /** Text size of the reader in sp. */
    var fontSize: Float
        get() = storedFont
        set(value) {
            storedFont = value.coerceIn(MIN_FONT, MAX_FONT)
            prefs.edit().putFloat(FONT, storedFont).apply()
        }

    var theme: ThemeMode
        get() = storedTheme
        set(value) {
            storedTheme = value
            prefs.edit().putInt(THEME, value.ordinal).apply()
        }

    /** Two pages side by side when the screen is wide enough. */
    var spread: Boolean
        get() = storedSpread
        set(value) {
            storedSpread = value
            prefs.edit().putBoolean(SPREAD, value).apply()
        }

    /** Justified text with hyphenation instead of a ragged right edge. */
    var justify: Boolean
        get() = storedJustify
        set(value) {
            storedJustify = value
            prefs.edit().putBoolean(JUSTIFY, value).apply()
        }

    companion object {
        const val MIN_FONT = 13f
        const val MAX_FONT = 34f
        const val DEFAULT_FONT = 19f
        private const val FONT = "font_size"
        private const val THEME = "theme"
        private const val SPREAD = "spread"
        private const val JUSTIFY = "justify"
    }
}
