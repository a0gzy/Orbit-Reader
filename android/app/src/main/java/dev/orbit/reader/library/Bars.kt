package dev.orbit.reader.library

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box as Stacked
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInParent
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.OrbitSign
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.TOUCH
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.answering
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.look.edged
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.ui.lockLabel
import kotlin.math.roundToInt
import dev.orbit.reader.data.cloudsName

// The bar above: where one is, search, new books, the sign of the clouds, the lock of the screen, settings. What does not fit goes into a menu.

/** How the exchange with the clouds goes, as far as its sign tells it. */
enum class Exchange {
    /** Nobody is signed in. */
    Off,
    Running,
    Fine,
    /** The last round did not work; it will be tried again. */
    Failed,
    /** A cloud asks to sign in again. */
    Refused,
}

/** The state of the exchange, from what the app knows about it. */
fun exchangeOf(signedIn: Boolean, syncing: Boolean, refused: Boolean, failed: Boolean = false): Exchange =
    if (refused) Exchange.Refused else if (!signedIn) Exchange.Off else if (syncing) Exchange.Running else if (failed) Exchange.Failed else Exchange.Fine

/** What the bar shows. Which of it as words and which only as a sign, the room decides. */
internal data class BarPlan(
    val name: Boolean, val tabs: Boolean, val field: Boolean, val add: AddAs, val status: Boolean,
    val lock: Boolean, val settings: Boolean, val stats: Boolean, val tools: Boolean, /** So much wider the field may get while somebody types. */ val grows: Float = 0f,
) {
    enum class AddAs { Words, Sign, Menu }
}

/**
 * Reckons what of the bar fits: widths of the words at the present size, everything in dp. `right`: the room at the right of the orbit, whose
 * top stands in the middle of the bar on a wide screen.
 */
internal fun barPlan(room: Float, right: Float, scene: Scene, small: Boolean, cloud: Boolean, name: Float, tabs: Float, add: Float, status: Float, urgent: Boolean = false): BarPlan {
    val sign = 48f
    if (scene == Scene.Phone) {
        // Search, statistics, the clouds and the menu stay in any case; the shelf itself needs a button when it has no line of its own.
        val fixed = 28f + sign * 3 + (if (cloud) sign else 0f) + (if (small) sign else 0f)
        val plus = if (small) BarPlan.AddAs.Menu else BarPlan.AddAs.Sign
        return BarPlan(fixed + (if (plus == BarPlan.AddAs.Sign) sign else 0f) + name <= room, false, false, plus, false, lock = false, settings = false, stats = true, tools = small)
    }
    val signs = sign * 2 + if (cloud) sign else 0f
    var free = minOf(room - 28f - name - tabs, right) - signs
    fun take(wanted: Float, air: Float = 0f): Boolean = (free >= wanted + air).also { if (it) free -= wanted }
    // From the most useful to what a sign says just as well.
    val field = scene != Scene.Low && take(226f, 44f)
    if (!field) take(sign)
    // That somebody has to sign in again is more urgent than the words of a button; while everything is well the sign says enough.
    val asks = cloud && urgent && take(status + 6f, sign)
    val words = scene != Scene.Low && take(add + 8f)
    if (!words) take(sign)
    val told = asks || cloud && !urgent && scene == Scene.Wide && take(status + 6f)
    // The field may not get over the orbit: it takes what is free, and what the button beside it can spare.
    val spare = free.coerceAtLeast(0f) + if (words) add - SMALL_ADD else 0f
    return BarPlan(
        name = true, tabs = true, field, if (words) BarPlan.AddAs.Words else BarPlan.AddAs.Sign, told, lock = true, settings = true, stats = false, tools = false,
        grows = if (field) spare.coerceIn(0f, FIELD_GROWS) else 0f,
    )
}

/** The field of search, how much wider it gets at most, and the button for new books when only its sign is left. */
private const val FIELD = 218f
private const val FIELD_GROWS = 110f
private const val SMALL_ADD = 42f

/**
 * The bar above the library. `query` is what is looked for, `exchange` and `status` tell how the exchange goes, `busy`: files are being taken
 * in. `onlyCloud` and `showCloud` belong to the tools of the shelf, which are behind a button here on a very small screen.
 */
