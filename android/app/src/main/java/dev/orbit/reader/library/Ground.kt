package dev.orbit.reader.library

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box as Stacked
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.horizontalScrollAxisRange
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.between
import dev.orbit.reader.look.drawSign
import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.progress
import dev.orbit.reader.stats.rememberTicks
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.collectLatest

// The shelf: books stand on the ground below the horizon with their spines, in the half-dark, and the ones near the light of the open book are a
// little brighter. One can be taken out with its cover and the flap of its jacket.

/** The state of the shelf. Whoever makes it above the pages of the app finds the shelf where it was left. */
@Composable
fun rememberShelfState(): ShelfState = rememberSaveable(saver = ShelfState.Saver) { ShelfState() }

/** How a book comes out of the shelf on this screen: its words need some height, however low the shelf is. */
internal fun pullOf(frame: Frame, letters: Float): PullOut {
    val narrow = frame.scene == Scene.Phone || frame.scene == Scene.Low
    val lift = if (frame.tall > 160f) 14f else if (frame.tall > 104f) 10f else 6f
    val wish = 152f * (1f + (letters - 1f) * 0.6f)
    // Only on a phone it reaches over the horizon, a little: right above it the sky tells how long somebody has read today. Elsewhere there is room
    // enough below the hours of the day, and it keeps clear of them as the others do.
    val least = wish.coerceAtMost(if (frame.scene == Scene.Phone) maxOf(frame.tall, frame.floor - frame.horizon.top + 4f - lift) else frame.tall - lift)
    val most = maxOf(least, frame.tall - lift)
    val room = frame.shelf.width - marginOf(frame, true) - marginOf(frame, false)
    val grow = 1f + (letters - 1f) * 0.5f
    // Its cover and its spine take what they need, the flap the rest; where that would be too little for its buttons they give way.
    val flap = (room - maxOf(least, frame.tall * 0.95f).coerceAtMost(most) / 1.5f - 66f).coerceIn(if (frame.scene == Scene.Low) 150f else 132f, (if (narrow) 180f else 192f) * grow)
    val wide = if (frame.scene == Scene.Low) frame.shelf.width - frame.edges.right - 14f - flap - SPINE_HINGE else Float.MAX_VALUE
    return PullOut(least, flap, lift, most, wide)
}

/**
 * The lower half of the library. `open`: the book of the sky. `coming`: books whose files are on their way out of Dropbox. `why` and `showAll`:
 * what is said when nothing fits, and the way out of it; while somebody searches the open book tells its name in its place on the shelf, too.
 * `minutesOf`: how long a book takes this reader; it is asked for a book that is pulled out, and may take a moment. `name`: what the shelf is
 * called when it is not divided into groups, see [shelfName].
 */
