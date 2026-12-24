package dev.orbit.reader.reader

import android.app.Activity
import android.graphics.Paint
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalRippleConfiguration
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RippleConfiguration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Look
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PALETTES
import dev.orbit.reader.look.contrast
import dev.orbit.reader.look.mixed
import dev.orbit.reader.look.schemeOf

// The light of the menu on the page it comes to. That page may have colours of its own: white paper while the program is dark, a grey cloth
// beside a violet cover. So what comes over it takes its ground from the page and its light from the book, as on the PC (paper.rs): nothing dark
// lies like soot on light paper, and no mist on dark one.

/** The ground of the page, as it is painted under its text. */
@Immutable
internal class PageGround(
    /** With its cloth or paper; the pattern begins at the upper left corner of the window. */
    val fill: Paint,
    /** So much of the sky of the book is seen on it over the horizon and at the upper edge, 0 to 1. */
    val low: Float, val high: Float,
    /** So much of the last line before the horizon sinks into it. Together with the dusk that lies there it can still be read. */
    val pale: Float,
)

internal fun groundOf(fill: Paint, own: Boolean, light: Night): PageGround = when {
    light.eink -> PageGround(fill, 0f, 0f, 0f)
    // By day there is no dusk.
    !light.dark -> PageGround(fill, 0f, 0f, 0.36f)
    // A cloth goes on up to the horizon: the dusk only falls on it.
    own -> PageGround(fill, 0.5f, 0f, 0.3f)
    else -> PageGround(fill, 1f, 1f, 0.2f)
}

/** Everything in it stands in the light of this page. `own`: its colours are not those of the program. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun InLightOfPage(page: PageLook, own: Boolean, black: Boolean, eink: Boolean, content: @Composable () -> Unit) {
    val program = LocalLook.current
    val lit = program.goal
    val goal = remember(lit, page, own, black, eink) {
        // On e-ink the page is white in every theme, and so is what belongs to it.
        if (eink) Night.ink(dark = page.dark) else if (own) lightOn(lit, page.paper, page.ink, page.dark, black) else lit
    }
    val look = remember { Look(goal, program.still) }
    look.still = program.still
    LaunchedEffect(look, goal) { look.go(goal) }
    val shown = look.goal

    val view = LocalView.current
    val window = (view.context as? Activity)?.window
    if (window != null && !view.isInEditMode) {
        // The bars of the system come with the menu and lie on the page: dark signs on light paper.
        fun signs(dark: Boolean) = WindowCompat.getInsetsController(window, view).run {
            isAppearanceLightStatusBars = dark
            isAppearanceLightNavigationBars = dark
        }
        SideEffect { signs(!shown.dark) }
        DisposableEffect(window) { onDispose { signs(!program.goal.dark) } }
    }
    val scheme = remember(shown) { schemeOf(shown) }
    val waves = LocalRippleConfiguration.current
    MaterialTheme(scheme, MaterialTheme.shapes, MaterialTheme.typography) {
        CompositionLocalProvider(
            LocalLook provides look, LocalContentColor provides scheme.onBackground,
            LocalRippleConfiguration provides if (waves == null) null else RippleConfiguration(shown.text), content = content,
        )
    }
}

/** The palette a light was made of: the cloth of a spine is the same by night and by day. */
internal fun paletteOf(light: Night): Int = PALETTES.indices.firstOrNull { Night.ofBook(it).clothTop(0) == light.clothTop(0) } ?: 6

/** The light of the same book on a page with this paper and this ink. */
internal fun lightOn(light: Night, paper: Color, ink: Color, dark: Boolean, black: Boolean): Night {
    val palette = paletteOf(light)
    val ground = paper.toArgb() or OPAQUE
    val c = if (dark) nightOn(palette, ground, black) else dayOn(palette, ground)
    c[PAGE] = ground
    c[PRINT] = ink.toArgb() or OPAQUE
    c[SKY_TOP] = ground
    return Night(c, dark)
}

