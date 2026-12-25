package dev.orbit.reader.reader

import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sheet
import dev.orbit.reader.say.t
import dev.orbit.reader.ui.lockLabel

// The bar that floats over the ground, with the buttons the reader chose himself.

/** Facts the buttons need for their signs and words. */
@Immutable
internal data class ToolState(
    /** Automatic reading runs, the light is warm, the program looks as on e-ink, the text is scrolled. */
    val auto: Boolean = false, val warm: Boolean = false, val eink: Boolean = false, val scroll: Boolean = false,
    /** The page is dark now. */
    val dark: Boolean = true, val lock: ScreenLock = ScreenLock.Free, val syncing: Boolean = false,
    /** How many bookmarks the book has, and how many places are found in it. */
    val marks: Int = 0, val found: Int = 0,
)

/** One or two short words under the sign or beside it. */
internal fun toolWord(button: ToolButton, state: ToolState): String = when (button) {
    ToolButton.DayNight -> if (state.dark) t("app.reader.tool.day.short") else t("app.reader.tool.night.short")
    ToolButton.Auto -> if (state.auto) t("app.reader.tool.auto.stop.short") else t("app.reader.tool.auto.short")
    ToolButton.Filter -> t("app.reader.tool.warm.short")
    ToolButton.Scroll -> if (state.scroll) t("app.reader.tool.scroll.pages.short") else t("app.reader.tool.scroll.short")
    ToolButton.Rotation -> if (state.lock == ScreenLock.Free) t("app.reader.tool.rotation.short") else t("app.reader.tool.rotation.held.short")
    ToolButton.Sync -> if (state.syncing) t("app.reader.tool.exchanging.short") else t("app.reader.tool.exchange")
    else -> button.label
}

/** All words a button may have in its turn. The bar keeps room for the longest, so that nothing in it moves away from under a finger. */
internal fun toolWords(button: ToolButton): List<String> = listOf(false, true).map { on ->
    toolWord(button, ToolState(auto = on, scroll = on, dark = !on, lock = if (on) ScreenLock.Portrait else ScreenLock.Free, syncing = on))
}.distinct()

/** What it is, where there is room to say it: in the menus and for those who hear the page. What can be on is named, and a tick tells that it is. */
internal fun toolSentence(button: ToolButton, state: ToolState): String = when (button) {
    ToolButton.DayNight -> if (state.dark) t("app.reader.menu.day") else t("app.reader.menu.night")
    ToolButton.Look -> t("app.reader.menu.text")
    ToolButton.Themes -> t("app.reader.menu.themes")
    ToolButton.Eink -> t("app.reader.menu.eink")
    ToolButton.Scroll -> t("app.reader.menu.scroll")
    ToolButton.Rotation -> if (state.lock == ScreenLock.Free) lockLabel(state.lock) else t("app.reader.menu.rotation.held")
    ToolButton.Sync -> if (state.syncing) t("app.reader.kept.exchanging") else t("app.cloud.now")
    else -> button.label
}

/** It is a switch: in the menus it has a tick while it is on, and those who hear the page are told whether it is. */
internal fun isSwitch(button: ToolButton): Boolean = when (button) {
    ToolButton.Auto, ToolButton.Filter, ToolButton.Eink, ToolButton.Scroll, ToolButton.Rotation -> true
    else -> false
}

/** Its sign. */
internal fun toolSign(button: ToolButton, state: ToolState): String = when (button) {
    ToolButton.DayNight -> if (state.dark) Signs.SUN else Signs.MOON
    ToolButton.Chapters -> Signs.LIST
    ToolButton.Bookmarks -> Signs.FLAG
    ToolButton.Search -> Signs.SEARCH
    ToolButton.Pictures -> Signs.PICTURE
    ToolButton.Auto -> if (state.auto) Signs.STOP else Signs.PLAY
    ToolButton.Look -> ReaderSigns.LETTERS
    ToolButton.Themes -> Signs.COLOURS
    ToolButton.Control -> Signs.TOUCH
    ToolButton.Filter -> Signs.WARM
    ToolButton.Eink -> Signs.PAPER
    ToolButton.Scroll -> if (state.scroll) Signs.BOOK else Signs.SCROLL
    ToolButton.Rotation -> if (state.lock == ScreenLock.Free) Signs.SCREEN else Signs.HELD
    ToolButton.Sync -> Signs.CLOUD
}

