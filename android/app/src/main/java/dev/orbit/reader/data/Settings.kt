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

    // ---- Reader: page turns, taps, auto turn, look --------------------------

    private inner class Choice<T : Enum<T>>(private val key: String, private val all: List<T>, default: T) {
        var value by mutableStateOf(all.getOrElse(prefs.getInt(key, default.ordinal)) { default })
        fun set(choice: T) {
            value = choice
            prefs.edit().putInt(key, choice.ordinal).apply()
        }
    }

    private inner class Amount(private val key: String, default: Float, private val range: ClosedFloatingPointRange<Float>) {
        var value by mutableFloatStateOf(prefs.getFloat(key, default).coerceIn(range))
        fun set(number: Float) {
            value = number.coerceIn(range)
            prefs.edit().putFloat(key, value).apply()
        }
    }

    private val turnChoice = Choice("turn_style", TurnStyle.entries, TurnStyle.Curl)
    private val leftChoice = Choice("tap_left", TapAction.entries, TapAction.Back)
    private val rightChoice = Choice("tap_right", TapAction.entries, TapAction.Forward)
    private val themeChoice = Choice("reader_theme", ReaderTheme.entries, ReaderTheme.App)
    private val speedNumber = Amount("turn_speed", 1f, 0.4f..2.5f)
    private val autoNumber = Amount("auto_turn", 1f, 0.3f..3f)
    private val spacingNumber = Amount("line_spacing", 1.45f, 1.1f..2.2f)
    private val marginNumber = Amount("margins", 1f, 0.3f..2.5f)
    private var storedAsk by mutableStateOf(prefs.getBoolean("ask_position", true))
    private var storedScroll by mutableStateOf(prefs.getBoolean("scroll_mode", false))

    /** Reading by scrolling a chapter up and down instead of turning pages. */
    var scrollMode: Boolean
        get() = storedScroll
        set(value) {
            storedScroll = value
            prefs.edit().putBoolean("scroll_mode", value).apply()
        }
    private var storedReplace by mutableStateOf(prefs.getString("replacements", "").orEmpty())

    /** How a page turns: curl as in Google, slide, fade or at once. */
    var turnStyle: TurnStyle
        get() = turnChoice.value
        set(value) = turnChoice.set(value)

    /** Speed of the turn animation: 1 is normal, more is faster. */
    var turnSpeed: Float
        get() = speedNumber.value
        set(value) = speedNumber.set(value)

    /** What a tap on the left and on the right third of the page does. */
    var tapLeft: TapAction
        get() = leftChoice.value
        set(value) = leftChoice.set(value)

    var tapRight: TapAction
        get() = rightChoice.value
        set(value) = rightChoice.set(value)

    /** Ask before opening a newer position from another device. */
    var askPosition: Boolean
        get() = storedAsk
        set(value) {
            storedAsk = value
            prefs.edit().putBoolean("ask_position", value).apply()
        }

    /**
     * Time an automatic page turn waits, against the reading speed: 1 waits
     * exactly as long as reading the words on the screen takes.
     */
    var autoTurn: Float
        get() = autoNumber.value
        set(value) = autoNumber.set(value)

    /** Colours of the page. */
    var readerTheme: ReaderTheme
        get() = themeChoice.value
        set(value) = themeChoice.set(value)

    var lineSpacing: Float
        get() = spacingNumber.value
        set(value) = spacingNumber.set(value)

    /** Width of the page margins against the usual ones. */
    var margins: Float
        get() = marginNumber.value
        set(value) = marginNumber.set(value)

    /** Replacement of names in the text, one "было = стало" per line. */
    var replacements: String
        get() = storedReplace
        set(value) {
            storedReplace = value
            prefs.edit().putString("replacements", value).apply()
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

enum class TurnStyle(val label: String) {
    Curl("Изгиб страницы (как в Google)"),
    Slide("Сдвиг"),
    Fade("Проявление"),
    None("Без анимации"),
}

enum class TapAction(val label: String) {
    Back("Назад"),
    Forward("Вперёд"),
    Menu("Меню"),
    Off("Ничего"),
}

/** Colours of the reading page. `App` follows the light or dark theme of the app. */
enum class ReaderTheme(val label: String, val paper: Long, val ink: Long, val muted: Long, val dark: Boolean) {
    App("Как в приложении", 0, 0, 0, false),
    Paper("Бумага", 0xFFF8F7F2, 0xFF29312C, 0xFF646D65, false),
    White("Белая", 0xFFFFFFFF, 0xFF1A1A1A, 0xFF6B6B6B, false),
    Sepia("Сепия", 0xFFF4E8D0, 0xFF4A3B28, 0xFF8A7458, false),
    Green("Мятная", 0xFFDCEBDD, 0xFF1F3324, 0xFF5B7360, false),
    Gray("Серая", 0xFFD9D9D6, 0xFF222222, 0xFF5F5F5C, false),
    Night("Ночная", 0xFF1B1F1C, 0xFFD8D6CE, 0xFF8E978F, true),
    Blue("Ночная синяя", 0xFF141B26, 0xFFC9D3E0, 0xFF7C8899, true),
    Brown("Ночная тёплая", 0xFF22190F, 0xFFD9C4A3, 0xFF8F7B60, true),
    Black("Чёрная (AMOLED)", 0xFF000000, 0xFFB8B8B8, 0xFF707070, true),
}
