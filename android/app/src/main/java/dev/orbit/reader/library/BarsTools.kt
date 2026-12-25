package dev.orbit.reader.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box as Stacked
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.ShelfGroup
import dev.orbit.reader.core.ShelfSort
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.inClouds
import dev.orbit.reader.look.Choice
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.SoftButton
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.sentence
import dev.orbit.reader.say.t

// The line of tools at the foot: by what the books stand together, which of them are shown, in what order, as spines or as covers.

internal fun groupWords(group: ShelfGroup): String = when (group) {
    ShelfGroup.ALL -> t("ui.books.all")
    ShelfGroup.FAVORITES -> t("ui.group.favorites")
    ShelfGroup.SERIES -> t("ui.group.series")
    ShelfGroup.AUTHOR -> t("ui.group.authors")
    ShelfGroup.TAG -> t("ui.group.tags")
    ShelfGroup.RATING -> t("app.library.tools.ratings")
    ShelfGroup.FORMAT -> t("app.library.tools.format")
}

/** In the order in which they are used. */
private val GROUPS = listOf(ShelfGroup.ALL, ShelfGroup.SERIES, ShelfGroup.AUTHOR, ShelfGroup.TAG, ShelfGroup.FAVORITES, ShelfGroup.RATING, ShelfGroup.FORMAT)
/** The rarer ones go into a menu where there is little room. */
private val RARE = setOf(ShelfGroup.RATING, ShelfGroup.FORMAT)

internal fun sortWords(sort: ShelfSort): String = when (sort) {
    ShelfSort.RECENT -> t("ui.sort.recent")
    ShelfSort.TITLE -> t("ui.sort.title")
    ShelfSort.AUTHOR -> t("ui.sort.author")
    ShelfSort.ADDED -> t("ui.sort.added")
    ShelfSort.PROGRESS -> t("ui.sort.progress")
}

internal val KINDS = listOf(Settings.UNREAD, Settings.READING, Settings.FINISHED)

/** What the books of one of these [KINDS] are called. `inside`: after other words, "Избранное, не начатые". */
internal fun kindWords(kind: Int, inside: Boolean = false): String = when (kind) {
    0 -> if (inside) t("app.library.shelf.unread.in") else t("ui.states.unread")
    1 -> if (inside) t("app.library.shelf.reading.in") else t("ui.states.reading")
    else -> if (inside) t("app.library.shelf.finished.in") else t("ui.states.finished")
}

/** The filters: from all states the first press leaves one; further ones are added and taken away; without any there are all again. */
internal fun onlyThese(shown: List<Boolean>, which: Int): List<Boolean> {
    val now = if (shown.all { it }) shown.map { false } else shown
    val new = now.mapIndexed { index, on -> if (index == which) !on else on }
    return if (new.none { it }) new.map { true } else new
}

private fun press(settings: Settings, which: Int) {
    val shown = KINDS.map(settings::shows)
    onlyThese(shown, which).forEachIndexed { index, on -> if (on != shown[index]) settings.setShows(KINDS[index], on) }
}

private fun numberOf(kind: Int, counts: Counts): Int = when (kind) {
    0 -> counts.unread
    1 -> counts.reading
    else -> counts.finished
}

/** Whether any filter hides books. */
internal fun hidesBooks(settings: Settings, onlyCloud: Boolean): Boolean = onlyCloud || KINDS.any { !settings.shows(it) }

/** How the line is set, by the room it has. */
internal enum class ToolsPlan {
    /** Everything in words. */
    Whole,
    /** The states as signs with their numbers. */
    Signs,
    /** The rarer groups in a menu, too. */
    Few,
    /** And the order as a sign. */
    Least,
    /** The groups scroll beside the other tools. */
    Scrolls,
    /** One line that scrolls sideways; still stand only the button of the drawer, in which all of this is once more, and the one of the covers. */
    Line,
}

