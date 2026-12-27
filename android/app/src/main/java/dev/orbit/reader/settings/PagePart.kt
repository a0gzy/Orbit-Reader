package dev.orbit.reader.settings

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.turning
import dev.orbit.reader.reader.Fonts
import dev.orbit.reader.say.t
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/** What can be set about a page, one group at a time under the living page. */
internal enum class PageGroup {
    Text, Margins, Papers, Light, Names;

    val label: String
        get() = when (this) {
            Text -> t("app.settings.page.tab.text")
            Margins -> t("app.settings.page.tab.margins")
            Papers -> t("app.settings.page.tab.colours")
            Light -> t("app.settings.page.tab.light")
            Names -> t("app.settings.page.tab.names")
        }
}

/**
 * The page while somebody reads. It stays in sight, whatever is changed: on a wide screen it hangs beside the controls as a whole sheet, as on the
 * PC, on a tablet held upright over them, and on a phone a piece of it reaches from edge to edge.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun PagePart(settings: Settings, opened: Opened, place: Place) {
    var group by rememberSaveable { mutableStateOf(PageGroup.Text) }
    val upright = place.room == Room.Phone
    // From edge to edge of a phone nobody sees its margins: there they are shown on the whole screen. A press on the page looks the other way
    // until the group changes.
    var turned by remember(group) { mutableStateOf(false) }
    var held by remember(group) { mutableStateOf<Margin?>(null) }
    val far = (upright && group == PageGroup.Margins) != turned
    // The margin between two pages is only there on a phone that lies: while it is changed the page lies down.
    val lies = if (upright && group == PageGroup.Margins && place.screen.height.value >= SPREAD) held == Margin.Middle else null
    val percent = opened.read?.percent
    val page: @Composable (Modifier, DpSize?) -> Unit = { modifier, sheet ->
        LivingPage(settings, opened.sample, place.screen, sheet, far, held, modifier, lies, percent) { turned = !turned }
    }
    val tabs: @Composable (Modifier) -> Unit = { modifier -> Tabs(PageGroup.entries.map { it to it.label }, group, modifier) { group = it } }
    val controls: @Composable (Modifier, Dp) -> Unit = { modifier, side ->
        // The margin lies inside of what scrolls: buttons may reach into it.
        val scroll = remember(group) { ScrollState(0) }
        val edges = Modifier.sinking(scroll, place.sunk.takeIf { place.land != null }, above = true)
        Column(modifier.then(edges).verticalScroll(scroll).padding(horizontal = side).padding(top = 14.dp, bottom = place.sunk + LAST_AIR)) {
            when (group) {
                PageGroup.Text -> TextControls(settings, side)
                PageGroup.Margins -> MarginControls(settings, place.screen) { held = it }
                PageGroup.Papers -> PaperControls(settings)
                PageGroup.Light -> LightControls(settings)
                PageGroup.Names -> NamesControls(rememberNames(settings, atOnce = true))
            }
        }
    }
    when {
        place.lying -> Row(Modifier.fillMaxSize().padding(horizontal = place.side)) {
            val gap = if (place.wide >= 900.dp) 30.dp else 26.dp
            val words = (place.inner * 0.42f).coerceIn(326.dp, 372.dp)
            Column(Modifier.width(words).fillMaxHeight().imePadding().padding(top = place.top)) {
                Head(SettingsPart.Page, words, Modifier.padding(bottom = 10.dp), about = t("app.settings.page.about.right"))
                tabs(Modifier)
                controls(Modifier.weight(1f), 0.dp)
            }
            Spacer(Modifier.width(gap))
            // Between the upper edge of the window and the horizon.
            val air = place.top + 16.dp
            val size = DpSize(place.inner - words - gap, place.high - air - place.sunk - 12.dp)
            page(Modifier.padding(top = air).height(size.height), size)
        }
        place.beside -> Column(Modifier.fillMaxSize().imePadding().padding(top = place.top)) {
            Head(SettingsPart.Page, place.inner, Modifier.padding(horizontal = place.side).padding(bottom = 18.dp))
            val high = if (WindowInsets.isImeVisible) 220.dp else place.high * 0.44f
            page(Modifier.padding(horizontal = place.side).height(high), DpSize(place.inner, high))
            tabs(Modifier.padding(horizontal = place.side).padding(top = 12.dp))
            controls(Modifier.weight(1f), place.side)
        }
        place.room == Room.Low -> Row(Modifier.fillMaxSize().padding(horizontal = place.side), horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            val size = DpSize((place.inner - 22.dp) * 0.48f, place.high - place.foot - 14.dp)
            page(Modifier.width(size.width).height(size.height), size)
            Column(Modifier.weight(1f).fillMaxHeight()) {
                tabs(Modifier)
                controls(Modifier.weight(1f), 0.dp)
            }
        }
        else -> Column(Modifier.fillMaxSize()) {
            // Beside a keyboard there is only a strip left for it.
            val high = if (WindowInsets.isImeVisible) 128.dp else pageHigh(group, place)
            val now by animateDpAsState(high, if (LocalLook.current.still) snap() else turning(), label = "page")
            // It reaches from edge to edge, as the page itself does: so its lines break where they will break in the book.
            page(Modifier.tall { now }, null)
            tabs(Modifier.padding(horizontal = place.side).padding(top = 6.dp))
            controls(Modifier.weight(1f), place.side)
        }
    }
}

/** How high the window of the living page is on a phone: margins need little room below and are seen on the whole screen, so there it grows. */
private fun pageHigh(group: PageGroup, place: Place): Dp = (place.high * when (group) {
    PageGroup.Margins -> 0.44f
    PageGroup.Light -> 0.36f
    PageGroup.Papers -> 0.30f
    else -> 0.28f
}).coerceIn(120.dp, 460.dp)