@Composable
fun Ground(
    frame: Frame, shelf: Shelf, open: String?, hands: Hands, state: ShelfState, modifier: Modifier = Modifier,
    coming: Set<String> = emptySet(), why: Unseen = Unseen.Filters, minutesOf: suspend (Book) -> Int? = { null }, name: String = wholeName(shelf), showAll: () -> Unit = {},
) {
    val look = LocalLook.current
    val density = LocalDensity.current
    val letters = density.fontScale
    val pens = rememberSpinePens()
    val pull = remember(frame, letters) { pullOf(frame, letters) }
    val scene = remember(frame, shelf, open, pens, pull, name) { sceneryOf(frame, shelf, open, state.spinesFor(shelf, frame, pull, pens), pens, pull, letters, name) }
    val scope = rememberCoroutineScope()
    DisposableEffect(state, scope) {
        state.scope = scope
        onDispose { state.leave(scope) }
    }
    LaunchedEffect(state, scene, look.still) {
        state.scope = scope
        state.still = look.still
        state.show(scene)
    }
    // Asked for in steps: none of this composes the page anew in every frame.
    val flat by remember(state) { derivedStateOf { state.spread == 0f } }
    // Under the open grid there is no shelf, also not for those who hear the page.
    val covered by remember(state) { derivedStateOf { state.spread >= 1f } }
    BackHandler(state.pulled != null && flat) { state.pull(null) }

    val layers = LocalLayers.current
    val ticks = rememberTicks()
    val focus = LocalFocusManager.current
    val hand by rememberUpdatedState(HandOf(state, hands, ticks, scope, look.still, layers::say, layers::hush) { focus.clearFocus() })
    // While somebody types, the keyboard lies over the lower half of the screen: the ground rises with its books above it.
    val ime = WindowInsets.ime
    DisposableEffect(state, frame, density, ime) {
        state.raised = { raisedBy(frame, ime.getBottom(density) / density.density) }
        onDispose { state.raised = { 0f } }
    }
    if (coming.isNotEmpty() && !look.still) LaunchedEffect(Unit) {
        animate(0f, 1f, animationSpec = infiniteRepeatable(tween(1300, easing = LinearEasing))) { value, _ -> state.turn = value }
    }
    val through = remember(state) { { state.raised() <= 0f } }
    Stacked(
        modifier
            .fillMaxSize()
            .graphicsLayer { translationY = -state.raised() * density.density }
            // Raised over a keyboard it covers another part of the sky than the horizon.
            .letsThrough(through)
            .then(if (covered) Modifier else Modifier.pointerInput(state) { shelfHand { hand } })
            .then(if (frame.scene == Scene.Low) Modifier.endsAtTheSky(frame, state) else Modifier)
    ) {
        RaisedLand(frame, state)
        if (!covered) {
            Spacer(
                Modifier
                    .offset(frame.shelf.left.dp, (frame.floor - frame.tall).dp)
                    .size(frame.shelf.width.dp, (frame.tall + SIGNS).dp)
                    .semantics {
                        contentDescription = "Полка"
                        horizontalScrollAxisRange = ScrollAxisRange({ state.roll.at }, { state.roll.most })
                        scrollBy { x, _ ->
                            state.roll.glide(scope, state.roll.at + x / density.density, null)
                            true
                        }
                    }
            )
            EdgesOfShelf(frame, state)
        }
        GroupNames(frame, state, pens, letters)
        if (!covered) StandingBooks(frame, state, scene, hands, pens, letters, coming, named = why == Unseen.Search, minutesOf)
        if (shelf.known && shelf.books.isEmpty() && flat) {
            if (shelf.bare) PromisedBooks(frame, state, hands.add)
            else {
                // On a phone that lies the horizon is not over the shelf but beside it.
                val top = (if (frame.scene == Scene.Low) frame.shelf.top else maxOf(frame.horizon.top, frame.shelf.top)) + 6f
                NothingFits(why, frame.shelf.left, top, frame.shelf.width, frame.floor + SIGNS + (if (frame.tools.height > 0f) NAMES else 0f) - top, showAll)
            }
        }
    }
    // The pictures of the books that may fly next: theirs and that of the open one.
    val tints = LocalTints.current
    val next = remember(shelf, open) { open?.let { id -> shelf.books.firstOrNull { it.id == id } } }
    if (next != null) WholeArt(frame, state, state.art(next, scene.spines.getValue(next.spineKey), tints.of(next.id), pens))
    state.menu?.let { (book, at) -> BookMenu(shelf.books.firstOrNull { it.id == book.id } ?: book, at, hands, state::closeMenu) }
}

/**
 * A long row goes on over both edges of the screen, and there one takes hold of it. The system would take such a finger for the way back, so
 * these places are ours as long as something is behind them. It leaves a page only 200 dp of each edge, and in the sky the neighbours of the
 * open book need some of that.
 */
