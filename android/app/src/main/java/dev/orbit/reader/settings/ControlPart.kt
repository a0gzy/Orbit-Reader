package dev.orbit.reader.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t

/** How a book is operated: what a finger does on the page, how pages turn, which buttons lie under it. */
@Composable
internal fun ControlPart(settings: Settings, sample: Sample?, screen: DpSize) = BoxWithConstraints(Modifier.fillMaxWidth()) {
    val roomy = maxWidth >= 620.dp
    Column(verticalArrangement = Arrangement.spacedBy(if (roomy) 22.dp else 26.dp)) {
        TouchControls(settings, sample, screen)
        BarControls(settings)
        ScreenControls(settings, roomy)
    }
}

/**
 * The picture of the screen, and beside it how its pages turn: it shows at once what was chosen. On a phone their speed needs the whole width under
 * both, and where even the words have no room beside the picture, they stand there, too.
 */
@Composable
internal fun TouchControls(settings: Settings, sample: Sample?, screen: DpSize) = BoxWithConstraints(Modifier.fillMaxWidth()) {
    val all = maxWidth
    val upright = screen.height > screen.width
    val roomy = all >= 620.dp
    val turner = remember { Turner() }
    val letters = LocalDensity.current.fontScale
    val picture = if (!upright) (if (roomy) all * 0.53f else all) else if (roomy) 230.dp else (all * 0.5f).coerceAtMost(230.dp)
    // Leave room for the label beside the lamp.
    val fits = (all - picture - 18.dp).value >= 38f + 92f * letters
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        if (!roomy) ModeControl(settings, turner)
        if (upright || roomy) Row(horizontalArrangement = Arrangement.spacedBy(if (roomy) 32.dp else 18.dp), verticalAlignment = Alignment.CenterVertically) {
            ScreenPicture(settings, sample, screen, turner, picture)
            Column(Modifier.weight(1f)) {
                if (roomy) ModeControl(settings, turner, Modifier.padding(bottom = 12.dp))
                val ways = fits && !settings.scrollMode
                Opening(ways) { TurnWays(settings, turner, if (roomy && (all - picture - 32.dp).value >= 2 * (38f + 92f * letters)) 2 else 1) }
                Opening(!ways) { Hint(t("app.settings.tap.hint")) }
                if (roomy) TurnSpeed(settings, turner)
            }
        } else {
            ScreenPicture(settings, sample, screen, turner, picture)
            TurnWays(settings, turner)
        }
        if (!roomy) {
            if (upright && !fits) TurnWays(settings, turner)
            TurnSpeed(settings, turner)
        }
    }
}

/** Which way up the screen stays, and whether a newer place is asked about. */
@Composable
internal fun ScreenControls(settings: Settings, two: Boolean) = BoxWithConstraints(Modifier.fillMaxWidth()) {
    val lock: @Composable () -> Unit = { Named(t("app.settings.screen")) { Pick(ScreenLock.entries.map { it to lockTold(it) }, settings.screenLock) { settings.screenLock = it } } }
    val ask: @Composable () -> Unit = { Toggle(t("app.settings.ask"), settings.askPosition, hint = t("app.settings.ask.hint")) { settings.askPosition = it } }
    // Both on one line, the choice as wide as it is: two equal halves would leave it too little.
    val measurer = rememberTextMeasurer(4)
    val density = LocalDensity.current
    val choice = remember(density, measurer) {
        val words = ScreenLock.entries.map(::lockTold) + t("app.settings.screen")
        with(density) { words.sumOf { measurer.measure(it, sayLetters(15.5f), softWrap = false).size.width }.toDp() } + 84.dp
    }
    if (two && (maxWidth - choice - 36.dp).value >= 300f * density.fontScale) Row(horizontalArrangement = Arrangement.spacedBy(36.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.width(choice), verticalAlignment = Alignment.CenterVertically) {
            Words(t("app.settings.screen"), sayLetters(16f), maxLines = 1, softWrap = false)
            Spacer(Modifier.width(14.dp))
            Pick(ScreenLock.entries.map { it to lockTold(it) }, settings.screenLock, Modifier.weight(1f)) { settings.screenLock = it }
        }
        Box(Modifier.weight(1f)) { ask() }
    } else Beside(two, lock, ask)
}

/** Pages, or one long page that is scrolled. */
@Composable
internal fun ModeControl(settings: Settings, turner: Turner, modifier: Modifier = Modifier) =
    Pick(listOf(false to t("app.settings.mode.pages"), true to t("app.settings.mode.scroll")), settings.scrollMode, modifier) {
        settings.scrollMode = it
        turner.turn()
    }

