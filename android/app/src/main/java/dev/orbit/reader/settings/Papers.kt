package dev.orbit.reader.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Texture
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.reader.Fonts
import dev.orbit.reader.say.t

// The colours of a page: small pages with two letters on them, the light ones first, then the dark ones, and the own theme with its sliders.

/** The papers, or the sliders of the own one. */
@Composable
internal fun PaperControls(settings: Settings) {
    var editing by rememberSaveable { mutableStateOf(false) }
    if (settings.eink) {
        Column {
            Hint(t("app.reader.paper.eink.hint"))
            PlainButton(t("app.reader.paper.eink.off.button"), Modifier.padding(top = 6.dp).offset(x = (-14).dp)) { settings.eink = false }
        }
        return
    }
    if (editing) {
        // The way back leads to the papers, as the arrow beside the heading does, and not out of the settings.
        BackHandler { editing = false }
        OwnPaper(settings) { editing = false }
        return
    }
    val rows = (listOf(ReaderTheme.App) + LIGHT_PAPERS).chunked(ACROSS) + (DARK_PAPERS + ReaderTheme.Custom).chunked(ACROSS)
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        for (row in rows) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            for (theme in row) PaperTile(settings, theme, Modifier.weight(1f)) {
                settings.readerTheme = theme
                if (theme == ReaderTheme.Custom) editing = true
            }
            repeat(ACROSS - row.size) { Spacer(Modifier.weight(1f)) }
        }
    }
}

/** So many papers in a row. */
private const val ACROSS = 5

/** Paper, letters and surface of a theme. That of the program has none of its own: it follows the light. */
private fun paperOf(settings: Settings, theme: ReaderTheme): Triple<Color, Color, Texture> =
    if (theme == ReaderTheme.Custom) Triple(Color(settings.customPaper), Color(settings.customInk), settings.customTexture) else Triple(Color(theme.paper), Color(theme.ink), theme.texture)

@Composable
private fun PaperTile(settings: Settings, theme: ReaderTheme, modifier: Modifier, choose: () -> Unit) {
    val look = LocalLook.current
    val chosen = settings.readerTheme == theme
    val ofBook = settings.light == LightChoice.Book
    val name = paperTold(theme, ofBook)
    val spoken = if (theme != ReaderTheme.App) t("app.reader.paper.spoken", "name" to name) else if (ofBook) t("app.reader.paper.book.spoken") else t("app.reader.paper.light.spoken")
    val (paper, ink, texture) = paperOf(settings, theme)
    val fill = rememberFill(texture, paper)
    val measurer = rememberTextMeasurer(2)
    val letters = remember(settings.font, measurer) { measurer.measure(t("app.reader.paper.letters"), TextStyle(fontFamily = FontFamily(Fonts.typeface(settings.font)), fontSize = 20.sp)) }
    val shape = RoundedCornerShape(12.dp)
    Column(
        modifier
            .clip(shape)
            .clickable(role = Role.RadioButton, onClick = choose)
            .clearAndSetSemantics { selected = chosen; contentDescription = spoken },
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Spacer(
            Modifier.fillMaxWidth().height(50.dp).framed(chosen, 12.dp).clip(shape).drawBehind {
                val c = look.now
                if (theme == ReaderTheme.App) drawRect(c.page) else drawIntoCanvas { it.nativeCanvas.drawRect(0f, 0f, size.width, size.height, fill) }
                drawText(letters, if (theme == ReaderTheme.App) c.print else ink, Offset((size.width - letters.size.width) / 2, (size.height - letters.size.height) / 2))
                // In a dark room a row of bright papers would outshine everything: those that are not chosen are turned down.
                if (c.dark && !theme.dark && !chosen && theme != ReaderTheme.App) drawRect(c.room.copy(alpha = 0.26f))
            }
        )
        Words(name, sayLetters(12.5f, FontWeight.Medium), Modifier.padding(top = 5.dp, bottom = 3.dp), align = TextAlign.Center, maxLines = 1) { if (chosen) text else quiet }
    }
}

/** Which colour of the own page the sliders move. */
private enum class Part { Paper, Ink }

/** The own theme: everything is seen on the page at once, so there is nothing to confirm. */
@Composable
private fun OwnPaper(settings: Settings, close: () -> Unit) {
    var part by remember { mutableStateOf(Part.Paper) }
    val colour = if (part == Part.Paper) settings.customPaper else settings.customInk
    fun choose(argb: Int) {
        if (part == Part.Paper) settings.customPaper = argb else settings.customInk = argb
    }
    // The place on the sliders: a grey colour has no hue, and the slider must not jump because of it.
    var place by remember(part) { mutableStateOf(Hsv.of(colour)) }
    if (place.argb != colour) place = place.towards(colour)
    fun move(to: Hsv) {
        place = to
        choose(to.argb)
    }
    val shown = Color(place.argb)
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            RoundButton(Signs.BACK, t("app.reader.own.close.spoken"), Modifier.offset(x = (-12).dp), action = close)
            Words(t("app.reader.own"), figureLetters(21f), Modifier.weight(1f).offset(x = (-8).dp).semantics { heading() })
            Pick(listOf(Part.Paper to t("app.reader.own.ground.short"), Part.Ink to t("app.reader.own.letters.short")), part) { part = it }
        }
        val hues: Rail = { l, r, y, _ -> rainbow(l, r, y, place) }
        val strong: Rail = { l, r, y, _ -> run(l, r, y, place.copy(strong = 0f), place.copy(strong = 1f)) }
        val light: Rail = { l, r, y, _ -> run(l, r, y, place.copy(light = 0f), place.copy(light = 1f)) }
        Slide(t("app.reader.own.hue"), "${place.hue.toInt()}°", place.hue, HUES, line = hues, grip = shown) { move(place.copy(hue = it)) }
        Slide(t("app.reader.own.saturation"), percentTold(place.strong), place.strong, SHARE, line = strong, grip = shown) { move(place.copy(strong = it)) }
        Slide(t("app.reader.own.lightness"), percentTold(place.light), place.light, SHARE, line = light, grip = shown) { move(place.copy(light = it)) }
        Column { for (row in READY.chunked(9)) Row { for (ready in row) Dot(ready, ready == colour, Modifier.weight(1f)) { choose(ready) } } }
        Named(t("app.reader.own.surface")) { Pick(Texture.entries.map { it to it.label }, settings.customTexture) { settings.customTexture = it } }
        // Hardly anybody types a colour, so it stands last.
        CodeOf(colour, ::choose)
    }
}

