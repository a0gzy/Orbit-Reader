package dev.orbit.reader.reader

import android.app.Activity
import android.view.WindowManager
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.settings.brightnessText
import dev.orbit.reader.ui.BookmarkGlyph
import dev.orbit.reader.ui.DayNightGlyph
import dev.orbit.reader.ui.ListGlyph
import dev.orbit.reader.ui.PictureGlyph
import dev.orbit.reader.ui.SearchGlyph
import kotlin.math.abs

/**
 * Brightness by a finger moving up or down along the left edge, as in
 * Moon+. The gesture is taken before the page sees it, so the page neither
 * turns nor scrolls; anything else passes through untouched.
 */
fun Modifier.brightnessEdge(
    enabled: () -> Boolean,
    current: () -> Float,
    change: (Float) -> Unit,
    finished: () -> Unit,
): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val edge = (size.width * 0.1f).coerceIn(36.dp.toPx(), 120.dp.toPx())
        if (!enabled() || down.position.x > edge) return@awaitEachGesture
        var active = false
        var start = 0f
        while (true) {
            val change1 = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
            if (!change1.pressed) {
                if (active) change1.consume()
                break
            }
            val moved = change1.position - down.position
            if (!active && moved.getDistance() > viewConfiguration.touchSlop) {
                if (abs(moved.y) < abs(moved.x) * 1.2f) return@awaitEachGesture
                active = true
                start = current()
            }
            if (active) {
                change1.consume()
                // The whole range over two thirds of the height; up is brighter.
                val span = 1f - Settings.MIN_BRIGHTNESS
                val value = start - moved.y / (size.height * 0.66f) * span
                change(value.coerceIn(Settings.MIN_BRIGHTNESS, 1f))
            }
        }
        if (active) finished()
    }
}

/** Puts the own brightness on the window while the reader is open. */
@Composable
fun WindowBrightness(activity: Activity?, own: Boolean, value: Float) {
    DisposableEffect(activity, own, value) {
        val window = activity?.window
        if (window != null) {
            val attributes = window.attributes
            attributes.screenBrightness = if (own) value.coerceIn(0.01f, 1f)
            else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
            window.attributes = attributes
        }
        onDispose {
            val left = activity?.window ?: return@onDispose
            val attributes = left.attributes
            attributes.screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
            left.attributes = attributes
        }
    }
}

/**
 * Layers over the whole reader that let touches through: darkening below
 * the lowest brightness, and the warm light without blue.
 */
@Composable
fun ScreenFilters(settings: Settings) {
    if (settings.brightnessOwn && settings.brightness < 0f) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = (-settings.brightness * 0.9f).coerceIn(0f, 0.6f)))
        )
    }
    if (settings.nightFilter) {
        // Amber takes the blue out; a little dimming keeps whites from glaring.
        val strength = settings.warmth
        Box(
            Modifier
                .fillMaxSize()
                .background(Color(0xFFFF8A00).copy(alpha = 0.12f + 0.33f * strength))
        )
        Box(
            Modifier
                .fillMaxSize()
                .background(Color(0xFF3A1A00).copy(alpha = 0.12f * strength))
        )
    }
}

/** The brightness while it is being changed, in the middle of the left side. */
@Composable
fun BrightnessBadge(value: Float, modifier: Modifier = Modifier) {
    Surface(
        modifier,
        shape = RoundedCornerShape(14.dp),
        color = Color.Black.copy(alpha = 0.72f),
    ) {
        Column(Modifier.padding(horizontal = 18.dp, vertical = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text("☀", color = Color.White, fontSize = 22.sp)
            Text("Яркость", color = Color.White.copy(alpha = 0.8f), fontSize = 12.sp)
            Text(brightnessText(value), color = Color.White, fontSize = 18.sp)
        }
    }
}

/** A short message over the page, such as "Позиция сохранена". */
@Composable
fun ReaderNotice(text: String, modifier: Modifier = Modifier) {
    Surface(
        modifier,
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.inverseSurface.copy(alpha = 0.92f),
        shadowElevation = 4.dp,
    ) {
        Text(
            text,
            Modifier.padding(horizontal = 18.dp, vertical = 9.dp),
            color = MaterialTheme.colorScheme.inverseOnSurface,
            style = MaterialTheme.typography.bodyMedium,
            maxLines = 2, overflow = TextOverflow.Ellipsis
        )
    }
}

/** Facts the toolbar needs to label its buttons. */
class ToolState(
    val auto: Boolean,
    val filter: Boolean,
    val eink: Boolean,
    val scroll: Boolean,
    val rotationLocked: Boolean,
    val syncing: Boolean,
)

/** The chosen buttons of the reading menu, and "⋯" that changes them, as in Moon+. */
@Composable
fun ReaderToolbar(
    buttons: List<ToolButton>,
    state: ToolState,
    ink: Color,
    press: (ToolButton) -> Unit,
    more: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceEvenly
    ) {
        for (button in buttons) {
            ToolItem(toolLabel(button, state), { press(button) }) { ToolIcon(button, state, ink) }
        }
        ToolItem("Ещё", more) { Text("⋯", color = ink, fontSize = 22.sp, lineHeight = 22.sp) }
    }
}