/** The richest way that fits; everything in dp. */
internal fun toolsPlan(room: Float, phone: Boolean, groups: Float, rare: Float, more: Float, cloud: Float, states: Float, signs: Float, order: Float): ToolsPlan {
    if (phone) return ToolsPlan.Line
    val fixed = cloud + TOUCH.value
    return when {
        groups + fixed + order + states <= room -> ToolsPlan.Whole
        groups + fixed + order + signs <= room -> ToolsPlan.Signs
        groups - rare + more + fixed + order + signs <= room -> ToolsPlan.Few
        groups - rare + more + fixed + TOUCH.value + signs <= room -> ToolsPlan.Least
        else -> ToolsPlan.Scrolls
    }
}

/** So long is the way on which the line of a phone fades at its ends. */
private const val LINE_FADE = 20f

/** Air at both sides of the words of a choice, see [Choice]. */
private const val CHOICE_PAD = 14f

/**
 * A line that scrolls has to look like one: its choices stand so far from each other that its end cuts through a word. `words` are their widths,
 * `first` is where the first one begins, `room` what is seen of the line; at its end it fades, so enough of that word has to stand before.
 */
internal fun lineGap(words: List<Float>, first: Float, room: Float): Float {
    // Rather half of a word that is seen well, or else its first letters.
    for (least in listOf(LINE_FADE, LINE_FADE / 2)) for (step in 0..44) {
        val gap = step / 2f
        var x = first
        for (word in words) {
            val from = x + CHOICE_PAD
            if (room in from + maxOf(word * 0.3f, least)..from + word - 4f) return gap
            x = from + word + CHOICE_PAD + gap
        }
    }
    return 0f
}