/** What lies under the grip of a slider in place of its line. */
private typealias Rail = DrawScope.(left: Float, right: Float, y: Float, c: Night) -> Unit

private val HUES = Steps(0f, 359f, 1f)
private val SHARE = Steps(0f, 1f, 0.01f)

/** All hues along the line of a slider, as strong and as light as the colour is now, but never so pale that nothing could be told apart. */
private fun DrawScope.rainbow(left: Float, right: Float, y: Float, now: Hsv) =
    line(left, right, y, (0..12).map { Color(Hsv(it * 30f, now.strong.coerceAtLeast(0.35f), now.light.coerceAtLeast(0.55f)).argb) })
private fun DrawScope.run(left: Float, right: Float, y: Float, from: Hsv, to: Hsv) = line(left, right, y, listOf(Color(from.argb), Color(to.argb)))
private fun DrawScope.line(left: Float, right: Float, y: Float, colours: List<Color>) {
    val brush = Brush.horizontalGradient(colours, left, right)
    drawLine(brush, Offset(left, y), Offset(right, y), 7.dp.toPx(), StrokeCap.Round)
}

@Composable
private fun CodeOf(colour: Int, choose: (Int) -> Unit) {
    var hex by remember(colour) { mutableStateOf(hexOf(colour)) }
    Field(hex, { typed ->
        val (digits, argb) = hexTyped(typed)
        hex = digits
        if (argb != null) choose(argb)
    }, Modifier.width(150.dp), label = t("app.reader.own.code"), options = KeyboardOptions(capitalization = KeyboardCapitalization.Characters), high = 46f)
}

/** A ready colour. */
@Composable
private fun Dot(argb: Int, chosen: Boolean, modifier: Modifier, choose: () -> Unit) {
    val look = LocalLook.current
    Spacer(
        modifier.height(44.dp).clip(CircleShape).clickable(role = Role.RadioButton, onClick = choose).semantics {
            contentDescription = t("app.reader.own.colour.spoken", "code" to hexOf(argb))
            selected = chosen
        }.drawBehind {
            val c = look.now
            drawCircle(Color(argb), 13.dp.toPx())
            drawCircle(c.faint(0.5f), 13.dp.toPx(), style = Stroke(1.dp.toPx()))
            if (chosen) drawCircle(if (c.eink) c.text else c.lamp, 17.dp.toPx(), style = Stroke(2.2.dp.toPx()))
        }
    )
}

private val READY = listOf(
    0xFFFFFFFF, 0xFFF4ECD8, 0xFFE5E2DD, 0xFFD9C7A3, 0xFFCFE3D0, 0xFFD6E4F0, 0xFF808080, 0xFF3A434A, 0xFF2A2A2A, 0xFF1B1F1C, 0xFF141B26, 0xFF000000,
    0xFFCCCCCC, 0xFFE8DCC0, 0xFFB8C9B8, 0xFF5C4630, 0xFF1A1A1A, 0xFF0F2A4A,
).map { it.toInt() }

/** Warm light and the brightness of its own a book may have. `inBook`: the page behind has that brightness already. */
@Composable
internal fun LightControls(settings: Settings, inBook: Boolean = false) {
    var held by remember { mutableStateOf(false) }
    if (!inBook) ShownBrightness(settings, held)
    Column {
        Toggle(ToolButton.Filter.label, settings.nightFilter, hint = t("app.reader.light.warm.hint")) { settings.nightFilter = it }
        Opening(settings.nightFilter) {
            val line: Rail = { l, r, y, c -> line(l, r, y, listOf(c.quiet, Color(0xFFFF9A2E))) }
            Slide(t("app.reader.light.warm.strength"), percentTold(settings.warmth), settings.warmth, WARMTH, Modifier.padding(top = 6.dp), line = line) { settings.warmth = it }
        }
        Spacer(Modifier.height(8.dp))
        Toggle(t("app.reader.light.own"), settings.brightnessOwn, hint = t("app.reader.light.own.hint")) { settings.brightnessOwn = it }
        Opening(settings.brightnessOwn) {
            val value = settings.brightness
            Slide(t("app.reader.light.brightness"), brightnessText(value), value, BRIGHTNESS, Modifier.padding(top = 6.dp), holds = { held = it }) { settings.brightness = it }
        }
    }
}

private val WARMTH = Steps(0.05f, 1f, 0.05f, 0.45f)
/** Below nothing the page is darkened further: the notch is where the screen itself is at its lowest. */
private val BRIGHTNESS = Steps(Settings.MIN_BRIGHTNESS, 1f, 0.05f, 0f)
