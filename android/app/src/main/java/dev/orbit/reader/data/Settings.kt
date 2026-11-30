package dev.orbit.reader.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.core.ShelfSort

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

    private var storedGroup by mutableStateOf(
        ShelfGroup.entries.getOrElse(prefs.getInt(GROUP, 0)) { ShelfGroup.ALL }
    )
    private var storedSort by mutableStateOf(
        ShelfSort.entries.getOrElse(prefs.getInt(SORT, 0)) { ShelfSort.RECENT }
    )
    private var storedShown by mutableStateOf(prefs.getInt(SHOWN, 0b111))

    /** How the shelf groups books: series, author, tag... */
    var shelfGroup: ShelfGroup
        get() = storedGroup
        set(value) {
            storedGroup = value
            prefs.edit().putInt(GROUP, value.ordinal).apply()
        }

    var shelfSort: ShelfSort
        get() = storedSort
        set(value) {
            storedSort = value
            prefs.edit().putInt(SORT, value.ordinal).apply()
        }

    /** Which books the shelf shows: bit 0 unread, bit 1 being read, bit 2 finished. */
    fun shows(kind: Int): Boolean = storedShown and (1 shl kind) != 0

    fun setShows(kind: Int, on: Boolean) {
        storedShown = if (on) storedShown or (1 shl kind) else storedShown and (1 shl kind).inv()
        prefs.edit().putInt(SHOWN, storedShown).apply()
    }

    companion object {
        const val MIN_FONT = 13f
        const val MAX_FONT = 34f
        const val DEFAULT_FONT = 19f
        private const val FONT = "font_size"
        private const val THEME = "theme"
        private const val SPREAD = "spread"
        private const val JUSTIFY = "justify"
        private const val GROUP = "shelf_group"
        private const val SORT = "shelf_sort"
        private const val SHOWN = "shelf_shown"
        const val UNREAD = 0
        const val READING = 1
        const val FINISHED = 2
    }
}