/** The tools of the shelf at the foot of the screen. `onlyCloud`: just the books that wait in the clouds are shown. */
@Composable
fun ToolsBar(
    frame: Frame, shelf: Shelf, settings: Settings, state: ShelfState, modifier: Modifier = Modifier, onlyCloud: Boolean = false, showCloud: (Boolean) -> Unit = {},
) {
    if (frame.tools.height <= 0f || shelf.bare || !shelf.known) return
    val counts = shelf.counts
    val letters = LocalDensity.current.fontScale
    val width = rememberSpinePens().let { pens -> { words: String -> pens.smallLetters.width(words) * 15f * letters } }
    val phone = frame.scene == Scene.Phone || frame.scene == Scene.Low
    val plan = remember(frame, letters, counts, settings.shelfSort) {
        fun choice(words: String, count: Int? = null, sign: Boolean = false): Float =
            width(words) + 28f + (if (sign) 25f else 0f) + if (count != null) 7f + "$count".length * 9.5f * letters else 0f
        fun all(of: Collection<ShelfGroup>) = of.map { choice(groupWords(it)) }.sum()
        fun states(words: Boolean) = KINDS.indices.map { choice(if (words) kindWords(it) else "", numberOf(it, counts), true) + if (words) 4f else 0f }.sum()
        toolsPlan(
            frame.tools.width, phone, groups = all(GROUPS), rare = all(RARE), more = 62f,
            cloud = if (counts.cloud > 0) choice(sentence(inClouds(counts.where)), counts.cloud, true) + 10f else 0f,
            states = states(words = true), signs = states(words = false), order = choice(sortWords(settings.shelfSort)) + 16f,
        )
    }
    fun group(new: ShelfGroup) {
        settings.shelfGroup = new
        // Whoever wants all books means those in both places.
        if (new == ShelfGroup.ALL) showCloud(false)
        state.toStart()
    }
    val line = plan == ToolsPlan.Line
    val scrolls = line || plan == ToolsPlan.Scrolls
    var opened by remember { mutableStateOf(false) }
    Row(modifier.offset(frame.tools.left.dp, frame.tools.top.dp).size(frame.tools.width.dp, frame.tools.height.dp), verticalAlignment = Alignment.CenterVertically) {
        val scroll = rememberScrollState()
        // The first word stands under the names of the groups, not its ground.
        val first = if (line) frame.shelf.left + marginOf(frame, true) - frame.tools.left - CHOICE_PAD else -CHOICE_PAD
        val few = plan == ToolsPlan.Few || plan == ToolsPlan.Least
        val gap = if (!line) 0f else remember(frame, letters) { lineGap(GROUPS.map { width(groupWords(it)) }, first, frame.tools.width - LINE_SIGNS) }
        Row(
            Modifier
                .weight(1f)
                .fillMaxHeight()
                .then(if (scrolls) Modifier.fadesAtEnds({ scroll.value.toFloat() }, { scroll.maxValue.toFloat() }).horizontalScroll(scroll) else Modifier),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (first > 0f) Spacer(Modifier.width(first.dp))
            // The chosen one is wholly in sight, also on a phone that shows only the first four.
            val chosen = remember { BringIntoViewRequester() }
            var size by remember { mutableStateOf(IntSize.Zero) }
            val soft = with(LocalDensity.current) { SOFT.toPx() }
            LaunchedEffect(settings.shelfGroup, plan) {
                withFrameNanos { }
                chosen.bringIntoView(Rect(-soft, 0f, size.width + soft, size.height.toFloat()))
            }
            for (one in GROUPS) if (!few || one !in RARE) {
                val on = settings.shelfGroup == one
                val spot = if (on) Modifier.bringIntoViewRequester(chosen).onSizeChanged { size = it } else Modifier
                Choice(groupWords(one), on, (if (first < 0f) Modifier.offset(first.dp) else Modifier).padding(end = gap.dp).then(spot), high = 38.dp) { group(one) }
            }
            if (few) RareGroups(settings.shelfGroup, Modifier.offset(first.dp), ::group)
            if (counts.cloud > 0 || onlyCloud) WaitingChoice(onlyCloud, counts, 38.dp, Modifier.padding(start = 6.dp), showCloud)
            if (line) {
                Spacer(Modifier.width(8.dp))
                States(settings, counts, state, words = true)
                Spacer(Modifier.width(26.dp))
            }
        }
        if (!line) States(settings, counts, state, words = plan == ToolsPlan.Whole)
        if (line) DrawerButton(hidesBooks(settings, onlyCloud), Modifier.padding(start = 2.dp), size = 44.dp) { opened = true }
        else OrderButton(settings, state, words = plan != ToolsPlan.Least)
        val grid = settings.shelfGrid
        val edge = if (line) Modifier.padding(end = 4.dp) else Modifier.offset(12.dp)
        RoundButton(if (grid) Signs.SHELF else Signs.GRID, if (grid) t("app.library.tools.spines") else t("app.library.tools.covers"), edge, signSize = 22.dp) { settings.shelfGrid = !grid }
    }
    if (opened) ToolsDrawer(shelf, settings, state, onlyCloud, showCloud) { opened = false }
}

private val SOFT = LINE_FADE.dp

/** Both buttons that stand still beside the line of a phone. */
private const val LINE_SIGNS = 2f + 44f + 48f + 4f

/** What is shown and how: lines that get shorter. */
private const val DRAWER_SIGN = "M4.5 7H19.5M7.5 12H16.5M10.5 17H13.5"

/** Opens the drawer with everything about the shelf. A lamp on it tells that some books are hidden now: nobody shall think that they are gone. */
@Composable
internal fun DrawerButton(hides: Boolean, modifier: Modifier = Modifier, size: Dp = TOUCH, action: () -> Unit) {
    val look = LocalLook.current
    val lamp = Modifier.drawWithContent {
        drawContent()
        if (hides) drawCircle(look.now.lamp, 3.6f.dp.toPx(), Offset(center.x + 10.dp.toPx(), center.y - 9.dp.toPx()))
    }
    RoundButton(DRAWER_SIGN, if (hides) t("app.library.shelf.hides.spoken") else t("app.library.shelf"), modifier.then(lamp), size = size, signSize = 22.dp, action = action)
}