@Composable
fun UpperBar(
    frame: Frame, shelf: Shelf, settings: Settings, hands: Hands, state: ShelfState, query: String, search: (String) -> Unit, modifier: Modifier = Modifier,
    exchange: Exchange = Exchange.Off, status: String? = null, busy: Boolean = false, onlyCloud: Boolean = false, showCloud: (Boolean) -> Unit = {},
) {
    val letters = LocalDensity.current.fontScale
    val pens = rememberSpinePens()
    val width = pens.smallLetters.width
    val said = remember(status, exchange) { statusWords(exchange, status) }
    val plan = remember(frame, letters, exchange, said, busy, shelf.bare) {
        fun say(words: String, size: Float) = width(words) * size * letters
        barPlan(
            frame.bar.width, right = if (frame.scene == Scene.Wide) frame.bar.right - frame.x - 26f else frame.bar.width,
            frame.scene, small = frame.tools.height <= 0f && !shelf.bare, cloud = exchange != Exchange.Off,
            name = say("Orbit", 25f) + 14f, tabs = say(t("ui.nav.library") + t("ui.nav.stats"), 16.5f) + 78f, add = say(addWords(busy), 15.5f) + 34f,
            status = if (said == null) 9999f else say(said, 14f) + 10f, urgent = exchange == Exchange.Refused,
        )
    }
    var searching by rememberSaveable { mutableStateOf(query.isNotEmpty()) }
    // The keyboard comes only for somebody who pressed the sign, not for a search that is still there when the page comes back.
    var types by remember { mutableStateOf(false) }
    // Whether somebody types right now, and whether there was something to look for.
    val typing = remember { mutableStateOf(false) }
    val asked = remember { booleanArrayOf(false) }
    LaunchedEffect(query.isNotEmpty(), typing.value) {
        if (query.isNotEmpty()) {
            // What was looked for came back with the app.
            asked[0] = true
            searching = true
        } else if (asked[0] && !typing.value) {
            // "Показать все" has emptied it, or the last letter went and nobody types any more: the bar is there again.
            asked[0] = false
            searching = false
        }
    }
    val still = LocalLook.current.still
    val grown = remember { Animatable(if (searching) 1f else 0f) }
    LaunchedEffect(searching) { if (still) grown.snapTo(if (searching) 1f else 0f) else grown.animateTo(if (searching) 1f else 0f, answering()) }
    fun leave() {
        searching = false
        types = false
        if (query.isNotEmpty()) search("")
    }
    // Where the field is always there, only what was typed can be taken back.
    BackHandler(if (plan.field) query.isNotEmpty() else searching) { leave() }
    val open by remember { derivedStateOf { grown.value > 0f } }
    var from by remember { mutableStateOf(Rect.Zero) }
    var toolsOpen by remember { mutableStateOf(false) }

    Stacked(modifier.offset(frame.bar.left.dp, frame.bar.top.dp).size(frame.bar.width.dp, frame.bar.height.dp), contentAlignment = Alignment.CenterStart) {
        val whole = !plan.field
        Row(
            Modifier.fillMaxWidth().fillMaxHeight().graphicsLayer { if (whole) alpha = 1f - (grown.value * 1.6f).coerceAtMost(1f) },
            verticalAlignment = Alignment.CenterVertically
        ) {
            OrbitSign(size = 28.dp)
            if (plan.name) Words("Orbit", titleLetters(23f, FontWeight.Normal), Modifier.padding(start = 10.dp), maxLines = 1, softWrap = false) { title }
            if (plan.tabs) {
                Spacer(Modifier.width(18.dp))
                Tab(t("ui.nav.library"), on = true, state::toOpen)
                Tab(t("ui.nav.stats"), on = false, hands.stats)
            }
            Spacer(Modifier.weight(1f))
            // There is nothing to look for on an empty shelf.
            val typed = remember { Animatable(if (query.isNotEmpty()) 1f else 0f) }
            if (shelf.bare) Spacer(Modifier.width(1.dp))
            else if (plan.field) SearchPill(shelf, state, query, search, plan.grows, typed, typing)
            else Stacked(Modifier.onGloballyPositioned { from = it.boundsInParent() }) {
                RoundButton(Signs.SEARCH, t("app.library.search.button.spoken")) {
                    types = true
                    searching = true
                }
            }
            when (plan.add) {
                BarPlan.AddAs.Words -> AddButton(busy, plan.grows, { typed.value }, hands.add)
                BarPlan.AddAs.Sign -> PlusButton(busy, hands.add)
                BarPlan.AddAs.Menu -> {}
            }
            if (exchange != Exchange.Off) CloudButton(exchange, said, status, plan.status) { hands.toClouds() }
            if (plan.stats) RoundButton(Signs.STATS, t("ui.nav.stats"), action = hands.stats)
            if (plan.lock) LockButton(settings, hands)
            if (plan.settings) RoundButton(Signs.TUNE, t("ui.nav.settings"), action = hands.settings)
            if (plan.tools) DrawerButton(hidesBooks(settings, onlyCloud)) { toolsOpen = true }
            if (!plan.settings) MoreButton(settings, hands, plan.add == BarPlan.AddAs.Menu, busy, exchange == Exchange.Off)
        }
        if (whole && (searching || open)) GrownSearch(shelf, state, query, search, from, types, typing, { grown.value }, ::leave)
    }
    if (toolsOpen) ToolsDrawer(shelf, settings, state, onlyCloud, showCloud) { toolsOpen = false }
}

