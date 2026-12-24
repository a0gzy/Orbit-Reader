package dev.orbit.reader.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.stats.NBSP

/** A sky without a book: its orbit waits, and in it the place of the first cover. The buttons are those of every sky, see [SkyButtons]. */
@Composable
internal fun SkyEmpty(frame: Frame, letters: SkyLetters, state: SkyState, add: () -> Unit, light: () -> Float) {
    val look = LocalLook.current
    val box = frame.words
    val cover = frame.cover
    val align = if (frame.centred) TextAlign.Center else TextAlign.Start
    Box(
        Modifier
            .absoluteOffset(cover.left.dp, cover.top.dp)
            .size(cover.width.dp, cover.height.dp)
            .graphicsLayer { alpha = light() }
            .drawBehind {
                val c = look.now
                val dashes = PathEffect.dashPathEffect(floatArrayOf(6f * density, 6f * density))
                drawRoundRect(c.title.copy(alpha = if (c.eink) 1f else 0.5f), cornerRadius = CornerRadius(5f * density), style = Stroke(1.3f * density, pathEffect = dashes))
            }
            .clickable(remember { MutableInteractionSource() }, null, enabled = !state.adding, role = Role.Button, onClick = add)
            .semantics { contentDescription = "Добавить книгу" },
        contentAlignment = Alignment.Center
    ) { Sign(Signs.PLUS, size = (cover.width * 0.3f).dp, line = 1.4f) { title } }
    Column(
        Modifier
            .absoluteOffset(box.left.dp, box.top.dp)
            .size(box.width.dp, (box.height - letters.button - letters.lift - letters.gaps[3]).dp)
            .graphicsLayer { alpha = light() },
        verticalArrangement = Arrangement.Bottom, horizontalAlignment = if (frame.centred) Alignment.CenterHorizontally else Alignment.Start,
    ) {
        val name = rememberNamed("Здесь пока нет${NBSP}книг", letters.wide, letters.names, ::nameLetters)
        Words(name.text, name.style, Modifier.width(letters.wide.dp).trimmed(name.extra).semantics { heading() }, align, name.lines) { title }
        Spacer(Modifier.height((letters.gaps[1] + 4f).dp))
        Words("Подойдут EPUB, FB2 и${NBSP}TXT, можно в${NBSP}архиве ZIP", sayLetters(letters.origin + 1f), Modifier.fillMaxWidth(), align, 2) { quiet }
    }
}
