package dev.orbit.reader.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.core.ShelfSort
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.Theme
import dev.orbit.reader.say.t
import kotlin.math.roundToInt

enum class ThemeMode { System, Light, Dark }

/** Reader preferences of this device; they are not synchronised. */
class Settings(context: Context) {
    private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    /** Re-reads of every value from the preferences, after an import. */
    private val reloads = ArrayList<() -> Unit>()

    private var storedFont by mutableFloatStateOf(prefs.getFloat(FONT, DEFAULT_FONT))
    private var storedTheme by mutableStateOf(storedMode())
    /** Dark unless something else was chosen: the program is a night with one book as its light. */
    private fun storedMode() = ThemeMode.entries.getOrElse(prefs.getInt(THEME, ThemeMode.Dark.ordinal)) { ThemeMode.Dark }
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

    /** The colour of the light: that of the open book, or one that stays the same. */
    var light: LightChoice
        get() = LightChoice.entries.firstOrNull { it.key == lightWords.value } ?: LightChoice.Book
        set(value) = lightWords.set(value.key)

    /** Pure black under everything at night, for screens where black costs no battery. */
    var blackGround: Boolean
        get() = blackFlag.value
        set(value) = blackFlag.set(value)

    /** All of these at once, as the look of the program asks for them. */
    val look: Theme get() = Theme(theme, light, blackGround, eink)

    /** The colours of the book that gave the light last: the first frame of the next start has them already. */
    var lampPalette: Int
        get() = lampNumber.value
        set(value) = lampNumber.set(value)

    private val languageWords = Words("language", "")
    /** The language of the app by its code; empty: that of the system. */
    var language: String
        get() = languageWords.value
        set(value) = languageWords.set(value)
    /** False until somebody has chosen one, or the first start has settled it. */
    val languageKnown: Boolean get() = prefs.contains("language")

    /** The book that hangs in the sky of the library when it is not the one that was read last; empty: that one. */
    var skyBook: String
        get() = skyWords.value
        set(value) = skyWords.set(value)

    /** The shelf shows covers side by side instead of spines. */
    var shelfGrid: Boolean
        get() = gridFlag.value
        set(value) = gridFlag.set(value)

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

    private inner class Choice<T : Enum<T>>(private val key: String, private val all: List<T>, private val default: T) {
        private fun read() = all.getOrElse(prefs.getInt(key, default.ordinal)) { default }
        var value by mutableStateOf(read())
        init { reloads += { value = read() } }
        fun set(choice: T) {
            value = choice
            prefs.edit().putInt(key, choice.ordinal).apply()
        }
    }

    private inner class Amount(private val key: String, private val default: Float, private val range: ClosedFloatingPointRange<Float>) {
        var value by mutableFloatStateOf(prefs.getFloat(key, default).coerceIn(range))
        init { reloads += { value = prefs.getFloat(key, default).coerceIn(range) } }
        fun set(number: Float) {
            value = number.coerceIn(range)
            prefs.edit().putFloat(key, value).apply()
        }
    }

    private inner class Whole(private val key: String, private val default: Int, private val range: IntRange) {
        var value by mutableIntStateOf(prefs.getInt(key, default).coerceIn(range))
        init { reloads += { value = prefs.getInt(key, default).coerceIn(range) } }
        fun set(number: Int) {
            value = number.coerceIn(range)
            prefs.edit().putInt(key, value).apply()
        }
    }

    private inner class Flag(private val key: String, private val default: Boolean) {
        var value by mutableStateOf(prefs.getBoolean(key, default))
        init { reloads += { value = prefs.getBoolean(key, default) } }
        fun set(on: Boolean) {
            value = on
            prefs.edit().putBoolean(key, on).apply()
        }
    }

    private inner class Words(private val key: String, private val default: String) {
        var value by mutableStateOf(prefs.getString(key, null) ?: default)
        init { reloads += { value = prefs.getString(key, null) ?: default } }
        fun set(text: String) {
            value = text
            prefs.edit().putString(key, text).apply()
        }
    }