/** Something was switched on with this button: its sign is lit. */
internal fun isOn(button: ToolButton, state: ToolState): Boolean = when (button) {
    ToolButton.Auto -> state.auto
    ToolButton.Filter -> state.warm
    ToolButton.Eink -> state.eink
    ToolButton.Scroll -> state.scroll
    ToolButton.Rotation -> state.lock != ScreenLock.Free
    ToolButton.Sync -> state.syncing
    ToolButton.Search -> state.found > 0
    else -> false
}

/** The figure behind its word. */
private fun countOf(button: ToolButton, state: ToolState): Int = when (button) {
    ToolButton.Bookmarks -> state.marks
    ToolButton.Search -> state.found
    else -> 0
}

@Composable
private fun ToolSign(button: ToolButton, state: ToolState, size: Float, colour: Night.() -> Color) =
    Sign(toolSign(button, state), size = size.dp, filled = button == ToolButton.Auto, line = if (button == ToolButton.Auto) 1.2f else 2f, colour = colour)

/** Widths of the buttons in both forms, in dp. */
@Immutable
internal class BarSizes(val wide: List<Float>, private val words: List<Float>) {
    val wideBar: Float get() = wide.sum() + EDGE * 2
    val narrowBar: Float get() = narrow(Float.MAX_VALUE).sum() + EDGE * 2

    /** With small words under the signs. Each is as wide as a finger; where that is a little too much for all of them, they stand closer. */
    fun narrow(room: Float): List<Float> {
        val ways = listOf(TOUCHED, 45f, 42f).map { least -> words.map { maxOf(it, least) } }
        return ways.firstOrNull { it.sum() + EDGE * 2 <= room } ?: ways[0]
    }

    /** So wide is the bar in this frame. A little air between the buttons, but a bar of three does not become a long empty one; on a phone it goes from edge to edge. */
    fun across(frame: StripFrame): Float {
        val room = frame.barRight - frame.barLeft
        val widths = if (frame.form == BarForm.Wide) wide else narrow(room)
        return if (frame.form == BarForm.Narrow && !frame.beside) room else (widths.sum() + EDGE * 2 + widths.size * if (frame.form == BarForm.Wide) 14f else 6f).coerceAtMost(room)
    }
}

private const val TOUCHED = 48f

private const val EDGE = 8f
private val wideWord get() = sayLetters(15f)
private val narrowWord get() = sayLetters(11f, line = 14.5f)

private fun TextMeasurer.wide(text: String, style: TextStyle, density: Density): Float =
    with(density) { measure(text, style, softWrap = false, maxLines = 1).size.width.toDp().value }

/** So many figures may stand behind a word: a tenth bookmark must not push the other buttons aside. */
private fun roomOf(button: ToolButton?, state: ToolState): Int = when (button) {
    ToolButton.Bookmarks -> maxOf(2, "${state.marks}".length)
    ToolButton.Search -> if (state.found > 0) 3 else 0
    else -> 0
}

@Composable
internal fun rememberBarSizes(buttons: List<ToolButton>, state: ToolState): BarSizes {
    val measurer = rememberTextMeasurer(32)
    val density = LocalDensity.current
    val figures = buttons.map { roomOf(it, state) } + 0
    return remember(buttons, figures, density, measurer) {
        val words = buttons.map(::toolWords) + listOf(listOf(moreTold))
        BarSizes(
            words.mapIndexed { at, ways ->
                val count = if (figures[at] > 0) 6f + measurer.wide("8".repeat(figures[at]), figureLetters(19f), density) else 0f
                ways.maxOf { measurer.wide(it, wideWord, density) } + (if (buttons.getOrNull(at) == ToolButton.Auto) 6f + 36f + 8f + 12f else 12f + 21f + 8f + 12f) + count
            },
            words.map { ways -> ways.maxOf { measurer.wide(it, narrowWord, density) } + 7f },
        )
    }
}

/** The word of the last button, behind which the others are. */
private val moreTold get() = t("app.reader.tool.more.short")