@Composable
private fun EdgesOfShelf(frame: Frame, state: ShelfState) {
    val before by remember(state) { derivedStateOf { state.roll.at > 0f } }
    val after by remember(state) { derivedStateOf { state.roll.at < state.roll.most } }
    val high = minOf(frame.tall, if (frame.scene == Scene.Phone || frame.scene == Scene.Tall) 100f else 170f)
    // On a phone that lies the left edge belongs to the sky.
    for ((there, x) in listOf((before && frame.scene != Scene.Low) to 0f, after to frame.width - EDGE)) {
        if (there) Spacer(Modifier.offset(x.dp, (frame.floor - high).dp).size(EDGE.dp, high.dp).systemGestureExclusion())
    }
}

/** So far from its edge the screen may listen for the way back. */
private const val EDGE = 44f

/** The books that are in sight, and what is told beside the one that is out. While the row is pushed only this is composed anew, when a book comes or goes. */
@Composable
private fun StandingBooks(
    frame: Frame, state: ShelfState, scene: Scenery, hands: Hands, pens: SpinePens, letters: Float, coming: Set<String>, named: Boolean, minutesOf: suspend (Book) -> Int?,
) {
    val tints = LocalTints.current
    val density = LocalDensity.current.density
    val seen by remember(state, frame) {
        derivedStateOf {
            val from = state.roll.at - marginOf(frame, left = true)
            state.row.seen(from - 24f, from + frame.shelf.width + 24f, if (state.share >= 1f) 1f else 0f)
        }
    }
    val moving by remember(state) { derivedStateOf { state.share < 1f } }
    for (slot in seen) key(slot.key) {
        val art = state.art(slot.book, slot.spine, tints.of(slot.book.id), pens)
        StandingBook(frame, state, slot, art, scene, hands, letters, slot.book.id in coming, named)
    }
    for (slot in seen) if (slot.to.out > 0f || slot.lead.let { it != null && it.out > 0f } || slot.from.out > 0f && moving) key("flap", slot.key) {
        BookFlap(frame, state, slot, state.art(slot.book, slot.spine, tints.of(slot.book.id), pens), hands, slot.book.id in coming, minutesOf)
    }
    // Whoever throws the row finds the pictures of the next books cut already: those of one more view to both sides, the nearest first.
    LaunchedEffect(state, frame, density, tints.known) {
        snapshotFlow { (state.roll.at / (frame.shelf.width / 3f)).roundToInt() to state.row }.collectLatest { (_, row) ->
            val middle = state.roll.at + frame.shelf.width / 2
            for (slot in row.slots.filter { it.at >= 0 && abs(it.to.x - middle) < frame.shelf.width * 1.6f }.sortedBy { abs(it.to.x - middle) })
                state.art(slot.book, slot.spine, tints.of(slot.book.id), pens).prepareStrip(density * row.pull.grown(slot.spine))
        }
    }
}

/** One set of letters for all parts of the page: what was measured once is known to the others. */
@Composable
internal fun rememberSpinePens(): SpinePens {
    val resolver = LocalFontFamilyResolver.current
    return remember(resolver) { known?.takeIf { it.resolver === resolver } ?: SpinePens(resolver).also { known = it } }
}

private var known: SpinePens? = null

private fun sceneryOf(frame: Frame, shelf: Shelf, open: String?, spines: Map<SpineKey, Spine>, pens: SpinePens, pull: PullOut, letters: Float, name: String): Scenery {
    val scale = letters.coerceAtMost(1.25f)
    return Scenery(
        frame, shelf, open, spines, pull, name, { pens.nameWidth(it, NAME_LETTERS * scale) }, { pens.smallLetters.width(it) * NOTE_LETTERS * scale },
        // On a very small screen the signs reach down to its edge.
        aside = { group -> if (frame.tools.height > 0f || group == ALL_BOOKS) 0f else ASIDE },
    )
}