/** What scrolls sideways fades where it goes on. */
private fun Modifier.fadesAtEnds(at: () -> Float, most: () -> Float): Modifier = this
    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    .drawWithContent {
        drawContent()
        val soft = SOFT.toPx()
        val before = (at() / soft).coerceIn(0f, 1f)
        val after = ((most() - at()) / soft).coerceIn(0f, 1f)
        fun fade(from: Float, left: Float, right: Float) {
            val veil = Brush.horizontalGradient(listOf(Color.Black.copy(alpha = left), Color.Black.copy(alpha = right)), from, from + soft)
            drawRect(veil, Offset(from, 0f), Size(soft, size.height), blendMode = BlendMode.DstIn)
        }
        if (before > 0f) fade(0f, 1f - before, 1f)
        if (after > 0f) fade(size.width - soft, 1f, 1f - after)
    }

/** The three states with their numbers and the same signs that stand under the books. */
@Composable
private fun States(settings: Settings, counts: Counts, state: ShelfState, words: Boolean) = Row(verticalAlignment = Alignment.CenterVertically) {
    for (index in KINDS.indices) {
        val on = settings.shows(KINDS[index])
        val modifier = Modifier.padding(start = 4.dp).then(if (words) Modifier else Modifier.semantics { contentDescription = kindWords(index) })
        val action = {
            press(settings, index)
            state.toStart()
        }
        if (words) Choice(kindWords(index), on, modifier, numberOf(index, counts), 38.dp, Role.Checkbox, { StateSign(index, on) }, action)
        else SignChoice(on, modifier, numberOf(index, counts), { StateSign(index, on) }, action)
    }
}

