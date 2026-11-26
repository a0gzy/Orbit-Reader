package dev.orbit.reader.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// The palette of the Windows app: green accent on paper, ink for text.
val Green = Color(0xFF2F6652)
val Paper = Color(0xFFF8F7F2)
val Ink = Color(0xFF29312C)
val Muted = Color(0xFF646D65)
val Night = Color(0xFF1B1F1C)
val NightSurface = Color(0xFF242A26)
val NightInk = Color(0xFFE6E4DC)
val NightMuted = Color(0xFF9AA39B)
val GreenLight = Color(0xFF7FBFA5)

private val LightColors = lightColorScheme(
    primary = Green,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFD5E8DF),
    onPrimaryContainer = Color(0xFF12382B),
    secondary = Green,
    onSecondary = Color.White,
    background = Paper,
    onBackground = Ink,
    surface = Paper,
    onSurface = Ink,
    surfaceVariant = Color(0xFFECEAE2),
    onSurfaceVariant = Muted,
    surfaceContainer = Color(0xFFF1EFE8),
    surfaceContainerHigh = Color(0xFFECEAE2),
    surfaceContainerHighest = Color(0xFFE6E4DB),
    surfaceContainerLow = Color(0xFFF4F3EC),
    outline = Color(0xFFB9BDB4),
    outlineVariant = Color(0xFFDDDCD3),
)

private val DarkColors = darkColorScheme(
    primary = GreenLight,
    onPrimary = Color(0xFF0E2A20),
    primaryContainer = Green,
    onPrimaryContainer = Color(0xFFE2F1EA),
    secondary = GreenLight,
    onSecondary = Color(0xFF0E2A20),
    background = Night,
    onBackground = NightInk,
    surface = Night,
    onSurface = NightInk,
    surfaceVariant = NightSurface,
    onSurfaceVariant = NightMuted,
    surfaceContainer = NightSurface,
    surfaceContainerHigh = Color(0xFF2B322D),
    surfaceContainerHighest = Color(0xFF333B35),
    surfaceContainerLow = Color(0xFF202521),
    outline = Color(0xFF59625B),
    outlineVariant = Color(0xFF353C37),
)

@Composable
fun OrbitTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (dark) DarkColors else LightColors, content = content)
}