/** One book on the shelf, and the sign under it. While something moves only its layer does; it is drawn anew when its light changes. */
@Composable
private fun StandingBook(frame: Frame, state: ShelfState, slot: RowSlot, art: SpineArt, scene: Scenery, hands: Hands, letters: Float, comes: Boolean, named: Boolean) {
    val look = LocalLook.current
    val density = LocalDensity.current.density
    val spine = slot.spine
    StripOf(art, density * state.row.pull.grown(spine))
    val book = slot.book
    val touch = remember(state, slot.key) { state.touchOf(slot.key) }
    // A finger rests on it: its cover is got ready before it comes out.
    val near by remember(touch) { derivedStateOf { touch.at > 0f } }
    val out = slot.to.out > 0f || slot.from.out > 0f || slot.lead.let { it != null && it.out > 0f }
    if (out || near) WholeArt(frame, state, art)
    // In steps: what is drawn anew costs more than what only moves.
    val light by remember(slot, frame) {
        derivedStateOf {
            val x = state.left(slot, frame) + spine.wide / 2
            val near = 1f - (abs(x - frame.x) / (frame.width * 0.55f)).coerceAtMost(1f)
            val glow = maxOf(state.stand(slot).out, touch.at, 0.6f * state.caught(x))
            Triple((glow * 24).roundToInt() / 24f, (near * 10).roundToInt() / 10f, x < frame.x)
        }
    }
    val said = remember(book) { spoken(book) }
    val high = frame.tall
    Spacer(
        Modifier
            // The one that is out stands before the others, and its shadow lies on them.
            .zIndex(if (out) 1f else 0f)
            .graphicsLayer {
                val stand = state.stand(slot)
                val risen = state.risen(state.left(slot, frame, stand) + spine.wide / 2, frame)
                compositingStrategy = CompositingStrategy.ModulateAlpha
                translationX = state.left(slot, frame, stand) * density
                translationY = (frame.floor - high + 40f * (1f - risen)) * density
                alpha = stand.here * risen
            }
            .size(spine.wide.dp, (high + SIGNS).dp)
            .semantics(mergeDescendants = true) {
                contentDescription = said
                role = Role.Button
                if (book.id == scene.open) onClick("Читать") { hands.read(book, null); true }
                else onClick(if (state.pulled == slot.key) "Повесить в небо" else "Достать") {
                    if (state.pulled == slot.key) hands.lift(book) else state.pull(slot.key)
                    true
                }
                onLongClick("Меню") { state.openMenu(book, menuPlace(state, book, density)); true }
                customActions = listOf(CustomAccessibilityAction(if (book.here) "Читать" else "Скачать") {
                    if (book.here) hands.read(book, null) else hands.fetch(book, false)
                    true
                })
            }
            .drawBehind {
                val c = look.steps
                val stand = state.stand(slot)
                // On their way into the grid the books are drawn there; what stands around them fades.
                val spreads = state.spread > 0f
                val rest = if (spreads) (1f - state.spread * 5f).coerceAtLeast(0f) else 1f
                if (rest <= 0f) return@drawBehind
                val away = state.inTheAir(book.id) || state.carried?.key == slot.key
                withTransform({ scale(density, density, Offset.Zero) }) {
                    if (stand.gap > 0f) withTransform({ translate(0f, high - spine.high) }) {
                        // When another book is opened the word goes here before it comes there: never two of them say it.
                        fading(stand.gap * rest, ROW_EMPTY, spine.high) {
                            val number = if (book.series.isEmpty()) "" else book.number
                            drawEmpty(spine.high, number, if (named) book.name else "открыта", named, touch.at, c, art.pens, said = (stand.gap * 2f - 1f).coerceIn(0f, 1f))
                        }
                    }
                    val there = 1f - stand.gap
                    if (there > 0f && !away) {
                        val over = state.over(slot, stand)
                        val grown = between(1f, state.row.pull.grown(spine), stand.out)
                        val tall = spine.high * grown
                        if (!spreads) withTransform({ translate(0f, high - tall - over) }) {
                            val back = spine.wide * grown
                            val fold = SPINE_HINGE * stand.out
                            val front = spine.cover * grown * stand.out
                            val flap = state.row.pull.flap * stand.out
                            drawUnder(back + fold + front + flap, tall, over, stand.out, c)
                            withTransform({ scale(grown, grown, Offset.Zero) }) { fading(there, spine.wide, spine.high) { drawSpine(art, light.first, light.second, light.third, c) } }
                            if (stand.out > 0f) {
                                // Nothing of what lies behind the book shines through where its spine and its cover meet.
                                drawRect(art.fold(c), Offset(back, 0f), Size(fold + 0.5f, tall))
                                drawFront(art, back + fold, front, tall, if (c.dark && !c.eink) 0.86f * art.veil * (0.4f + 0.6f * stand.out) else 1f, c)
                                drawFlap(art, back + fold + front, flap, state.row.pull.flap, tall, c)
                            }
                        }
                        val at = Offset(spine.wide / 2, high + SIGNS / 2 + 1f)
                        if (comes) drawComing(at, state.turn, c) else drawMark(book, at.x, at.y, 17f * letters.coerceAtMost(1.2f), c, art.pens, there * rest)
                    }
                }
            }
    )
}