/** The bar itself. `press` hears of a button, `more` of the last one: it tells where it stands, for the menu beside it. */
@Composable
internal fun StripBar(
    frame: StripFrame, buttons: List<ToolButton>, sizes: BarSizes, state: ToolState, press: (ToolButton) -> Unit, more: (Rect) -> Unit, modifier: Modifier = Modifier,
) {
    val wide = frame.form == BarForm.Wide
    val widths = if (wide) sizes.wide else sizes.narrow(frame.barRight - frame.barLeft)
    val needed = widths.sum() + EDGE * 2
    val across = sizes.across(frame)
    val shape = RoundedCornerShape((frame.barHigh / 2).dp)
    val eink = LocalLook.current.goal.eink
    Row(
        modifier.size(across.dp, frame.barHigh.dp).shadow(if (eink) 0.dp else 14.dp, shape).sheet(shape).padding(horizontal = EDGE.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        val spare = across - needed
        val scrolls = spare < 0f
        // What does not fit is reached by pushing the row, and goes softly under its ends; the last button always stays.
        val row = rememberScrollState()
        Row(
            (if (scrolls) Modifier.weight(1f).softSides(row).horizontalScroll(row) else Modifier).fillMaxHeight(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            buttons.forEachIndexed { at, button ->
                val width = widths[at] + if (scrolls) 0f else spare / widths.size
                val word = toolWord(button, state)
                val name = Modifier.semantics {
                    contentDescription = toolSentence(button, state)
                    if (isSwitch(button)) stateDescription = if (isOn(button, state)) t("app.reader.on.spoken") else t("app.reader.off.spoken")
                }
                if (wide) WideTool(word, width, name, { press(button) }, countOf(button, state), lamp = button == ToolButton.Auto) { colour ->
                    ToolSign(button, state, if (button == ToolButton.Auto) 19f else 21f) { if (button == ToolButton.Auto) ink else if (isOn(button, state)) lamp else colour() }
                } else NarrowTool(word, width, name, { press(button) }) { ToolSign(button, state, 22f) { if (isOn(button, state)) lamp else soft } }
            }
        }
        val at = remember { arrayOf(Rect.Zero) }
        val width = widths.last() + if (scrolls) 0f else spare / widths.size
        val place = Modifier.onGloballyPositioned { at[0] = it.boundsInWindow() }.semantics { contentDescription = t("app.reader.tool.more.spoken") }
        if (wide) WideTool(moreTold, width, place, { more(at[0]) }) { colour -> Sign(Signs.MORE, size = 21.dp, line = 2.6f) { colour() } }
        else NarrowTool(moreTold, width, place, { more(at[0]) }) { Sign(Signs.MORE, size = 22.dp, line = 2.6f) { soft } }
    }
}

@Composable
private fun Modifier.softSides(row: ScrollableState): Modifier {
    val look = LocalLook.current
    return drawWithContent {
        drawContent()
        val c = look.now
        if (c.eink) return@drawWithContent
        val wide = 26.dp.toPx()
        val clear = c.shelf.copy(alpha = 0f)
        // Inside of the edge of the bar: that goes on over them.
        val edge = 1.5f.dp.toPx()
        val high = size.height - 2 * edge
        if (row.canScrollBackward) drawRect(Brush.horizontalGradient(listOf(c.shelf, clear), 0f, wide), Offset(0f, edge), Size(wide, high))
        if (row.canScrollForward) drawRect(Brush.horizontalGradient(listOf(clear, c.shelf), size.width - wide, size.width), Offset(size.width - wide, edge), Size(wide, high))
    }
}

@Composable
private fun WideTool(
    word: String, width: Float, modifier: Modifier, press: () -> Unit, count: Int = 0, lamp: Boolean = false, sign: @Composable (Night.() -> Color) -> Unit,
) = Box(Modifier.width(width.dp).fillMaxHeight(), contentAlignment = Alignment.Center) {
    Row(
        Modifier.height(TOUCH).clip(RoundedCornerShape(24.dp)).clickable(role = Role.Button, onClick = press).then(modifier).padding(start = if (lamp) 6.dp else 12.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (lamp) Box(Modifier.size(36.dp).ground(CircleShape) { this.lamp }, contentAlignment = Alignment.Center) { sign { ink } } else sign { soft }
        Spacer(Modifier.width(8.dp))
        Words(word, wideWord, maxLines = 1, softWrap = false)
        if (count > 0) {
            Spacer(Modifier.width(6.dp))
            Words("$count", figureLetters(19f), maxLines = 1, softWrap = false) { quiet }
        }
    }
}

@Composable
private fun NarrowTool(word: String, width: Float, modifier: Modifier, press: () -> Unit, sign: @Composable () -> Unit) = Column(
    Modifier.width(width.dp).fillMaxHeight().clip(RoundedCornerShape(18.dp)).clickable(role = Role.Button, onClick = press).then(modifier),
    verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally
) {
    Box(Modifier.height(24.dp), contentAlignment = Alignment.Center) { sign() }
    Spacer(Modifier.height(2.dp))
    Words(word, narrowWord, maxLines = 1, softWrap = false) { hush }
}