fun toolLabel(button: ToolButton, state: ToolState): String = when (button) {
    ToolButton.DayNight -> "Ночь"
    ToolButton.Auto -> if (state.auto) "Стоп" else "Авто"
    ToolButton.Look -> "Вид"
    ToolButton.Filter -> if (state.filter) "Свет: вкл" else "Тёплый свет"
    ToolButton.Eink -> if (state.eink) "E-ink: вкл" else "E-ink"
    ToolButton.Scroll -> if (state.scroll) "Страницы" else "Прокрутка"
    ToolButton.Rotation -> if (state.rotationLocked) "Повернуть" else "Закрепить"
    ToolButton.Sync -> if (state.syncing) "Синхр…" else "Синхр."
    else -> button.label
}

@Composable
fun ToolIcon(button: ToolButton, state: ToolState, ink: Color) {
    @Composable
    fun symbol(text: String, size: Int = 18) = Text(text, color = ink, fontSize = size.sp, lineHeight = size.sp)
    when (button) {
        ToolButton.DayNight -> DayNightGlyph(ink)
        ToolButton.Chapters -> ListGlyph(ink)
        ToolButton.Bookmarks -> BookmarkGlyph(ink, filled = false)
        ToolButton.Search -> SearchGlyph(ink)
        ToolButton.Pictures -> PictureGlyph(ink)
        ToolButton.Auto -> symbol(if (state.auto) "■" else "▶")
        ToolButton.Look -> symbol("Aa")
        ToolButton.Themes -> symbol("◐", 20)
        ToolButton.Control -> symbol("☰", 20)
        ToolButton.Filter -> symbol("☼", 22)
        ToolButton.Eink -> symbol("E")
        ToolButton.Scroll -> symbol("⇅", 20)
        ToolButton.Rotation -> symbol(if (state.rotationLocked) "⊙" else "⟳", 20)
        ToolButton.Sync -> symbol("⇄", 20)
    }
}

@Composable
private fun RowScope.ToolItem(label: String, onClick: () -> Unit, icon: @Composable () -> Unit) {
    // Equal shares of the width: seven buttons fit a phone in portrait.
    Column(
        Modifier
            .weight(1f)
            .clickable(onClick = onClick)
            .padding(horizontal = 2.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(Modifier.height(26.dp), contentAlignment = Alignment.Center) { icon() }
        Text(
            label, style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp, letterSpacing = 0.sp),
            color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

/** The brightness the system has now, from 0 to 1, as the start of the own one. */
fun systemBrightness(activity: Activity?): Float {
    val resolver = activity?.contentResolver ?: return 0.5f
    return try {
        android.provider.Settings.System.getInt(resolver, android.provider.Settings.System.SCREEN_BRIGHTNESS) / 255f
    } catch (_: Exception) {
        0.5f
    }.coerceIn(0f, 1f)
}

/** Longer names for the menu of three dots, where there is room. */
fun menuLabel(button: ToolButton, state: ToolState): String = when (button) {
    ToolButton.Auto -> if (state.auto) "Остановить автолистание" else "Автолистание"
    ToolButton.Filter -> if (state.filter) "Выключить тёплый свет" else "Тёплый свет (фильтр синего)"
    ToolButton.Eink -> if (state.eink) "Выключить режим e-ink" else "Режим электронной книги (e-ink)"
    ToolButton.Scroll -> if (state.scroll) "Листать страницами" else "Читать прокруткой"
    ToolButton.Rotation -> if (state.rotationLocked) "Разрешить поворот экрана" else "Закрепить поворот экрана"
    ToolButton.Sync -> "Синхронизировать с Dropbox"
    else -> button.label
}