private fun addWords(busy: Boolean) = if (busy) t("app.library.adding.short") else t("ui.add")

/** "Обмен был в 12:40", as short as it goes; null when a sign is enough. */
internal fun statusWords(exchange: Exchange, status: String?): String? = when (exchange) {
    Exchange.Off -> null
    Exchange.Running -> t("app.library.cloud.running.short")
    Exchange.Refused -> t("app.library.cloud.refused.short")
    Exchange.Failed, Exchange.Fine -> status?.takeIf { it.isNotBlank() && it.length <= 34 }
}

/** Where one is: the page that is open has the lamp under its name. */
@Composable
private fun Tab(words: String, on: Boolean, action: () -> Unit) {
    val look = LocalLook.current
    Stacked(
        Modifier
            .height(TOUCH)
            .clip(RoundedCornerShape(16.dp))
            .clickable(role = Role.Tab, onClick = action)
            .semantics { selected = on }
            .drawBehind {
                if (on) look.now.let { c ->
                    if (c.eink) drawLine(c.text, Offset(15.dp.toPx(), size.height - 9.dp.toPx()), Offset(size.width - 15.dp.toPx(), size.height - 9.dp.toPx()), 2.dp.toPx())
                    else drawCircle(c.lamp, 2.6f.dp.toPx(), Offset(size.width / 2, size.height - 7.dp.toPx()))
                }
            }
            .padding(horizontal = 15.dp),
        contentAlignment = Alignment.Center
    ) { Words(words, sayLetters(16.5f), maxLines = 1, softWrap = false) { if (on) text else quiet } }
}

/** New books. While somebody searches it gives so much room to the field, down to its sign: `small` goes to 1. */
@Composable
private fun AddButton(busy: Boolean, gives: Float, small: () -> Float, action: () -> Unit) {
    val shape = RoundedCornerShape((SMALL_ADD / 2).dp)
    val words = addWords(busy)
    Stacked(
        Modifier
            .padding(horizontal = 6.dp)
            // Only its width changes: nothing is composed anew.
            .layout { measurable, constraints ->
                val whole = measurable.maxIntrinsicWidth(constraints.maxHeight)
                val least = SMALL_ADD.dp.roundToPx()
                val wide = (whole - gives.dp.toPx() * small()).roundToInt().coerceAtLeast(least)
                val one = measurable.measure(Constraints.fixed(wide, least))
                layout(wide, one.height) { one.place(0, 0) }
            }
            .alpha(if (busy) 0.45f else 1f)
            .ground(shape) { if (eink) room else quiet.copy(alpha = 0.15f) }
            .clip(shape)
            .clickable(!busy, role = Role.Button, onClick = action)
            .semantics { contentDescription = words },
        contentAlignment = Alignment.Center
    ) {
        val fades = Modifier.graphicsLayer { alpha = (1f - small() * 2.2f).coerceIn(0f, 1f) }
        Words(words, sayLetters(15.5f), Modifier.padding(horizontal = 17.dp).then(fades), maxLines = 1, softWrap = false, overflow = TextOverflow.Visible)
        Sign(Signs.PLUS, Modifier.graphicsLayer { alpha = (small() * 2.2f - 1.2f).coerceIn(0f, 1f) }) { text }
    }
}

