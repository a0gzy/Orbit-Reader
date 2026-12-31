package dev.orbit.reader.look

import android.app.Activity
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalRippleConfiguration
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RippleConfiguration
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.core.view.WindowCompat
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.say.pick
import kotlin.math.roundToInt

/** The colour of the light, see reference/THEMES.md. The words and the stored names are the same on the PC; the words stand in the order of these. */
enum class LightChoice(val key: String, /** A row of [PALETTES]; null: the one of the open book. */ val palette: Int?) {
    Book("book", null),
    Sea("sea", 6),
    Forest("forest", 5),
    Dusk("dusk", 8),
    Lilac("lilac", 10),
    Ember("ember", 2),
    Moon("moon", 7),
    Pearl("pearl", 9);

    val label: String get() = pick("app.charts.lights", ordinal)
}

/** What a reader chose for the whole program. */
data class Theme(val mode: ThemeMode, val light: LightChoice, val black: Boolean, val eink: Boolean)

/** The colours of a theme while this palette belongs to the open book. */
internal fun nightOf(theme: Theme, dark: Boolean, book: Int): Night {
    val palette = theme.light.palette ?: book
    return when {
        theme.eink -> Night.ink(dark)
        dark -> Night.dark(palette, theme.black, theme.light)
        else -> Night.light(palette, theme.light)
    }
}

/**
 * The light that is on. When another book is opened the colours go over to it in one movement; whoever draws asks for [now]
 * while drawing, so that nothing has to be composed anew in all these frames.
 */
@Stable
class Look internal constructor(first: Night, still: Boolean) {
    /** Where the colours are or are going. For what is composed and not drawn: it changes at once. */
    var goal by mutableStateOf(first)
        private set
    /** Nothing moves: on e-ink, and when the system is told so. */
    var still by mutableStateOf(still)
        internal set
    private var from = first
    private val way = Animatable(1f)
    /** A hand brings another book to the lamp: its light, and how near it is. */
    private var lean by mutableStateOf<Pair<Night, Float>?>(null)

    /** The colours of this frame. Ask for them only while drawing. */
    val now: Night by derivedStateOf {
        val own = if (way.value >= 1f) goal else from.mix(goal, way.value)
        lean?.let { (to, share) -> own.mix(to, share) } ?: own
    }

    // Whole numbers: as long as they stay the same nobody who asked for `steps` has anything to do.
    private val step by derivedStateOf { if (way.value >= 1f) STEPS else (way.value * STEPS).toInt() }
    private val leanStep by derivedStateOf { ((lean?.second ?: 0f) * STEPS).roundToInt() }
    private val leanTo by derivedStateOf { lean?.first }

    /**
     * The colours of this moment in a few steps, for what is many: words, signs, books on the shelf. Drawing all of them anew in every frame of a turning
     * light would cost more than everything that moves meanwhile, and on letters nobody sees the steps.
     */
    val steps: Night by derivedStateOf {
        val own = if (step >= STEPS) goal else from.mix(goal, step / STEPS.toFloat())
        leanTo?.let { own.mix(it, leanStep / STEPS.toFloat()) } ?: own
    }

    suspend fun go(to: Night) {
        if (to === goal && lean == null) return
        val start = now
        lean = null
        from = start
        // Between shades and mere black and white there is nothing in the middle.
        val at = if (still || start.eink || to.eink) 1f else 0f
        way.snapTo(at)
        goal = to
        if (at < 1f) way.animateTo(1f, turning())
    }

    /** The light of another book while a hand carries it there, 0 to 1; without one the hand let go. */
    fun lean(to: Night?, share: Float = 0f) {
        lean = to?.let { it to share.coerceIn(0f, 1f) }
    }

    private companion object {
        const val STEPS = 10
    }
}

val LocalLook = staticCompositionLocalOf<Look> { error("No look: OrbitTheme is missing") }

/** The whole program in the light of a book (`palette`, a row of [PALETTES]) or of the theme that was chosen. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OrbitTheme(theme: Theme, palette: Int, content: @Composable () -> Unit) {
    val system = isSystemInDarkTheme()
    val dark = when (theme.mode) {
        ThemeMode.System -> system
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val still = theme.eink || rememberSystemStill()
    val goal = remember(theme, dark, palette) { nightOf(theme, dark, palette) }
    val look = remember { Look(goal, still) }
    look.still = still
    LaunchedEffect(look, goal) { look.go(goal) }

    val view = LocalView.current
    val window = (view.context as? Activity)?.window
    // Until the first frame has gone out the look holds the goal already; later both change together.
    val shown = look.goal
    if (window != null && !view.isInEditMode) SideEffect {
        // Dark icons in the system bars over paper, light ones over night.
        val bars = WindowCompat.getInsetsController(window, view)
        bars.isAppearanceLightStatusBars = !shown.dark
        bars.isAppearanceLightNavigationBars = !shown.dark
    }
    val scheme = remember(shown) { schemeOf(shown) }
    val letters = remember { lettersOfApp() }
    MaterialTheme(scheme, SHAPES, letters) {
        CompositionLocalProvider(
            LocalLook provides look, LocalContentColor provides scheme.onBackground, LocalTextStyle provides letters.bodyLarge,
            // A wave of grey that runs through a button only smears on e-ink; and it cannot be drawn where there is no device.
            LocalRippleConfiguration provides if (theme.eink || view.isInEditMode) null else RippleConfiguration(shown.text),
        ) { LayerHost(content) }
    }
}

private val SHAPES = Shapes(
    extraSmall = RoundedCornerShape(12.dp), small = RoundedCornerShape(12.dp), medium = RoundedCornerShape(16.dp), large = RoundedCornerShape(20.dp), extraLarge = RoundedCornerShape(26.dp),
)

/** The same colours under the names Material has for them: dialogs, switches, sliders and fields. */
internal fun schemeOf(c: Night): ColorScheme {
    val edge = if (c.eink) c.text else mix(c.shelf, c.quiet, 0.55f)
    val high = if (c.dark) mix(c.shelf, c.well, 0.35f) else c.shelf
    return (if (c.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = c.lamp, onPrimary = c.ink, primaryContainer = c.well, onPrimaryContainer = c.text, inversePrimary = c.lamp,
        secondary = c.soft, onSecondary = c.ink, secondaryContainer = c.well, onSecondaryContainer = c.text,
        tertiary = c.rim, onTertiary = c.ink, tertiaryContainer = c.well, onTertiaryContainer = c.text,
        background = c.room, onBackground = c.text, surface = c.room, onSurface = c.text, surfaceVariant = c.well, onSurfaceVariant = c.quiet, surfaceTint = c.shelf,
        inverseSurface = c.well, inverseOnSurface = c.text, error = c.wrong, onError = c.room, errorContainer = c.well, onErrorContainer = c.wrong,
        outline = edge, outlineVariant = if (c.eink) c.text else mix(c.shelf, c.quiet, 0.22f), scrim = Color.Black,
        surfaceBright = c.shelf, surfaceDim = c.floor, surfaceContainerLowest = c.floor, surfaceContainerLow = c.shelf, surfaceContainer = c.shelf,
        surfaceContainerHigh = high, surfaceContainerHighest = c.well,
    )
}

/** Two colours mixed by their channels, as everywhere in this look. */
fun mix(from: Color, to: Color, share: Float): Color = Color(
    between(from.red, to.red, share).coerceIn(0f, 1f), between(from.green, to.green, share).coerceIn(0f, 1f), between(from.blue, to.blue, share).coerceIn(0f, 1f),
    between(from.alpha, to.alpha, share).coerceIn(0f, 1f),
)