/** Dark letters: everything beside them is a shade of the paper, and the lamp is turned down until it stands out from it. */
private fun dayOn(palette: Int, paper: Int): IntArray {
    val own = Night.ofBook(palette)
    val c = tonesOf(Night.light(palette))
    val rim = own.rim.toArgb()
    fun shade(share: Float) = mixed(paper, own.quiet.toArgb(), share)
    c[ROOM] = paper
    c[FLOOR] = shade(0.16f)
    c[SHELF] = mixed(paper, WHITE, 0.6f)
    c[WELL] = shade(0.26f)
    c[SKY_LOW] = paper
    c[LAND_TOP] = shade(0.13f)
    c[LAND_LOW] = shade(0.08f)
    c[QUIET] = until(mixed(own.well.toArgb(), own.quiet.toArgb(), 0.36f), own.room.toArgb()) { contrast(it, c[WELL]) >= 4.6f }
    c[LAMP] = until(mixed(rim, own.lamp.toArgb(), 0.1f), own.core.toArgb()) { contrast(it, WHITE) >= 4.6f && contrast(it, c[LAND_TOP]) >= 3f }
    c[READ_FIRST] = mixed(rim, paper, 0.38f)
    c[LEFT] = mixed(rim, paper, 0.55f)
    for ((tone, share, least) in listOf(Triple(0, 0.46f, 1.27f), Triple(1, 0.34f, 1.16f))) c[REST + tone] = until(shade(share), own.quiet.toArgb()) { contrast(it, paper) >= least }
    return c
}

/** Light letters. The night of the book stays as it is, as long as it can be told apart from this page. */
private fun nightOn(palette: Int, paper: Int, black: Boolean): IntArray {
    val own = Night.ofBook(palette)
    val c = tonesOf(Night.dark(palette, black))
    for ((role, least) in listOf(QUIET to 4.6f, TITLE to 4.6f, TEXT to 7f, LAMP to 3.2f)) c[role] = until(c[role], WHITE) { contrast(it, paper) >= least }
    // On a grey page the light of the lamp has to be lighter than it, too, or it would be a stain.
    c[GLOW] = until(c[GLOW], c[LAMP]) { contrast(it, WHITE) * 1.4f < contrast(paper, WHITE) }
    // Chapters nobody has read lie on the page itself. On a grey one they have to be lighter than it, both of their tones.
    val act = own.act.toArgb()
    for ((tone, least) in listOf(1.36f, 1.17f).withIndex()) {
        fun seen(colour: Int) = contrast(colour, WHITE) < contrast(paper, WHITE) && contrast(colour, paper) >= least
        val from = c[REST + tone]
        c[REST + tone] = until(from, act, ::seen).let { if (seen(it)) it else until(act, own.quiet.toArgb(), ::seen) }
    }
    return c
}

/** From one colour as far to the other as it takes, in the same steps as in [Night]. */
private fun until(from: Int, to: Int, enough: (Int) -> Boolean): Int {
    for (step in 0..20) mixed(from, to, step / 20f).let { if (enough(it)) return it }
    return to
}

/** All colours of a light in the order in which it keeps them, see [Night]. Those without a role are black, nobody asks for them. */
internal fun tonesOf(c: Night): IntArray {
    val unused = Color.Black
    return listOf(
        c.room, c.floor, c.shelf, c.well, c.text, c.quiet, c.beam, c.core, c.title, c.soft, c.lamp, c.ink, c.rim, unused, c.name, unused, c.tag, c.act, c.page, c.print, c.hush,
        unused, unused, c.open, c.clothTop(0), c.clothFoot(0), c.clothTop(1), c.clothFoot(1), c.clothLit(0), c.clothLit(1), c.bar(0), c.bar(1), c.bar(2),
        c.skyTop, c.skyLow, c.glow, c.moonTop, c.moonLow, c.landTop, c.landLow, c.line, c.readFirst, c.readLast, c.left, c.rest(0), c.rest(1), c.underRead, c.underRest,
        c.onRead, c.onRest, c.onUnder, c.wrong,
    ).map(Color::toArgb).toIntArray()
}

private const val OPAQUE = 0xFF000000.toInt()
private const val WHITE = 0xFFFFFFFF.toInt()
private const val ROOM = 0
private const val FLOOR = 1
private const val SHELF = 2
private const val WELL = 3
private const val TEXT = 4
private const val QUIET = 5
private const val TITLE = 8
private const val LAMP = 10
private const val PAGE = 18
private const val PRINT = 19
private const val SKY_TOP = 33
private const val SKY_LOW = 34
private const val GLOW = 35
private const val LAND_TOP = 38
private const val LAND_LOW = 39
private const val READ_FIRST = 41
private const val LEFT = 43
private const val REST = 44