/** A book that does not stand: the floor under it is dark, and when it is out its shadow lies on what is behind it. */
private fun DrawScope.drawUnder(wide: Float, high: Float, over: Float, out: Float, c: Night) {
    if (c.eink || over <= 0f) return
    val deep = if (c.dark) 0.6f else 0.26f
    // The light comes from above: over the book, where the sky tells of today, there is none.
    if (out > 0f) drawSoftShadow(2f, 18f, wide - 4f, high - 18f + over * 0.25f, 18f, deep * out)
    // One that only answers a finger throws its shadow on the floor right below it.
    if (out < 1f) drawRect(Brush.verticalGradient(listOf(Color.Black.copy(alpha = deep * (1f - out)), Color.Transparent), high, high + over + 2f), Offset(0f, high), Size(wide, over + 2f))
}

/** Keeps the pictures of a book as long as something shows it. */
@Composable
internal fun ArtInUse(art: SpineArt) = DisposableEffect(art) {
    art.uses++
    onDispose {
        if (--art.uses == 0) {
            art.strip = null
            art.cover = null
        }
    }
}

/** Where the sky stands beside the shelf, the row goes on under its edge: it fades there as far as it is pushed. */
private fun Modifier.endsAtTheSky(frame: Frame, state: ShelfState): Modifier = this
    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    .drawWithContent {
        val edge = frame.shelf.left * density
        clipRect(left = edge) { this@drawWithContent.drawContent() }
        val soft = 9f * density
        val away = (state.roll.at / 20f).coerceIn(0f, 1f)
        val fade = Brush.horizontalGradient(listOf(Color.Black.copy(alpha = 1f - away), Color.Black), edge, edge + soft)
        if (away > 0f) drawRect(fade, Offset(edge, 0f), Size(soft, size.height), blendMode = BlendMode.DstIn)
    }

/** The file of a book is on its way: a small planet goes round. On e-ink nothing moves, and a ring alone says that a book is not begun: there it is the arrow. */
private fun DrawScope.drawComing(at: Offset, turn: Float, c: Night) {
    if (c.eink) return drawSign(Signs.FETCH, c.text, at, 18f, 2.6f)
    val r = 6.5f
    drawCircle(c.faint(0.4f), r, at, style = Stroke(1.6f))
    drawArc(c.lamp, turn * 360f, 130f, false, Offset(at.x - r, at.y - r), Size(r * 2, r * 2), style = Stroke(2.2f, cap = StrokeCap.Round))
}

/** How far the ground has to rise so that a keyboard so high does not cover the books; the tallest one stays under the bar. */
internal fun raisedBy(frame: Frame, keyboard: Float): Float {
    if (keyboard <= 0f) return 0f
    val most = frame.floor - frame.tall - frame.bar.bottom - 10f
    return (keyboard - (frame.height - frame.floor - SIGNS - NAMES - 2f)).coerceIn(0f, most.coerceAtLeast(0f))
}