    private val lightWords = Words("light", LightChoice.Book.key)
    private val blackFlag = Flag("black_ground", false)
    private val lampNumber = Whole(LAMP, 6, 0..13)
    private val skyWords = Words(SKY, "")
    private val gridFlag = Flag("shelf_grid", false)
    private val bookLineFlag = Flag("book_line", true)
    private val todaySpeedFlag = Flag("today_speed", true)
    private val timeLeftFlag = Flag("time_left", true)
    private val clockFlag = Flag("page_clock", true)
    private val batteryFlag = Flag("page_battery", true)
    private val autoLampFlag = Flag("auto_lamp", true)
    private val turnChoice = Choice("turn_style", TurnStyle.entries, TurnStyle.Curl)
    private val leftChoice = Choice("tap_left", TapAction.entries, TapAction.Back)
    private val rightChoice = Choice("tap_right", TapAction.entries, TapAction.Forward)
    private val speedNumber = Amount("turn_speed", 1f, 0.4f..2.5f)
    private val autoNumber = Amount("auto_turn", 1f, 0.3f..3f)
    private val autoSpeedNumber = Whole("auto_wpm", 0, 0..MAX_AUTO_SPEED)
    private val endByPaceFlag = Flag("auto_end_by_pace", true)
    private val endPauseNumber = Whole("auto_end_seconds", 5, 0..60)
    private val rotationChoice = Choice(ROTATION, ScreenLock.entries, ScreenLock.Free)
    private val goalNumber = Whole("daily_goal", 30, 0..600)
    private val touchedFlag = Flag(STATS_TOUCHED, false)
    private val pulledFlag = Flag(SHELF_TOUCHED, false)
    private val spacingNumber = Amount("line_spacing", 1.45f, 1.1f..2.2f)
    private val marginNumber = Amount("margins", 1f, 0.3f..2.5f)
    private val gutterNumber = Amount("gutter", 1f, 0.2f..3f)
    private val edgeNumber = Amount("top_bottom", 1f, 0.6f..2.5f)
    private val paragraphNumber = Amount("paragraph_spacing", 1f, 0f..2.5f)
    private val indentNumber = Amount("indent", 0f, 0f..3f)
    private val fontWords = Words("font", "serif")
    private val brightOwn = Flag("brightness_own", false)
    private val brightNumber = Amount("brightness", 0.5f, MIN_BRIGHTNESS..1f)
    private val einkFlag = Flag("eink", false)
    private val filterFlag = Flag("night_filter", false)
    private val warmthNumber = Amount("warmth", 0.45f, 0.05f..1f)
    private val updatesFlag = Flag("check_updates", true)
    private val toolbarWords = Words("toolbar", DEFAULT_TOOLBAR.joinToString(",") { it.name })
    private val themeWords = Words("reader_theme_name", migratedTheme())
    private val dayWords = Words("day_theme", ReaderTheme.Day.name)
    private val nightWords = Words("night_theme", ReaderTheme.Night.name)
    private var storedPaper by mutableStateOf(prefs.getInt("custom_paper", 0xFFF2EEE6.toInt()))
    private var storedInk by mutableStateOf(prefs.getInt("custom_ink", 0xFF2A2A2A.toInt()))
    private val customTextureChoice = Choice("custom_texture", Texture.entries, Texture.None)

    /** The theme chosen before themes were stored by name (an ordinal of the old list). */
    private fun migratedTheme(): String {
        if (!prefs.contains("reader_theme")) return ReaderTheme.App.name
        val old = listOf("App", "Paper", "White", "Sepia", "Green", "Gray", "Night", "Blue", "Brown", "Black")
        return old.getOrElse(prefs.getInt("reader_theme", 0)) { "App" }
    }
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
     * Speed of automatic turning and scrolling in words per minute, for a
     * reader whose measured speed is `pace`. Until a speed is chosen it follows
     * the measured one (with the multiplier older versions had instead).
     */
    fun autoSpeed(pace: Int): Int =
        (if (autoFollowsPace) (pace.coerceAtLeast(MIN_AUTO_SPEED) / autoNumber.value).roundToInt() else autoSpeedNumber.value)
            .coerceIn(MIN_AUTO_SPEED, MAX_AUTO_SPEED)

