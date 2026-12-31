package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookCard
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.library.Bow
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.Out
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.ThemeTiles
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSmallCover
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.say.Language
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.rememberCover

/**
 * How the program looks: its light, day or night, the ground, and the mode for e-ink. `others`: more books wait below to give their light;
 * `shelf`: also how the books stand in the library; `speak`: also the language, and this says everything anew in the chosen one. `most`: higher than this
 * the part should not be, or the books that wait would sink behind the horizon.
 */
@Composable
internal fun LookPart(settings: Settings, opened: Opened, others: Boolean = false, shelf: Boolean = true, most: Dp = Dp.Infinity, speak: (() -> Unit)? = null) {
    val measurer = rememberTextMeasurer(2)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val roomy = maxWidth >= 560.dp
        val across = when {
            maxWidth.value >= 98f + 8 * 82f * LocalDensity.current.fontScale -> 8
            maxWidth.value >= 42f + 4 * 82f * LocalDensity.current.fontScale -> 4
            maxWidth.value >= 28f + 3 * 82f * LocalDensity.current.fontScale -> 3
            else -> 2
        }
        val shines = lightTold(settings.light, opened.lit(settings.skyBook)?.title, others && opened.books.size > 1)
        val tall = when {
            // In a low window the pictures are lower, too. Under them stand their names, the sentence and three rows of switches.
            roomy -> with(LocalDensity.current) {
                val sentence = measurer.measure(shines, sayLetters(14f, FontWeight.Medium), constraints = Constraints(maxWidth = maxWidth.roundToPx())).size.height.toDp()
                val rows = (8 + across - 1) / across
                ((most - sentence - 155.dp - 101.dp * fontScale) / rows / ((maxWidth - 14.dp * (across - 1)) / across)).coerceIn(1.05f, 1.44f)
            }
            maxWidth >= 420.dp -> 1.5f
            else -> 1.2f
        }
        Column {
            // On e-ink there are no lights to choose from.
            Opening(!settings.eink) {
                Column(Modifier.padding(bottom = 24.dp)) {
                    ThemeTiles(settings.look, LocalLook.current.goal.dark, tileBook(settings, opened), across, tall = tall) { settings.light = it }
                    // What nobody could guess: where these colours come from.
                    if (opened.known) Hint(shines, Modifier.padding(top = 14.dp))
                }
            }
            Beside(
                roomy,
                {
                    Pick(listOf(ThemeMode.Dark, ThemeMode.Light, ThemeMode.System).map { it to modeTold(it) }, settings.theme, sign = {
                        when (it) { ThemeMode.Dark -> Signs.MOON; ThemeMode.Light -> Signs.SUN; else -> null }
                    }) { settings.theme = it }
                },
                if (shelf) ({
                    Named(t("app.settings.shelf")) {
                        Pick(listOf(false to t("app.settings.shelf.spines"), true to t("app.settings.shelf.covers")), settings.shelfGrid, sign = { if (it) Signs.GRID else Signs.SHELF }) { settings.shelfGrid = it }
                    }
                }) else null,
                // By day there is no black ground: the switch waits in its place.
                if (!settings.eink) ({
                    Toggle(t("app.settings.black"), settings.blackGround, hint = t("app.settings.black.hint"), enabled = settings.theme != ThemeMode.Light) { settings.blackGround = it }
                }) else null,
                { Toggle(t("app.settings.eink"), settings.eink, hint = t("app.settings.eink.hint")) { settings.eink = it } },
                if (speak != null) ({ LanguageRow(settings, speak) }) else null,
                air = 14.dp,
            )
        }
    }
}

/** In which language the app speaks. A press opens all that there are, each under its own name: whoever cannot read the others finds his. */
@Composable
private fun LanguageRow(settings: Settings, speak: () -> Unit) {
    var place by remember { mutableStateOf(Rect.Zero) }
    var open by remember { mutableStateOf(false) }
    val now = Language.by(settings.language)
    val system = t("app.settings.language.system")
    Row(
        Modifier
            .fillMaxWidth()
            .onGloballyPositioned { place = it.boundsInWindow() }
            .clip(RoundedCornerShape(14.dp))
            .clickable(role = Role.DropdownList, onClickLabel = t("app.settings.choose.spoken")) { open = true }
            .heightIn(min = 56.dp)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Sign(Signs.GLOBE)
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Words(t("app.settings.language"), sayLetters(16f))
            Words(now?.title ?: system, sayLetters(14f, FontWeight.Medium), Modifier.padding(top = 1.dp)) { quiet }
        }
        Sign(Signs.DOWN, Modifier.padding(start = 10.dp), size = 20.dp)
    }
    if (open) Menu(place, { open = false }, (listOf(null) + Language.entries.filter { it.offered }).map { one ->
        Line(one?.title ?: system, on = one == now) {
            if (one != now) {
                settings.language = one?.code.orEmpty()
                speak()
            }
        }
    })
}