/** Goes round, from 0 to 1 again and again, as long as something runs. Ask for it while drawing. */
@Composable
private fun rememberTurn(runs: Boolean): () -> Float {
    val still = LocalLook.current.still
    val turn = remember { mutableFloatStateOf(0f) }
    if (runs && !still) LaunchedEffect(Unit) {
        Animatable(0f).animateTo(1f, infiniteRepeatable(tween(1300, easing = LinearEasing))) { turn.floatValue = value }
    }
    return { turn.floatValue }
}

/** New books, where there is no room for words. While files are being taken in a small planet goes round the sign. */
@Composable
private fun PlusButton(busy: Boolean, action: () -> Unit) {
    val look = LocalLook.current
    val turn = rememberTurn(busy)
    val round = Modifier.drawBehind {
        if (!busy) return@drawBehind
        val c = look.now
        val r = 16.dp.toPx()
        drawCircle(c.faint(0.35f), r, style = Stroke(1.5.dp.toPx()))
        if (!c.eink) drawArc(c.lamp, turn() * 360f, 110f, false, Offset(center.x - r, center.y - r), Size(r * 2, r * 2), style = Stroke(2.2.dp.toPx(), cap = StrokeCap.Round))
    }
    RoundButton(Signs.PLUS, addWords(busy), round, signSize = if (busy) 17.dp else 23.dp) { if (!busy) action() }
}

/** The sign of the clouds, on a wide screen with words. While the exchange runs a small planet goes round in it. */
@Composable
private fun CloudButton(exchange: Exchange, words: String?, status: String?, wide: Boolean, action: () -> Unit) {
    val look = LocalLook.current
    val trouble = exchange == Exchange.Refused || exchange == Exchange.Failed
    val label = when (exchange) {
        Exchange.Running -> t("cloud.busy")
        else -> status ?: t("app.cloud.all")
    }
    val turn = rememberTurn(exchange == Exchange.Running)
    Row(
        Modifier
            .height(TOUCH)
            .clip(CircleShape)
            .clickable(onClickLabel = label, role = Role.Button, onClick = action)
            .padding(horizontal = 13.dp)
            .semantics { contentDescription = label },
        Arrangement.Center, Alignment.CenterVertically
    ) {
        Spacer(Modifier.size(22.dp).drawBehind {
            val c = look.now
            val colour = if (exchange == Exchange.Refused) c.wrong else c.quiet
            when (exchange) {
                Exchange.Running -> {
                    drawSign(Signs.CLOUD, colour, center, size.width)
                    val at = Offset(center.x, center.y + size.height * 0.08f)
                    val r = size.width * 0.15f
                    if (c.eink) drawCircle(colour, r * 0.6f, at)
                    else drawArc(c.lamp, turn() * 360f, 210f, false, Offset(at.x - r, at.y - r), Size(r * 2, r * 2), style = Stroke(size.width * 0.075f, cap = StrokeCap.Round))
                }
                else -> drawSign(if (trouble) Signs.CLOUD_WRONG else Signs.SYNCED, colour, center, size.width)
            }
        })
        if (wide && words != null) Words(words, sayLetters(14f), Modifier.padding(start = 8.dp), maxLines = 1, softWrap = false) { if (exchange == Exchange.Refused) wrong else quiet }
    }
}

@Composable
private fun LockButton(settings: Settings, hands: Hands) {
    val lock = settings.screenLock
    RoundButton(if (lock == ScreenLock.Free) Signs.SCREEN else Signs.HELD, lockLabel(lock), on = lock != ScreenLock.Free, action = hands.lockScreen)
}

/** What a phone has no room for in its bar. */
@Composable
private fun MoreButton(settings: Settings, hands: Hands, add: Boolean, busy: Boolean, clouds: Boolean) {
    var at by remember { mutableStateOf<Rect?>(null) }
    var place by remember { mutableStateOf(Rect.Zero) }
    Stacked(Modifier.onGloballyPositioned { place = it.boundsInWindow() }) { RoundButton(Signs.MORE, t("app.library.more.spoken"), signSize = 24.dp) { at = place } }
    at?.let { spot ->
        Menu(spot, { at = null }, listOfNotNull(
            if (add) Line(addWords(busy), Signs.PLUS) { if (!busy) hands.add() } else null,
            Line(t("ui.nav.settings"), Signs.TUNE) { hands.settings() },
            if (clouds) Line(cloudsName(hands.clouds), Signs.CLOUD) { hands.toClouds() } else null,
            Line(lockLabel(settings.screenLock), if (settings.screenLock == ScreenLock.Free) Signs.SCREEN else Signs.HELD) { hands.lockScreen() },
        ))
    }
}