    /** Turns the multiplier of older versions into words per minute, once the speed is known. */
    fun adoptOldAutoTurn(pace: Int) {
        if (autoFollowsPace && autoNumber.value != 1f) chooseAutoSpeed((autoSpeed(pace) / 10f).roundToInt() * 10)
    }

    /** Whether automatic reading goes at the measured speed of the reader. */
    val autoFollowsPace: Boolean get() = autoSpeedNumber.value == 0

    /** Chooses the speed in words per minute; null goes back to the measured one. */
    fun chooseAutoSpeed(wordsPerMinute: Int?) {
        autoNumber.set(1f)
        autoSpeedNumber.set(wordsPerMinute?.coerceIn(MIN_AUTO_SPEED, MAX_AUTO_SPEED) ?: 0)
    }

    /**
     * At the end of a chapter automatic scrolling waits as long as reading the
     * rest of the screen takes; off, it waits `autoEndSeconds`.
     */
    var autoEndByPace: Boolean
        get() = endByPaceFlag.value
        set(value) = endByPaceFlag.set(value)

    var autoEndSeconds: Int
        get() = endPauseNumber.value
        set(value) = endPauseNumber.set(value)

    /** While the book reads itself a lamp goes along under the line that is read now. */
    var autoLamp: Boolean
        get() = autoLampFlag.value
        set(value) = autoLampFlag.set(value)

    /** The screen stays upright or sideways however the device is held. */
    var screenLock: ScreenLock
        get() = rotationChoice.value
        set(value) = rotationChoice.set(value)

    /** Minutes of reading a day the reader aims at; 0 without a goal. */
    var dailyGoal: Int
        get() = goalNumber.value
        set(value) = goalNumber.set(value)

    /** The thin line at the foot of the page: the whole book, with a point where one is. */
    var bookLine: Boolean
        get() = bookLineFlag.value
        set(value) = bookLineFlag.set(value)

    var todaySpeed: Boolean
        get() = todaySpeedFlag.value
        set(value) = todaySpeedFlag.set(value)
    var timeLeft: Boolean
        get() = timeLeftFlag.value
        set(value) = timeLeftFlag.set(value)
    var pageClock: Boolean
        get() = clockFlag.value
        set(value) = clockFlag.set(value)
    var pageBattery: Boolean
        get() = batteryFlag.value
        set(value) = batteryFlag.set(value)

    /** A chart of the statistics was moved by a finger once: nobody has to be told any more that it can be. */
    var statsTouched: Boolean
        get() = touchedFlag.value
        set(value) = touchedFlag.set(value)

    /** The same for the shelf: a book was taken out of it once. */
    var shelfTouched: Boolean
        get() = pulledFlag.value
        set(value) = pulledFlag.set(value)

    /** Colours of the page. Choosing one also remembers it as the day or the night theme. */
    var readerTheme: ReaderTheme
        get() = ReaderTheme.entries.firstOrNull { it.name == themeWords.value } ?: ReaderTheme.App
        set(value) {
            themeWords.set(value.name)
            if (value != ReaderTheme.App && value != ReaderTheme.Custom) {
                if (value.dark) nightWords.set(value.name) else dayWords.set(value.name)
            }
        }

    /** The theme the day/night button switches to. */
    val dayTheme: ReaderTheme get() = ReaderTheme.entries.firstOrNull { it.name == dayWords.value } ?: ReaderTheme.Day
    val nightTheme: ReaderTheme get() = ReaderTheme.entries.firstOrNull { it.name == nightWords.value } ?: ReaderTheme.Night

    /** Colours of the own theme. */
    var customPaper: Int
        get() = storedPaper
        set(value) {
            storedPaper = value
            prefs.edit().putInt("custom_paper", value).apply()
        }

    var customInk: Int
        get() = storedInk
        set(value) {
            storedInk = value
            prefs.edit().putInt("custom_ink", value).apply()
        }

    var customTexture: Texture
        get() = customTextureChoice.value
        set(value) = customTextureChoice.set(value)

    var lineSpacing: Float
        get() = spacingNumber.value
        set(value) = spacingNumber.set(value)

    /** Width of the margins at the left and right edges against the usual ones. */
    var margins: Float
        get() = marginNumber.value
        set(value) = marginNumber.set(value)