/** How a page turns, `across` of them side by side. */
@Composable
private fun TurnWays(settings: Settings, turner: Turner, across: Int = 1) {
    // On e-ink nothing moves, whatever was chosen here for other screens.
    if (settings.eink && !settings.scrollMode) return Hint(t("app.settings.turn.eink"))
    Opening(!settings.scrollMode) {
        Column(Modifier.padding(bottom = if (across > 1) 10.dp else 0.dp)) {
            val ways = listOf(TurnStyle.Curl, TurnStyle.Slide, TurnStyle.Cover, TurnStyle.Lift, TurnStyle.Fade, TurnStyle.None)
            for (row in ways.chunked(across)) Row {
                for (style in row) Radio(turnTold(style), settings.turnStyle == style, Modifier.weight(1f)) {
                    settings.turnStyle = style
                    turner.turn()
                }
            }
        }
    }
}

/** How fast it turns; the picture shows it once the finger is lifted. */
@Composable
private fun TurnSpeed(settings: Settings, turner: Turner) = Opening(!settings.scrollMode && !settings.eink && settings.turnStyle != TurnStyle.None) {
    val speed = settings.turnSpeed
    Slide(t("app.settings.turn.speed"), percentTold(speed), speed, SPEED, holds = { if (!it) turner.turn() }) { settings.turnSpeed = it }
}

private val SPEED = Steps(0.4f, 2.5f, 0.1f, 1f)

/** One of a few things that stand under each other: the chosen one has the lamp before it. */
@Composable
internal fun Radio(words: String, on: Boolean, modifier: Modifier = Modifier, choose: () -> Unit) {
    val look = LocalLook.current
    Row(
        modifier.clip(RoundedCornerShape(12.dp)).clickable(role = Role.RadioButton, onClick = choose).semantics { selected = on }.heightIn(min = 44.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        LampDot(on)
        Words(words, sayLetters(16f), maxLines = 1) { if (on) text else quiet }
    }
}

/** The buttons under a page as they will lie there; a press opens them to be changed. */
@Composable
internal fun BarControls(settings: Settings) {
    var editing by remember { mutableStateOf(false) }
    Column {
        Words(t("app.settings.bar"), sayLetters(16f), Modifier.padding(bottom = 8.dp))
        BarPicture(settings.toolbar) { editing = true }
    }
    if (editing) ToolbarEditor(settings) { editing = false }
}

/** The bar as it lies under a page: signs with small words, and only signs where one of the words would not fit. */
@Composable
internal fun BarPicture(buttons: List<ToolButton>, modifier: Modifier = Modifier, change: (() -> Unit)? = null) {
    val shape = RoundedCornerShape(30.dp)
    // Small words of a picture: they grow with the letters of the system only as far as there is room.
    val letters = with(LocalDensity.current) { (11.5f.dp * fontScale.coerceAtMost(1.08f)).toSp().value }
    val measurer = rememberTextMeasurer(16)
    val density = LocalDensity.current
    // Two words side by side need so much: a long one may stand between short ones.
    val needed = remember(buttons, letters, density, measurer) {
        val wide = buttons.map { measurer.measure(shortOf(it), sayLetters(letters), softWrap = false).size.width }
        with(density) { (wide.zipWithNext { a, b -> (a + b) / 2 }.maxOrNull() ?: 0).toDp() }
    }
    BoxWithConstraints(
        modifier
            .fillMaxWidth()
            .height(60.dp)
            .ground(shape, edge = true) { shelf }
            .clip(shape)
            .then(if (change == null) Modifier else Modifier.clickable(onClickLabel = t("app.settings.bar.change.spoken"), role = Role.Button, onClick = change))
            .clearAndSetSemantics { contentDescription = t("app.settings.bar.spoken", "names" to listed(buttons.map(::nameOf))) }
            .padding(start = 14.dp, end = if (change == null) 14.dp else 20.dp),
        contentAlignment = Alignment.CenterStart
    ) {
        val told = buttons.isNotEmpty() && (maxWidth - if (change == null) 0.dp else 26.dp) / buttons.size >= needed + 5.dp
        Row(verticalAlignment = Alignment.CenterVertically) {
            for (button in buttons) Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                Sign(signOf(button)) { text }
                // A long word reaches into the free room beside its short neighbours.
                if (told) Words(shortOf(button), sayLetters(letters), Modifier.wrapContentWidth(unbounded = true), maxLines = 1, softWrap = false, align = TextAlign.Center) { quiet }
            }
            if (buttons.isEmpty()) Words(t("app.settings.bar.none"), sayLetters(15f), Modifier.weight(1f).padding(start = 8.dp)) { quiet }
            if (change != null) {
                Spacer(Modifier.width(6.dp))
                Sign(Signs.PEN, size = 20.dp) { if (eink) text else lamp }
            }
        }
    }
}
