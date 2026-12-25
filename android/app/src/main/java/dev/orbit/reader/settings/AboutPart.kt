package dev.orbit.reader.settings

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Updates
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.Weighty
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The program itself: its version, this device, and what it is made of. On a wide screen as on the PC: the sign at the left, the makers at the right. */
@Composable
internal fun AboutPart(library: OrbitLibrary, updates: Updates) {
    var fonts by remember { mutableStateOf(false) }
    var parts by remember { mutableStateOf(false) }
    // Not here at once: the shelf may be busy with a large book for a moment.
    val device by produceState("", library) { value = withContext(Dispatchers.IO) { runCatching { library.device() }.getOrDefault("") } }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val roomy = maxWidth >= 620.dp
        val sign = if (maxWidth >= 420.dp) 230.dp else 184.dp
        if (roomy) Row(horizontalArrangement = Arrangement.spacedBy(48.dp)) {
            Column(Modifier.weight(1f)) {
                BigOrbit(212.dp, Modifier.offset(x = (-8).dp))
                Words("Orbit Reader", titleLetters(36f), Modifier.padding(top = 6.dp), maxLines = 1) { title }
                Words(t("app.settings.about.version", "version" to updates.version), sayLetters(16f, FontWeight.Medium), Modifier.padding(top = 2.dp)) { soft }
                if (device.isNotEmpty()) Hint(t("app.settings.about.device", "device" to device), Modifier.padding(top = 18.dp))
            }
            Column(Modifier.weight(1f)) {
                Heading(t("app.settings.fonts"))
                Hint(t("app.settings.fonts.hint"), Modifier.padding(top = 3.dp, bottom = 12.dp))
                for ((name, letters, maker) in FACES) Row(Modifier.fillMaxWidth().padding(vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                    Words(name, letters, Modifier.weight(1f), maxLines = 1)
                    Words(maker, sayLetters(14f, FontWeight.Medium), maxLines = 1) { quiet }
                }
                SoftButton(t("app.settings.fonts.licence.button"), Modifier.padding(top = 12.dp)) { fonts = true }
                Spacer(Modifier.height(34.dp))
                Heading(t("app.settings.parts"))
                Hint(t("app.settings.parts.hint"), Modifier.padding(top = 3.dp, bottom = 14.dp))
                SoftButton(t("app.settings.parts.all.button")) { parts = true }
            }
        } else Column(horizontalAlignment = Alignment.CenterHorizontally) {
            BigOrbit(sign)
            Words("Orbit Reader", titleLetters(34f), Modifier.padding(top = 8.dp), align = TextAlign.Center, maxLines = 1) { title }
            Words(t("app.settings.version", "version" to updates.version), sayLetters(16f, FontWeight.Medium), Modifier.padding(top = 1.dp, bottom = 22.dp), align = TextAlign.Center) { soft }
            Doorway(t("app.settings.fonts"), t("app.settings.fonts.hint.short")) { fonts = true }
            Doorway(t("app.settings.parts"), t("app.settings.parts.hint")) { parts = true }
            if (device.isNotEmpty()) Hint(t("app.settings.about.device", "device" to device), Modifier.fillMaxWidth().padding(top = 12.dp))
        }
    }
    if (fonts) Reading(t("app.settings.fonts"), { fonts = false }) { Words(licence(), sayLetters(14f, FontWeight.Medium)) }
    if (parts) Reading(t("app.settings.parts"), { parts = false }) { Words(creditsTold(), sayLetters(15f, FontWeight.Medium)) }
}

/** The letters of the program, each name in its own, and who drew them. */
private val FACES = listOf(
    Triple("Spectral", titleLetters(21f), "Production Type"), Triple("Sofia Sans", sayLetters(18.5f), "Lettersoup"),
    Triple("Sofia Sans Extra Condensed", figureLetters(21f), "Lettersoup"),
)

@Composable
private fun Reading(title: String, close: () -> Unit, content: @Composable () -> Unit) = Drawer(title, close, wide = 560.dp) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(bottom = 28.dp)) { content() }
}

/** The licence lies beside the fonts in the resources of the app. */
@Composable
private fun licence(): String {
    val context = LocalContext.current
    return remember(context) {
        runCatching {
            val id = context.resources.getIdentifier("ofl", "raw", context.packageName)
            context.resources.openRawResource(id).use { it.readBytes().toString(Charsets.UTF_8) }.trim()
        }.getOrNull() ?: fontsTold()
    }
}

/** What is said about the fonts where nobody can read their licence. */
private fun fontsTold(): String = "Spectral, Copyright 2017 The Spectral Project Authors (https://github.com/productiontype/Spectral).\n\n" +
    "Sofia Sans, Copyright 2019 The Sofia Sans Project Authors (https://github.com/lettersoup/Sofia-Sans).\n\n" +
    t("app.settings.fonts.licence")

/** What the program is made of. */
private fun creditsTold(): String = listOf(
    t("app.settings.parts.screens", "names" to "Kotlin, Jetpack Compose, AndroidX, kotlinx.coroutines, JNA"),
    t("app.settings.parts.core", "names" to "serde, reqwest, rustls, sha2, zip, roxmltree, html2text, encoding_rs, UniFFI"),
    t("app.settings.parts.licences"), t("app.settings.parts.moon"),
).joinToString("\n\n")

/** The sign of the program, large, as a night of its own over a piece of ground; its planet goes round once when the page opens, and whenever somebody presses it. */
@Composable
private fun BigOrbit(size: Dp, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val way = remember { Animatable(1f) }
    var turns by remember { mutableIntStateOf(0) }
    LaunchedEffect(turns) {
        if (look.still) return@LaunchedEffect
        way.snapTo(0f)
        way.animateTo(1f, tween(1500, easing = Weighty))
    }
    Spacer(
        modifier.size(size)
            .clickable(remember { MutableInteractionSource() }, null, onClickLabel = t("app.settings.about.sign.turn.spoken")) { turns++ }
            .semantics { contentDescription = t("app.settings.about.sign.spoken") }
            .drawBehind {
                val c = look.now
                val dp = 1.dp.toPx()
                val r = this.size.minDimension / 2 - 26 * dp
                drawAura(c, center, r, 26 * dp, strength = 0.6f)
                drawMoon(c, center, r)
                drawCircle(c.faint(0.6f), r, style = Stroke(1.6f * dp))
                // The way behind it, never more than the third of a turn, as in the sign.
                val end = 0.36f + way.value
                val from = end - minOf(0.36f, end)
                if (!c.eink) drawRing(c.lamp.copy(alpha = 0.1f), center, r, from, end, 13 * dp)
                drawRing(c.lamp, center, r, from, end, 5 * dp)
                drawLampAt(onCircle(center, r, end), 0f, dp, c)
                if (!c.eink) drawCircle(c.title.copy(alpha = 0.14f), r * 0.46f)
                drawCircle(c.title, r * 0.27f)
            }
    )
}