    /** Width of the margin between the two pages of a spread against the usual one. */
    var gutter: Float
        get() = gutterNumber.value
        set(value) = gutterNumber.set(value)

    /** Height of the margins above and below the text against the usual ones. */
    var topBottom: Float
        get() = edgeNumber.value
        set(value) = edgeNumber.set(value)

    /** Space between paragraphs in lines: 1 is one empty line, 0 none. */
    var paragraphSpacing: Float
        get() = paragraphNumber.value
        set(value) = paragraphNumber.set(value)

    /** Indent of the first line of a paragraph, in widths of the letter "м". */
    var indent: Float
        get() = indentNumber.value
        set(value) = indentNumber.set(value)

    /** Font of the text: a system family name or "file:" and the path of an added font. */
    var font: String
        get() = fontWords.value
        set(value) = fontWords.set(value)

    /** Own brightness of the reader instead of the system one. */
    var brightnessOwn: Boolean
        get() = brightOwn.value
        set(value) = brightOwn.set(value)

    /**
     * Brightness of the reader from 0 to 1; below 0 the screen is at its
     * lowest and the page is darkened further, as in Moon+.
     */
    var brightness: Float
        get() = brightNumber.value
        set(value) = brightNumber.set(value)

    /** E-ink look: black on white, no textures, pages change without animation. */
    var eink: Boolean
        get() = einkFlag.value
        set(value) = einkFlag.set(value)

    /** Warm light: blue is filtered out of the screen while reading. */
    var nightFilter: Boolean
        get() = filterFlag.value
        set(value) = filterFlag.set(value)

    /** Strength of the warm light filter. */
    var warmth: Float
        get() = warmthNumber.value
        set(value) = warmthNumber.set(value)

    /** Look for new versions on GitHub when the app starts. */
    var checkUpdates: Boolean
        get() = updatesFlag.value
        set(value) = updatesFlag.set(value)

    /** Buttons of the reading menu, in their order. */
    var toolbar: List<ToolButton>
        get() = toolbarWords.value.split(',').mapNotNull { name -> ToolButton.entries.firstOrNull { it.name == name } }
        set(value) = toolbarWords.set(value.joinToString(",") { it.name })

    /** The page turns as set, or at once in the e-ink look. */
    val effectiveTurn: TurnStyle get() = if (eink) TurnStyle.None else turnStyle

    /** Replacement of names in the text, one "было = стало" per line. */
    var replacements: String
        get() = storedReplace
        set(value) {
            storedReplace = value
            prefs.edit().putString("replacements", value).apply()
        }

    // ---- Export and import ---------------------------------------------------

    /** Values kept apart from the rest: re-read by hand after an import. */
    private fun reloadOwn() {
        storedFont = prefs.getFloat(FONT, DEFAULT_FONT).coerceIn(MIN_FONT, MAX_FONT)
        storedTheme = storedMode()
        storedSpread = prefs.getBoolean(SPREAD, true)
        storedJustify = prefs.getBoolean(JUSTIFY, true)
        storedGroup = ShelfGroup.entries.getOrElse(prefs.getInt(GROUP, 0)) { ShelfGroup.ALL }
        storedSort = ShelfSort.entries.getOrElse(prefs.getInt(SORT, 0)) { ShelfSort.RECENT }
        storedShown = prefs.getInt(SHOWN, 0b111)
        storedPaper = prefs.getInt("custom_paper", 0xFFF2EEE6.toInt())
        storedInk = prefs.getInt("custom_ink", 0xFF2A2A2A.toInt())
        storedAsk = prefs.getBoolean("ask_position", true)
        storedScroll = prefs.getBoolean("scroll_mode", false)
        storedReplace = prefs.getString("replacements", "").orEmpty()
    }

    /**
     * All settings of the reader and the shelf as JSON: each value with its
     * type, so an import restores exactly what was saved.
     */
    fun exportJson(device: String): String {
        val values = org.json.JSONObject()
        for ((key, value) in prefs.all.toSortedMap()) {
            if (key in OWN) continue
            val item = org.json.JSONObject()
            when (value) {
                is Boolean -> item.put("b", value)
                is Int -> item.put("i", value)
                is Long -> item.put("l", value)
                is Float -> item.put("f", value.toDouble())
                is String -> item.put("s", value)
                else -> continue
            }
            values.put(key, item)
        }
        return org.json.JSONObject()
            .put("format", EXPORT_FORMAT)
            .put("version", 1)
            .put("device", device)
            .put("saved", System.currentTimeMillis())
            .put("values", values)
            .toString(2)
    }