/** On a wide screen the field is always there and grows a little when somebody types: `wide` goes to 1. */
@Composable
private fun SearchPill(
    shelf: Shelf, state: ShelfState, query: String, search: (String) -> Unit, grows: Float, wide: Animatable<Float, AnimationVector1D>, typing: MutableState<Boolean>,
) {
    val still = LocalLook.current.still
    val large = typing.value || query.isNotEmpty()
    LaunchedEffect(large) { if (still) wide.snapTo(if (large) 1f else 0f) else wide.animateTo(if (large) 1f else 0f, answering()) }
    Stacked(
        Modifier
            .onFocusChanged { typing.value = it.hasFocus }
            // Only its place in the bar changes: nothing is composed anew while it grows.
            .layout { measurable, constraints ->
                val room = (FIELD + grows * wide.value).dp.roundToPx().coerceAtMost(constraints.maxWidth)
                val one = measurable.measure(constraints.copy(minWidth = room, maxWidth = room))
                layout(room, one.height) { one.place(0, 0) }
            }
    ) {
        // Letters of any size: rather a shorter word than half of a long one.
        val long = t("app.library.search.hint")
        val whole = rememberSpinePens().smallLetters.width(long) * 16.5f * LocalDensity.current.fontScale <= FIELD - 62f
        SearchField(shelf, state, query, search, cross = false, hint = if (whole) long else t("app.library.search.hint.short")) { search("") }
    }
}

/** On a phone the field grows out of its sign over the whole bar, and goes back into it. */
@Composable
private fun GrownSearch(
    shelf: Shelf, state: ShelfState, query: String, search: (String) -> Unit, from: Rect, types: Boolean, typing: MutableState<Boolean>, grown: () -> Float, leave: () -> Unit,
) {
    val focus = remember { FocusRequester() }
    DisposableEffect(Unit) { onDispose { typing.value = false } }
    LaunchedEffect(Unit) { if (types) runCatching { focus.requestFocus() } }
    Stacked(
        Modifier
            .layout { measurable, constraints ->
                val share = grown()
                val left = between(from.left, 0f, share)
                val right = between(from.right, constraints.maxWidth - 6.dp.toPx(), share)
                val room = (right - left).roundToInt().coerceAtLeast(1)
                val one = measurable.measure(constraints.copy(minWidth = room, maxWidth = room, minHeight = 0))
                layout(constraints.maxWidth, one.height) { one.place(left.roundToInt(), 0) }
            }
            .graphicsLayer { alpha = (grown() * 2.2f).coerceAtMost(1f) }
            .onFocusChanged { typing.value = it.hasFocus }
            .focusRequester(focus)
    ) { SearchField(shelf, state, query, search, cross = true, leave = leave) }
}

@Composable
private fun SearchField(shelf: Shelf, state: ShelfState, query: String, search: (String) -> Unit, cross: Boolean, hint: String = t("app.library.search.hint"), leave: () -> Unit) {
    val focus = LocalFocusManager.current
    Field(
        query, search, Modifier.fillMaxWidth().then(if (LocalLook.current.goal.eink) Modifier else Modifier.edged(RoundedCornerShape(22.dp))),
        hint = hint, sign = Signs.SEARCH, round = 22f, high = 44f,
        options = KeyboardOptions(imeAction = ImeAction.Search),
        // The first book that was found comes out.
        actions = KeyboardActions(onSearch = {
            focus.clearFocus()
            if (query.isNotBlank() && state.spread == 0f) shelf.books.firstOrNull { it.id != state.scene?.open }?.let { state.pull(BookKey(it.id)) }
        }),
        after = if (!cross && query.isEmpty()) null else ({
            if (query.isNotBlank()) Words(foundWords(shelf), sayLetters(14f), Modifier.padding(start = 8.dp), maxLines = 1, softWrap = false) { quiet }
            RoundButton(Signs.CROSS, t("app.library.search.close.spoken"), size = 42.dp, signSize = 20.dp) {
                focus.clearFocus()
                leave()
            }
        }),
    )
}

/** "3 из 11". */
internal fun foundWords(shelf: Shelf): String = t("app.library.search.found", "n" to shelf.books.distinctBy { it.id }.size, "all" to (shelf.counts.here + shelf.counts.cloud))
