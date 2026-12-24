package dev.orbit.reader.stats

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.data.Settings

// The page before days are counted. Only totals are known then, but the books are there: the one
// that is read now with its chapters, and the pile of those read before. Neither needs a history.

/** The book of the moment in its own light: its orbit, its chapters under the finger, and the day of its last page. */
@Composable
internal fun CurrentPart(
    page: BookPage, settings: Settings, space: Space, about: () -> Unit, open: ((String) -> Unit)?, openAt: ((String, Long) -> Unit)?,
) = InTheLightOf(page.report.id, settings.look) {
    val book = page.report
    val cursor = page.map?.let { rememberChapterCursor(it, book.id) }
    val read: (() -> Unit)? = if (book.onShelf && open != null) ({ open(book.id) }) else null
    val head: @Composable () -> Unit = {
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            // In a narrow column the title goes under the orbit, as on a phone.
            val beside = maxWidth >= 520.dp
            val size = if (beside) min(maxWidth * 0.52f, min(330.dp, space.figure)) else min(maxWidth, 330.dp)
            val picture: @Composable () -> Unit = {
                BookOrbit(
                    book.title, book.coverPath, book.percent, page.map, size, cursor = cursor, onCover = about, coverLabel = "О${NBSP}книге",
                    book = remember(book) { book.bare }
                )
            }
            if (beside) Beside(picture, 28.dp, Modifier, { BookTitle(book, Room.Wide, read, inside = true) }, { Link("О${NBSP}книге", open = about) })
            else Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                picture()
                Spacer(Modifier.height(6.dp))
                BookTitle(book, Room.Phone, read)
                Link("О${NBSP}книге", open = about)
            }
        }
    }
    Parts(
        Modifier.fillMaxWidth(), head,
        { if (page.map != null && cursor != null) Chapters(settings, page.map, cursor, book, open != null, openAt, if (space.wide) 0.dp else space.side) },
        { if (page.left > 0) Forecast(page.left, page.pace, page.ofBook, settings.dailyGoal, book.days, page.today, book = book.id) },
        last = true,
    )
}

/** What was read before days were counted: the time, and the books as a pile with the height it would have on paper. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BeforePart(all: ReadingReport, state: StatsState, settings: Settings, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth()) {
        val words = all.words.toLong()
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Figures(if (state.byWords) wordsParts(words) else durationParts(all.seconds), 78, 320.dp, Modifier.alignByBaseline(), color = LocalInks.current.large)
            Text(
                if (state.byWords) "за${NBSP}всё${NBSP}время" else "чтения за${NBSP}всё${NBSP}время", Modifier.alignByBaseline(),
                style = MaterialTheme.typography.bodyLarge, color = LocalInks.current.quiet
            )
        }
        Facts(otherText(state.byWords, all.seconds, words, toldSpeed(all.seconds, all.wordsPerMinute)))
        Spacer(Modifier.height(18.dp))
        Pile(state, settings, all, large = true)
    }
}

/** Not a single minute yet: the picture beside these words shows what will be here. */
@Composable
internal fun NothingYet(show: () -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth()) {
        Text("Здесь появится ваше чтение", Modifier.semantics { heading() }, style = figureStyle(40))
        Spacer(Modifier.height(8.dp))
        Remark("Откройте книгу. Время, слова и${NBSP}скорость посчитаются сами, по${NBSP}дням и${NBSP}часам.", Modifier.widthIn(max = 480.dp))
        Spacer(Modifier.height(18.dp))
        MainButton("Посмотреть на${NBSP}примере", action = show)
    }
}