    /** What an exported file holds, before it is applied. */
    class Exported(val device: String, val saved: Long, val count: Int, internal val values: org.json.JSONObject)

    /** Reads an exported file; throws IllegalArgumentException when it is not one, with the words for the reader. */
    fun readExport(text: String): Exported {
        val root = try {
            org.json.JSONObject(text)
        } catch (_: org.json.JSONException) {
            throw IllegalArgumentException(t("app.reader.import.foreign"))
        }
        if (root.optString("format") != EXPORT_FORMAT) throw IllegalArgumentException(t("app.reader.import.foreign"))
        val values = root.optJSONObject("values") ?: throw IllegalArgumentException(t("app.reader.import.empty"))
        return Exported(root.optString("device"), root.optLong("saved"), values.length(), values)
    }

    /** Replaces the settings with the exported ones; values the file lacks stay as they are. */
    fun applyExport(exported: Exported, fontExists: (String) -> Boolean) {
        val edit = prefs.edit()
        for (key in exported.values.keys()) {
            if (key in OWN) continue
            val item = exported.values.optJSONObject(key) ?: continue
            when {
                item.has("b") -> edit.putBoolean(key, item.getBoolean("b"))
                item.has("i") -> edit.putInt(key, item.getInt("i"))
                item.has("l") -> edit.putLong(key, item.getLong("l"))
                item.has("f") -> edit.putFloat(key, item.getDouble("f").toFloat())
                item.has("s") -> {
                    var text = item.getString("s")
                    // A font added from a file on the other device may be missing here.
                    if (key == "font" && text.startsWith("file:") && !fontExists(text)) text = "serif"
                    edit.putString(key, text)
                }
            }
        }
        edit.commit()
        reloadOwn()
        reloads.forEach { it() }
    }

