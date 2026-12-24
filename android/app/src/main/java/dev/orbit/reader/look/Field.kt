package dev.orbit.reader.look

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp

/**
 * A field to type in: a hollow in the ground with its name above it. `sign` stands before the words, `after` behind them. `hint` is what
 * could be typed, `about` a quiet line below, `wrong` one that tells what is not right.
 */
@Composable
fun Field(
    value: String, change: (String) -> Unit, modifier: Modifier = Modifier, label: String? = null, hint: String = "", about: String? = null, wrong: String? = null, sign: String? = null,
    single: Boolean = true, letters: TextStyle = sayLetters(16.5f, FontWeight.Medium), round: Float = 14f, high: Float = 50f,
    options: KeyboardOptions = KeyboardOptions.Default, actions: KeyboardActions = KeyboardActions.Default, after: (@Composable RowScope.() -> Unit)? = null,
) {
    val look = LocalLook.current
    val goal = look.goal
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    Column(modifier) {
        if (label != null) Words(label, sayLetters(13.5f), Modifier.padding(start = 4.dp, bottom = 5.dp)) { quiet }
        CompositionLocalProvider(LocalTextSelectionColors provides TextSelectionColors(goal.lamp, goal.lamp.copy(alpha = 0.35f))) {
            BasicTextField(
                value, change, Modifier.fillMaxWidth().semantics { if (label != null) contentDescription = label },
                textStyle = letters.copy(color = goal.text), singleLine = single, cursorBrush = SolidColor(goal.lamp), interactionSource = source, keyboardOptions = options, keyboardActions = actions,
                decorationBox = { inner ->
                    Row(
                        Modifier
                            .heightIn(min = high.dp)
                            .ground(RoundedCornerShape(round.dp)) { if (eink) room else if (dark) floor else mix(floor, well, 0.35f) }
                            .drawBehind {
                                if (focused) drawRoundRect(look.now.lamp, style = Stroke(1.6.dp.toPx()), cornerRadius = CornerRadius(round.dp.toPx()))
                            }
                            .padding(start = 15.dp, end = if (after == null) 15.dp else 2.dp),
                        verticalAlignment = if (single) Alignment.CenterVertically else Alignment.Top
                    ) {
                        if (sign != null) {
                            Sign(sign, Modifier.align(Alignment.CenterVertically), size = 20.dp)
                            Spacer(Modifier.width(10.dp))
                        }
                        Box(Modifier.weight(1f).padding(vertical = if (single) 8.dp else 13.dp)) {
                            if (value.isEmpty() && hint.isNotEmpty()) Words(hint, letters, maxLines = if (single) 1 else 4) { quiet }
                            inner()
                        }
                        after?.invoke(this)
                    }
                },
            )
        }
        val line = wrong ?: about
        if (line != null) Words(line, sayLetters(13f, FontWeight.Medium), Modifier.padding(start = 4.dp, top = 5.dp)) { if (wrong != null) this.wrong else quiet }
    }
}

/**
 * The same field for words that not only the keyboard puts into it: whoever does it says where the cursor stands afterwards. With mere words the field
 * would keep the old place of it, in the middle of the new ones.
 */
@Composable
fun Field(
    value: TextFieldValue, change: (TextFieldValue) -> Unit, modifier: Modifier = Modifier, label: String? = null, hint: String = "", about: String? = null,
    letters: TextStyle = sayLetters(16.5f, FontWeight.Medium), round: Float = 14f, high: Float = 50f,
    options: KeyboardOptions = KeyboardOptions.Default, actions: KeyboardActions = KeyboardActions.Default,
) {
    val look = LocalLook.current
    val goal = look.goal
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    Column(modifier) {
        if (label != null) Words(label, sayLetters(13.5f), Modifier.padding(start = 4.dp, bottom = 5.dp)) { quiet }
        CompositionLocalProvider(LocalTextSelectionColors provides TextSelectionColors(goal.lamp, goal.lamp.copy(alpha = 0.35f))) {
            BasicTextField(
                value, change, Modifier.fillMaxWidth().semantics { if (label != null) contentDescription = label },
                textStyle = letters.copy(color = goal.text), singleLine = true, cursorBrush = SolidColor(goal.lamp), interactionSource = source, keyboardOptions = options, keyboardActions = actions,
                decorationBox = { inner ->
                    Box(
                        Modifier
                            .heightIn(min = high.dp)
                            .ground(RoundedCornerShape(round.dp)) { if (eink) room else if (dark) floor else mix(floor, well, 0.35f) }
                            .drawBehind { if (focused) drawRoundRect(look.now.lamp, style = Stroke(1.6.dp.toPx()), cornerRadius = CornerRadius(round.dp.toPx())) }
                            .padding(horizontal = 15.dp, vertical = 8.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        if (value.text.isEmpty() && hint.isNotEmpty()) Words(hint, letters, maxLines = 1) { quiet }
                        inner()
                    }
                },
            )
        }
        if (about != null) Words(about, sayLetters(13f, FontWeight.Medium), Modifier.padding(start = 4.dp, top = 5.dp)) { quiet }
    }
}