/** A height that is asked for while laying out: when it moves, nothing is composed anew. */
private fun Modifier.tall(high: () -> Dp): Modifier = layout { measurable, constraints ->
    val height = high().roundToPx()
    val placed = measurable.measure(constraints.copy(minHeight = height, maxHeight = height))
    layout(placed.width, height) { placed.place(0, 0) }
}

/** Letters and lines. */
@Composable
internal fun TextControls(settings: Settings, side: Dp) = Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
    Slide(t("app.settings.size"), "${settings.fontSize.roundToInt()}", settings.fontSize, SIZES) { settings.fontSize = it }
    FontCards(settings, side)
    Slide(t("app.settings.lines"), decimalTold(settings.lineSpacing), settings.lineSpacing, LINES) { settings.lineSpacing = it }
    val space = settings.paragraphSpacing
    Slide(t("app.settings.paragraphs"), if (space < 0.05f) t("app.settings.paragraphs.none") else decimalTold(space, 1), space, PARAGRAPHS) { settings.paragraphSpacing = it }
    Slide(t("app.settings.indent"), if (settings.indent < 0.1f) t("app.settings.indent.none") else decimalTold(settings.indent, 1), settings.indent, INDENTS) { settings.indent = it }
    Toggle(t("app.settings.justify"), settings.justify, hint = t("app.settings.justify.hint")) { settings.justify = it }
}

/**
 * Margins of the page and the two pages side by side; those are only spoken of where the `screen` could ever show them. `hold` tells which margin
 * somebody is just changing.
 */
@Composable
internal fun MarginControls(settings: Settings, screen: DpSize, hold: (Margin?) -> Unit = {}) {
    fun told(which: Margin): (Boolean) -> Unit = { hold(if (it) which else null) }
    val hear by rememberUpdatedState(hold)
    // A switch is not held: what it does is shown for a moment.
    var switched by remember { mutableIntStateOf(0) }
    LaunchedEffect(switched) {
        if (switched == 0) return@LaunchedEffect
        hear(Margin.Middle)
        delay(1700)
        hear(null)
    }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Slide(t("app.settings.margins.sides"), percentTold(settings.margins), settings.margins, SIDES, holds = told(Margin.Sides)) { settings.margins = it }
        Slide(t("app.settings.margins.edges"), percentTold(settings.topBottom), settings.topBottom, EDGES, holds = told(Margin.Edges)) { settings.topBottom = it }
        val hint = if (lineFits(settings.topBottom)) t("app.settings.line.hint") else t("app.settings.line.hint.no.room")
        Toggle(t("app.settings.line"), settings.bookLine, hint = hint) { settings.bookLine = it }
        Toggle(t("ui.show.speed"), settings.todaySpeed) { settings.todaySpeed = it }
        Toggle(t("ui.show.remaining"), settings.timeLeft) { settings.timeLeft = it }
        Toggle(t("ui.show.clock"), settings.pageClock) { settings.pageClock = it }
        Toggle(t("ui.show.battery"), settings.pageBattery) { settings.pageBattery = it }
        if (maxOf(screen.width, screen.height).value >= SPREAD) {
            val one = settings.scrollMode
            Toggle(t("app.settings.spread"), settings.spread, hint = if (one) t("app.settings.spread.hint.scroll") else t("app.settings.spread.hint")) {
                settings.spread = it
                switched++
            }
            Opening(settings.spread && !one) {
                Slide(t("app.settings.margins.middle"), percentTold(settings.gutter), settings.gutter, MIDDLE, holds = told(Margin.Middle)) { settings.gutter = it }
            }
        }
    }
}

