package dev.orbit.reader.library

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters

/** Everything that can be done with a book, in the order in which one wants it. */
internal fun menuOf(book: Book, hands: Hands): List<Line> = buildList {
    if (book.here) {
        add(Line("Читать", Signs.BOOK) { hands.read(book, null) })
        add(Line("О книге", Signs.STATS, hint = "Время, главы, дни чтения") { hands.about(book) })
        add(Line("Информация", Signs.PEN, hint = "Название, серия, теги, оценка") { hands.edit(book) })
        add(Line(if (book.liked) "Убрать из избранного" else "В избранное", Signs.HEART) { hands.like(book) })
        hands.upload?.let { send -> add(Line("Сохранить в Dropbox", Signs.SEND) { send(book) }) }
        add(Line("Убрать с полки", Signs.TRASH, apart = true, wrong = true) { hands.remove(book) })
    } else {
        add(Line("Скачать и читать", Signs.BOOK, hint = lengthOf(book).ifEmpty { null }) { hands.fetch(book, true) })
        add(Line("Только скачать", Signs.FETCH) { hands.fetch(book, false) })
        add(Line("Все файлы в Dropbox", Signs.CLOUD) { hands.dropbox() })
        add(Line("Убрать с полки", Signs.TRASH, apart = true, wrong = true, hint = "Файл останется в Dropbox") { hands.remove(book) })
    }
}

/** The menu of a book beside the place where a finger rested on it: `at` in pixels of the window. */
@Composable
fun BookMenu(book: Book, at: Rect, hands: Hands, close: () -> Unit) = Menu(at, close, menuOf(book, hands)) {
    Column(Modifier.padding(start = 18.dp, end = 18.dp, top = 10.dp, bottom = 6.dp)) {
        Words(book.name, titleLetters(19f, FontWeight.Medium, 23f), maxLines = 2) { title }
        if (book.author.isNotEmpty()) Words(book.author, sayLetters(13.5f), Modifier.padding(top = 2.dp), maxLines = 1) { quiet }
    }
}