// ---- The books that wait behind the horizon. A press on one of them, and it gives its light to the whole program.

private const val WIDE = 44f
private const val HIGH = WIDE * 1.5f
private const val APART = 14f

/** So deep a cover stands behind the edge of the ground, and so much higher is the one that has the light. */
private const val SUNK = 11f
private const val LIFTED = 13f

/** What they need over the horizon: the covers, and over them the lamp of the one that shines. */
internal const val WAITING = HIGH - SUNK + LIFTED + 20f

/** So many of them, and always the one whose light is on: its place in the row stays when another one is pressed. */
internal fun <T> waiting(all: List<T>, lit: T?, most: Int): List<T> = when {
    all.size <= most -> all
    lit == null || all.indexOf(lit) < most -> all.take(most)
    else -> all.take(most - 1) + lit
}

/**
 * The books on the horizon. The foot of this place is the lowest point of the edge of the ground (`bow`), the first book stands at `from` there and
 * `side` from the left here. `shines`: the light comes from a book, otherwise they have all gone down.
 */
@Composable
internal fun Waiting(books: List<BookCard>, lit: String?, bow: Bow, from: Dp, side: Dp, wide: Dp, shines: Boolean, lift: (String) -> Unit) {
    val most = ((wide.value + APART) / (WIDE + APART)).toInt().coerceIn(1, 11)
    val shown = remember(books, lit, most) { waiting(books, books.firstOrNull { it.id == lit }, most) }
    Box(Modifier.fillMaxWidth().padding(start = side).height((WAITING + bow.rise).dp)) {
        // A single book has nobody to change places with.
        if (shown.size > 1) shown.forEachIndexed { at, book ->
            key(book.id) {
                val x = at * (WIDE + APART)
                WaitingBook(book, book.id == lit, at, x, WAITING + bow.rise - (bow.low - bow.y(from.value + x + WIDE / 2)) + SUNK - HIGH, shines) { lift(book.id) }
            }
        }
    }
}

/** `top` is where its cover begins while it waits. */
@Composable
private fun WaitingBook(book: BookCard, lit: Boolean, at: Int, x: Float, top: Float, shines: Boolean, lift: () -> Unit) {
    val look = LocalLook.current
    val own = LocalTints.current.of(book.id).night
    val cover = rememberCover(book.coverPath, WIDE.dp)
    val there = remember { Animatable(if (look.still) 1f else 0f) }
    LaunchedEffect(shines) { (if (shines) 1f else 0f).let { if (look.still) there.snapTo(it) else there.animateTo(it, tween(520, at * 40, Out)) } }
    val up = remember { Animatable(if (lit) 1f else 0f) }
    LaunchedEffect(lit) { (if (lit) 1f else 0f).let { if (look.still) up.snapTo(it) else up.animateTo(it, turning()) } }
    Spacer(
        Modifier
            .offset { IntOffset((x - APART / 2).dp.roundToPx(), (top - LIFTED * up.value + (1f - there.value) * (HIGH + 40f)).dp.roundToPx()) }
            .size((WIDE + APART).dp, HIGH.dp)
            .clickable(remember { MutableInteractionSource() }, null, enabled = shines, role = Role.RadioButton, onClickLabel = t("app.settings.light.take.spoken"), onClick = lift)
            .semantics { contentDescription = t("app.settings.light.of.spoken", "title" to book.title); selected = lit }
            .drawBehind {
                val c = look.now
                val from = Offset((APART / 2).dp.toPx(), 0f)
                drawSmallCover(from, WIDE.dp.toPx(), c, own, cover.picture, 1.dp.toPx())
                // Those that wait stand in the half-dark.
                if (c.dark) drawRect(c.room.copy(alpha = 0.34f * (1f - up.value)), from, Size(WIDE.dp.toPx(), HIGH.dp.toPx()))
                if (up.value > 0f) {
                    val lamp = Offset(size.width / 2, -between(2f, 11f, up.value).dp.toPx())
                    drawCircle(c.lamp.copy(alpha = 0.2f * up.value), 7.dp.toPx(), lamp)
                    drawCircle(c.lamp.copy(alpha = up.value), 3.2.dp.toPx(), lamp)
                }
            }
    )
}