private val SIZES = Steps(Settings.MIN_FONT, Settings.MAX_FONT, 1f, Settings.DEFAULT_FONT)
private val LINES = Steps(1.1f, 2.2f, 0.05f, 1.45f)
private val PARAGRAPHS = Steps(0f, 2.5f, 0.1f, 1f)
private val INDENTS = Steps(0f, 3f, 0.1f)
private val SIDES = Steps(0.3f, 2.5f, 0.05f, 1f)
private val EDGES = Steps(0.6f, 2.5f, 0.05f, 1f)
private val MIDDLE = Steps(0.2f, 3f, 0.05f, 1f)

/** Every font as two letters of itself, in one line that goes sideways; the last card brings one from a file. */
@Composable
private fun FontCards(settings: Settings, side: Dp) {
    val context = LocalContext.current
    val layers = LocalLayers.current
    var added by remember { mutableStateOf(Fonts.added(context)) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val key = Fonts.add(context, uri)
        if (key == null) layers.say(t("app.settings.font.file.wrong")) else {
            settings.font = key
            added = Fonts.added(context)
        }
    }
    val all = Fonts.builtIn + added
    val card: @Composable (String?, String, Modifier) -> Unit = { key, label, modifier ->
        FontCard(key, label, key != null && settings.font == key, modifier) { if (key == null) pick.launch(arrayOf("*/*")) else settings.font = key }
    }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        val scroll = rememberScrollState()
        val step = with(LocalDensity.current) { (CARD + 10.dp).roundToPx() }
        // The chosen one is in sight when the page opens.
        LaunchedEffect(Unit) { scroll.scrollTo((all.indexOfFirst { it.first == settings.font } - 1).coerceAtLeast(0) * step) }
        val ends = if (side > 0.dp || LocalLook.current.goal.eink) Modifier else Modifier.fading(scroll)
        Row(Modifier.outward(side).then(ends).horizontalScroll(scroll).padding(horizontal = side), Arrangement.spacedBy(10.dp)) {
            for ((key, label) in all) card(key, label, Modifier.width(CARD))
            card(null, t("app.settings.font.file.short"), Modifier.width(CARD))
        }
        val own = added.firstOrNull { it.first == settings.font }
        if (own != null) PlainButton(t("app.settings.font.remove.button", "name" to own.second), Modifier.offset(x = (-14).dp), sign = Signs.TRASH, colour = { quiet }) {
            Fonts.remove(own.first)
            settings.font = "serif"
            added = Fonts.added(context)
        }
    }
}

private val CARD = 84.dp

/** Where a line that goes sideways ends in the middle of the page and not at the edge of the screen, its last card goes into the dark: there is more. */
private fun Modifier.fading(scroll: ScrollState): Modifier = graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen).drawWithContent {
    drawContent()
    val wide = 34.dp.toPx()
    val left = (scroll.value / wide).coerceIn(0f, 1f)
    val right = ((scroll.maxValue - scroll.value) / wide).coerceIn(0f, 1f)
    if (left > 0f) drawRect(Brush.horizontalGradient(listOf(Color.Black.copy(alpha = 1f - left), Color.Black), 0f, wide), size = Size(wide, size.height), blendMode = BlendMode.DstIn)
    if (right > 0f) {
        val down = Brush.horizontalGradient(listOf(Color.Black, Color.Black.copy(alpha = 1f - right)), size.width - wide, size.width)
        drawRect(down, Offset(size.width - wide, 0f), Size(wide, size.height), blendMode = BlendMode.DstIn)
    }
}

@Composable
private fun FontCard(key: String?, label: String, chosen: Boolean, modifier: Modifier, choose: () -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier
            .heightIn(min = 78.dp)
            .framed(chosen)
            .clip(shape)
            .clickable(role = if (key == null) Role.Button else Role.RadioButton, onClick = choose)
            .clearAndSetSemantics { selected = chosen; contentDescription = if (key == null) t("app.settings.font.file.spoken") else t("app.settings.font.spoken", "name" to label) }
            .padding(horizontal = 4.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center
    ) {
        // Every font has lines of its own height: the names below still stand on one line.
        Box(Modifier.height(38.dp * LocalDensity.current.fontScale.coerceIn(1f, 1.5f)).wrapContentHeight(unbounded = true), contentAlignment = Alignment.Center) {
            if (key == null) Sign(Signs.PLUS, size = 24.dp) else {
                val family = remember(key) { FontFamily(Fonts.typeface(key)) }
                Words(t("app.settings.font.letters"), TextStyle(fontFamily = family, fontSize = 27.sp, lineHeight = 34.sp), maxLines = 1, softWrap = false)
            }
        }
        Words(fontTold(key, label), sayLetters(12.5f, FontWeight.Medium), align = TextAlign.Center, maxLines = 1) { if (chosen) text else quiet }
    }
}