    companion object {
        const val MIN_FONT = 13f
        const val MAX_FONT = 34f
        const val DEFAULT_FONT = 19f
        const val MIN_BRIGHTNESS = -0.6f
        /** Limits of automatic reading, in words per minute. */
        const val MIN_AUTO_SPEED = 60
        const val MAX_AUTO_SPEED = 1000
        const val EXPORT_FORMAT = "orbit-reader-settings"
        /** Name of the settings file in the Dropbox folder. */
        const val CLOUD_FILE = "orbit-settings-v1.json"
        val DEFAULT_TOOLBAR = listOf(
            ToolButton.DayNight, ToolButton.Chapters, ToolButton.Bookmarks, ToolButton.Search,
            ToolButton.Auto, ToolButton.Look,
        )
        private const val ROTATION = "screen_lock"
        private const val STATS_TOUCHED = "stats_touched"
        private const val SHELF_TOUCHED = "shelf_touched"
        private const val LAMP = "lamp_palette"
        private const val SKY = "sky_book"
        /** Settings of this very device: neither exported nor imported. The last one is a leaving of 0.5.0, books take their colours from the covers now. */
        private val OWN = setOf(ROTATION, STATS_TOUCHED, SHELF_TOUCHED, LAMP, SKY, "language", "book_hues")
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

enum class TurnStyle(private val durationScale: Float = 1f) {
    Curl(1.7f), Slide, Fade, None(0f), Cover(1.15f), Lift(1.25f);

    fun millis(base: Int, speed: Float): Int = (base * durationScale / speed).toInt()
}

/** Whether the screen turns with the device or stays as it is. */
enum class ScreenLock { Free, Portrait, Landscape }

enum class TapAction {
    Back, Forward, Menu, Off;

    val label: String
        get() = when (this) {
            Back -> t("app.reader.tap.back")
            Forward -> t("app.reader.tap.forward")
            Menu -> t("app.reader.tap.menu")
            Off -> t("app.reader.tap.off")
        }
}

/** Surface of the page drawn under the text. */
enum class Texture {
    None, Paper, Linen;

    val label: String
        get() = when (this) {
            None -> t("app.reader.own.surface.none.short")
            Paper -> t("app.reader.own.surface.paper.short")
            Linen -> t("app.reader.own.surface.linen.short")
        }
}

/**
 * Colours of the reading page. `App` follows the light or dark theme of the
 * app; `Custom` takes the colours chosen by the reader. Stored by name.
 */
enum class ReaderTheme(
    val paper: Long,
    val ink: Long,
    val muted: Long,
    val dark: Boolean,
    val texture: Texture = Texture.None,
) {
    App(0, 0, 0, false),
    Day(0xFFE5E2DD, 0xFF262626, 0xFF6E6A64, false, Texture.Paper),
    Night(0xFF2A2A2A, 0xFFCCCCCC, 0xFF8C8C8C, true, Texture.Linen),
    White(0xFFFFFFFF, 0xFF1A1A1A, 0xFF6B6B6B, false),
    Beige(0xFFD9C7A3, 0xFF3A2E1C, 0xFF6F5E43, false, Texture.Paper),
    Light(0xFFDBD7D1, 0xFF222222, 0xFF625F5A, false),
    Black(0xFF000000, 0xFFB8B8B8, 0xFF707070, true),
    Slate(0xFF3A434A, 0xFFD2D8DC, 0xFF97A1A8, true),
    Graphite(0xFF3A3A3A, 0xFFD4D4D4, 0xFF9A9A9A, true),
    Paper(0xFFF8F7F2, 0xFF29312C, 0xFF646D65, false),
    Sepia(0xFFF4E8D0, 0xFF4A3B28, 0xFF8A7458, false, Texture.Paper),
    Green(0xFFDCEBDD, 0xFF1F3324, 0xFF5B7360, false),
    Gray(0xFFD9D9D6, 0xFF222222, 0xFF5F5F5C, false),
    Forest(0xFF1B1F1C, 0xFFD8D6CE, 0xFF8E978F, true),
    Blue(0xFF141B26, 0xFFC9D3E0, 0xFF7C8899, true),
    Brown(0xFF22190F, 0xFFD9C4A3, 0xFF8F7B60, true),
    Custom(0, 0, 0, false);

    /** One short word: it stands under a small picture of the page. For the others [dev.orbit.reader.settings.paperTold] has a word of its own, their label is never seen. */
    val label: String
        get() = when (this) {
            Day -> t("app.reader.paper.day.short")
            Night -> t("app.reader.paper.night.short")
            White -> t("app.reader.paper.white.short")
            Beige -> t("app.reader.paper.beige.short")
            Light -> t("app.reader.paper.pale.short")
            Slate -> t("app.reader.paper.slate.short")
            Graphite -> t("app.reader.paper.graphite.short")
            Paper -> t("app.reader.paper.paper.short")
            Sepia -> t("app.reader.paper.sepia.short")
            Green -> t("app.reader.paper.mint.short")
            Gray -> t("app.reader.paper.gray.short")
            Custom -> t("app.reader.paper.own.short")
            App, Black, Forest, Blue, Brown -> name
        }
}

/** A button of the reading menu; the reader picks which and in what order. */
enum class ToolButton {
    DayNight, Chapters, Bookmarks, Search, Pictures, Auto, Look, Themes, Control, Filter, Eink, Scroll, Rotation, Sync;

    /** Its name in a list; most of them stand under its sign in the bar, too. */
    val label: String
        get() = when (this) {
            DayNight -> t("app.reader.tool.daynight")
            Chapters -> t("app.reader.tool.chapters.short")
            Bookmarks -> t("app.reader.tool.marks.short")
            Search -> t("app.reader.tool.search.short")
            Pictures -> t("app.reader.tool.pictures.short")
            Auto -> t("app.reader.tool.auto")
            Look -> t("app.reader.tool.text.short")
            Themes -> t("app.reader.tool.themes.short")
            Control -> t("app.reader.tool.control.short")
            Filter -> t("app.reader.tool.warm")
            Eink -> t("app.reader.tool.eink.short")
            Scroll -> t("app.reader.tool.scroll.short")
            Rotation -> t("app.reader.tool.rotation.short")
            Sync -> t("app.reader.tool.exchange")
        }
}
