package dev.orbit.reader.library

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.systemBarsIgnoringVisibility
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Layers
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.LocalLayers
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalTints

// The main page: a night with one book as its light, and all others standing on the ground. The sky, the shelf and the bars are drawn by files of
// their own; here they are put together, and here lies what goes between them: books that fly and light that leans.

/** What stays of the library while other pages are open: it stands where it was left when somebody comes back. */
@Stable
class LibraryView(val sky: SkyState, val shelf: ShelfState) {
    val flights = Flights()
    internal var frame: Frame? = null
    internal var density = Density(1f)

    /** Where the cover of a book is seen now, in pixels of the window; null when it is not. `light`: the book of the sky. */
    fun placeOf(id: String, light: String?): Rect? {
        val frame = frame ?: return null
        val grid = shelf.spread >= 1f
        val box = (if (!grid && id == light) frame.cover else shelf.cover(id)) ?: return null
        // A cover that is scrolled away has nothing to fly from.
        if (grid && (box.y < frame.bar.bottom || box.y > (if (frame.tools.height > 0f) frame.tools.top else frame.height))) return null
        return with(density) { Rect(box.left * density, box.top * density, box.right * density, box.bottom * density) }
    }

    /** The cover of a book as it was seen here last; null when it was not. */
    fun pictureOf(id: String): ImageBitmap? = shelf.volume(id)?.cover?.asImageBitmap()
}

/** For the pages of the app: made above all of them it survives the reader and the statistics. */
@Composable
fun rememberLibraryView(): LibraryView {
    val sky = rememberSkyState()
    val shelf = rememberShelfState()
    return remember(sky, shelf) { LibraryView(sky, shelf) }
}

/**
 * The frame for the window as it is. The bars of the system count also while they are hidden: over a page they are, and the way back must not end in
 * another frame than it began. The keyboard does not count: it comes and goes, and the shelf only makes way for it.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun rememberFrame(width: Float, height: Float): Frame {
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val insets = WindowInsets.systemBarsIgnoringVisibility.union(WindowInsets.displayCutout)
    fun dp(pixels: Int) = pixels / density.density
    val edges = Edges(dp(insets.getLeft(density, direction)), dp(insets.getTop(density)), dp(insets.getRight(density, direction)), dp(insets.getBottom(density)))
    return remember(width, height, edges, density.fontScale) { frameOf(width, height, edges, density.fontScale) }
}

/** `coming`: books on their way out of the clouds. */
@Composable
fun LibraryScreen(state: LibraryState, view: LibraryView, hands: Hands, passage: Passage, coming: Set<String>) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val look = LocalLook.current
    val tints = LocalTints.current
    val focus = LocalFocusManager.current
    val layers = LocalLayers.current
    val scope = rememberCoroutineScope()
    val settings = state.settings
    val cloud = state.cloud
    val open = state.sky?.book
    val above = view.sky
    val ground = view.shelf
    val flights = view.flights
    val frame = rememberFrame(maxWidth.value, maxHeight.value)
    view.frame = frame
    view.density = LocalDensity.current

    fun goal(flight: Flight): Seat? = if (flight.rises) frame.inTheSky() else ground.seat(flight.book.id)

    // The book that comes from the shelf flies; one from the outer orbit goes its way there by itself, and in the grid only the light changes.
    fun lift(book: Book) {
        val old = state.sky?.book
        if (old?.id == book.id) return
        val came = flights.where(book.id, ::goal) ?: ground.seat(book.id)
        if (came != null && !look.still && ground.spread == 0f && above.brings != book.id) {
            val home = old?.let { ground.seat(it.id) }
            flights.go(scope, book, came, old, old?.let { flights.where(it.id, ::goal) } ?: frame.inTheSky(), home)
        }
        hands.lift(book)
    }
    val lifts by rememberUpdatedState(::lift)
    val mine = remember(hands) {
        hands.copy(
            lift = {
                focus.clearFocus()
                // What was said about a book on the shelf is over when it leaves it.
                layers.hush()
                lifts(it)
            },
            read = { book, spot ->
                focus.clearFocus()
                layers.hush()
                hands.read(book, spot)
            },
        )
    }

    // What the sky has to know of the shelf, and the other way round. Everything that changes is asked for out here: only then the effect runs again.
    var menu by remember { mutableStateOf<Pair<Book, Rect>?>(null) }
    val known = state.shelf.known
    val adding = state.adding > 0
    val follows = settings.light == LightChoice.Book
    // A book in the air hangs and stands nowhere else, and neither does one that is on its way into the grid.
    val spreads by remember(ground) { derivedStateOf { ground.spread > 0f } }
    val aloft = flights.books.isNotEmpty() || passage.away && passage.book == open?.id || spreads
    SideEffect {
        above.gap = { ground.beam }
        above.find = { id -> state.books[id] }
        above.menu = { book, at -> menu = book to at }
        above.known = known
        above.adding = adding
        above.coming = coming
        above.follows = follows
        above.coverShown = if (aloft) 0f else 1f
    }
    remember(ground, flights, passage, settings) {
        ground.inTheAir = { id -> flights.carries(id) || passage.away && passage.book == id }
        ground.tellOnce = { !settings.shelfTouched.also { settings.shelfTouched = true } }
    }
    // Over the tools: a book that comes out has its buttons right above them.
    DisposableEffect(layers) {
        layers.foot = 8.dp
        onDispose { layers.foot = Layers.FOOT }
    }
    LaunchedEffect(above, ground) { snapshotFlow { ground.spread }.collect { above.risen = it } }
    // The light leans towards the book that a hand carries up.
    LaunchedEffect(look, tints, above, ground) {
        snapshotFlow { ground.carried?.let { it.book to ground.near(it) } }.collect { carried ->
            if (carried != null) {
                if (above.follows) look.lean(leaned(look.goal, tints.of(carried.first.id).palette), carried.second)
                // Let go up there it is the light now, and the colours go on from where they are.
            } else if (flights.books.none { it.rises }) look.lean(null)
        }
    }

    val why = unseenBecause(state.query, settings.shelfGroup, state.books.values.any { it.liked })
    val name = shelfName(settings, state.onlyCloud, state.shelf.counts.where)
    // The goal can be changed on other pages, too.
    val wanted = settings.dailyGoal
    val today = remember(state.today, wanted) { state.today.copy(goal = wanted) }
    SkyScene(frame, state.sky, today, mine, above)
    Ground(frame, state.shelf, open?.id, mine, ground, coming = coming, name = name, why = why, minutesOf = state::minutesOf, showAll = state::showAll)
    CoverGrid(frame, state.shelf, open?.id, mine, ground, settings.shelfGrid, coming = coming, name = name, why = why, showAll = state::showAll)
    ToolsBar(frame, state.shelf, settings, ground, onlyCloud = state.onlyCloud, showCloud = { state.onlyCloud = it })
    UpperBar(
        frame, state.shelf, settings, mine, ground, state.query, { state.query = it },
        exchange = exchangeOf(cloud.signedIn, cloud.syncing, cloud.worst?.refused == true, cloud.failed), status = cloud.status, busy = state.adding > 0,
        onlyCloud = state.onlyCloud, showCloud = { state.onlyCloud = it },
    )
    Canvas(Modifier.fillMaxSize()) {
        for (flight in flights.books) {
            val share = flights.share
            drawVolume(ground.volume(flight.book.id) ?: continue, flight.at(share, goal(flight) ?: continue), look.now, flight.shadow(share))
        }
    }
    CarriedBook(ground)
    menu?.let { (book, at) -> BookMenu(state.books[book.id] ?: book, at, mine) { menu = null } }
}