/** A choice that is only a sign and a number. */
@Composable
private fun SignChoice(on: Boolean, modifier: Modifier, count: Int, sign: @Composable () -> Unit, action: () -> Unit) {
    val shape = RoundedCornerShape(19.dp)
    Row(
        modifier
            .height(38.dp)
            .then(if (on) Modifier.ground(shape) { if (eink) room else well } else Modifier)
            .clip(shape)
            .clickable(role = Role.Checkbox, onClick = action)
            .semantics { selected = on; stateDescription = "$count" }
            .padding(horizontal = 13.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        sign()
        Words("$count", figureLetters(19f), Modifier.padding(start = 7.dp), maxLines = 1, softWrap = false) { if (on) text else quiet }
    }
}

/** Books that wait in a cloud, and only they. */
@Composable
private fun WaitingChoice(on: Boolean, counts: Counts, high: Dp, modifier: Modifier, choose: (Boolean) -> Unit) =
    Choice(sentence(inClouds(counts.where)), on, modifier, counts.cloud, high, Role.Checkbox, { Sign(Signs.CLOUD, size = 19.dp) { if (on) text else quiet } }) { choose(!on) }

@Composable
private fun StateSign(kind: Int, on: Boolean) {
    val look = LocalLook.current
    when (kind) {
        0 -> Spacer(Modifier.size(15.dp).drawBehind { drawCircle(if (on) look.now.text else look.now.quiet, 4.7f.dp.toPx(), style = Stroke(2.dp.toPx())) })
        1 -> Words("%", figureLetters(18f)) { if (on) text else quiet }
        else -> Sign(Signs.CHECK, size = 17.dp, line = 2.8f) { if (on) soft else quiet }
    }
}

@Composable
private fun RareGroups(now: ShelfGroup, modifier: Modifier, choose: (ShelfGroup) -> Unit) {
    var at by remember { mutableStateOf<Rect?>(null) }
    var place by remember { mutableStateOf(Rect.Zero) }
    Stacked(modifier.onGloballyPositioned { place = it.boundsInWindow() }) {
        Choice(if (now in RARE) groupWords(now) else t("app.library.tools.more"), now in RARE, high = 38.dp) { at = place }
    }
    at?.let { spot -> Menu(spot, { at = null }, RARE.map { group -> Line(groupWords(group), on = now == group) { choose(group) } }) }
}

private fun orderLines(settings: Settings, state: ShelfState): List<Line> = ShelfSort.entries.map { sort ->
    val on = settings.shelfSort == sort
    Line(sortWords(sort), on = on, hint = if (on && settings.shelfGroup == ShelfGroup.SERIES) t("app.library.tools.order.series.hint") else null) {
        settings.shelfSort = sort
        state.toStart()
    }
}

/** Arrows up and down. */
private const val ORDER_SIGN = "M8 19V5M4.6 8.4L8 5L11.4 8.4M16 5V19M12.6 15.6L16 19L19.4 15.6"

@Composable
private fun OrderButton(settings: Settings, state: ShelfState, words: Boolean) {
    var at by remember { mutableStateOf<Rect?>(null) }
    var place by remember { mutableStateOf(Rect.Zero) }
    Stacked(Modifier.onGloballyPositioned { place = it.boundsInWindow() }) {
        if (words) Row(
            Modifier
                .height(TOUCH)
                .clip(RoundedCornerShape(19.dp))
                .clickable(role = Role.Button) { at = place }
                .padding(start = 14.dp, end = 8.dp)
                .semantics { contentDescription = t("app.library.tools.order.spoken", "order" to sortWords(settings.shelfSort)) },
            verticalAlignment = Alignment.CenterVertically
        ) {
            Words(sortWords(settings.shelfSort), sayLetters(15f), maxLines = 1, softWrap = false) { quiet }
            Sign(Signs.DOWN, Modifier.padding(start = 2.dp), size = 18.dp)
        } else RoundButton(ORDER_SIGN, t("app.library.tools.order.spoken", "order" to sortWords(settings.shelfSort)), size = 44.dp, signSize = 21.dp) { at = place }
    }
    at?.let { spot -> Menu(spot, { at = null }, orderLines(settings, state)) }
}

/** All tools at once: on a phone, whose line shows only the first of them, or which has none. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ToolsDrawer(shelf: Shelf, settings: Settings, state: ShelfState, onlyCloud: Boolean, showCloud: (Boolean) -> Unit, close: () -> Unit) = Drawer(t("app.library.shelf"), close) {
    val counts = shelf.counts
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(start = 12.dp, end = 12.dp, bottom = 18.dp)) {
        Head(t("app.library.tools.groups"))
        FlowRow(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (one in GROUPS) Choice(groupWords(one), settings.shelfGroup == one, high = 42.dp) {
                settings.shelfGroup = one
                if (one == ShelfGroup.ALL) showCloud(false)
                state.toStart()
            }
        }
        Head(t("app.library.tools.show"))
        FlowRow(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (index in KINDS.indices) {
                val on = settings.shows(KINDS[index])
                Choice(kindWords(index), on, Modifier.padding(end = 4.dp), numberOf(index, counts), 42.dp, Role.Checkbox, { StateSign(index, on) }) { press(settings, index) }
            }
            if (counts.cloud > 0 || onlyCloud) WaitingChoice(onlyCloud, counts, 42.dp, Modifier, showCloud)
        }
        if (hidesBooks(settings, onlyCloud)) SoftButton(t("app.library.tools.show.all"), Modifier.padding(start = 14.dp, top = 10.dp), high = 40.dp) {
            showCloud(false)
            KINDS.forEach { settings.setShows(it, true) }
        }
        Head(t("app.library.tools.order"))
        for (line in orderLines(settings, state)) Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).clickable(role = Role.RadioButton) { line.action() }.heightIn(min = 44.dp).padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Words(line.words, sayLetters(16f), Modifier.weight(1f)) { if (line.on) text else quiet }
            if (line.on) Sign(Signs.CHECK, size = 19.dp, line = 2.6f) { lamp }
        }
        Head(t("app.library.tools.view"))
        Row {
            for ((words, sign, grid) in listOf(Triple(t("app.library.tools.spines"), Signs.SHELF, false), Triple(t("app.library.tools.covers"), Signs.GRID, true))) {
                val on = settings.shelfGrid == grid
                Choice(words, on, high = 42.dp, sign = { Sign(sign, size = 19.dp) { if (on) text else quiet } }) { settings.shelfGrid = grid }
            }
        }
    }
}

@Composable
private fun Head(words: String) = Words(words, sayLetters(13.5f), Modifier.padding(start = 14.dp, top = 16.dp, bottom = 6.dp).semantics { heading() }) { quiet }