/** The ground itself is drawn by the sky; only while it is raised it needs one of its own under the books. */
@Composable
private fun RaisedLand(frame: Frame, state: ShelfState) {
    val look = LocalLook.current
    val path = remember { Path() }
    Canvas(Modifier.fillMaxSize()) {
        val up = state.raised()
        if (up <= 0f) return@Canvas
        val c = look.now
        val brush = if (c.eink) SolidColor(c.landTop) else Brush.verticalGradient(listOf(c.landTop, c.landLow), frame.horizon.top, frame.height)
        inDp {
            if (frame.scene == Scene.Low) return@Canvas drawRect(brush, Offset(frame.shelf.left, 0f), Size(frame.width - frame.shelf.left, frame.height + up))
            // Over a ground so high only pieces of the sky would be left, half a name and half a ring: it goes dark while somebody types.
            if (frame.scene == Scene.Wide) drawRect(c.skyTop, Offset(0f, up), Size(frame.width, frame.horizon.low), alpha = if (c.eink) 1f else (up / 90f).coerceAtMost(1f))
            path.rewind()
            path.moveTo(-8f, frame.height + up)
            var x = -8f
            while (x <= frame.width + 8f) {
                path.lineTo(x, frame.horizon.y(x))
                x += 8f
            }
            path.lineTo(frame.width + 8f, frame.height + up)
            path.close()
            drawPath(path, brush)
            drawPath(path, c.faint(0.45f), style = Stroke(1.2f))
        }
    }
}

/** Cut as large as it is seen, `scale` pixels a dp: for a book that comes out a little larger than it stands. */
@Composable
internal fun StripOf(art: SpineArt, scale: Float) {
    val still = LocalLook.current.still
    ArtInUse(art)
    remember(art, scale) { art.recallStrip(scale) }
    LaunchedEffect(art, scale) { art.bringStrip(scale, still) }
}

/** The whole cover of a book that is out or may fly: as large as it will hang in the sky. */
@Composable
private fun WholeArt(frame: Frame, state: ShelfState, art: SpineArt) {
    val density = LocalDensity.current.density
    val still = LocalLook.current.still
    val wide = (maxOf(frame.cover.width, art.spine.cover * state.row.pull.grown(art.spine)) * density).roundToInt()
    StripOf(art, density * state.row.pull.grown(art.spine))
    remember(art, wide) { art.recallCover(wide) }
    LaunchedEffect(art, wide) { art.bringCover(wide, still) }
}

/** How far a book is, in words. */
internal fun wayOf(book: Book): String = when (book.way) {
    Way.Unread -> "Не${NBSP}начата"
    Way.Reading -> "Прочитано ${progress(book.percent)}$NBSP%"
    Way.Finished -> "Прочитана"
    Way.Cloud -> "В${NBSP}Dropbox"
}

/** A book as it is read aloud. */
internal fun spoken(book: Book): String = listOfNotNull(
    book.name, book.author.ifEmpty { null },
    if (book.series.isEmpty()) null else "«${book.series}»" + if (book.number.isEmpty()) "" else ", книга ${book.number}",
    wayOf(book).replaceFirstChar(Char::lowercase),
    if (book.stars > 0) "оценка ${book.stars}" else null, if (book.liked) "в избранном" else null,
).joinToString(", ")

private fun menuPlace(state: ShelfState, book: Book, density: Float): Rect =
    state.seat(book.id)?.let { Rect(it.left * density, it.top * density, (it.left + it.wide) * density, (it.top + it.high) * density) } ?: Rect.Zero

/** The book that a finger carries, over everything else on the screen. */
@Composable
fun CarriedBook(state: ShelfState, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    Canvas(modifier.fillMaxSize()) {
        val one = state.carried ?: return@Canvas
        val seat = state.seat(one.book.id) ?: return@Canvas
        val art = state.volume(one.book.id) ?: return@Canvas
        drawVolume(art, seat, look.now, shadow = 1f - one.back, fullFlap = state.row.pull.flap)
    }
}
