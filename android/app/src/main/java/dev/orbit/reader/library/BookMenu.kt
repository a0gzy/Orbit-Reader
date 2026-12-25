package dev.orbit.reader.library

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.inClouds
import dev.orbit.reader.data.named as forms
import dev.orbit.reader.look.Line
import dev.orbit.reader.look.Menu
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.titleLetters
import dev.orbit.reader.say.t

/** Everything that can be done with a book, in the order in which one wants it. */
internal fun menuOf(book: Book, hands: Hands): List<Line> = buildList {
    if (book.here) {
        add(Line(t("ui.read"), Signs.BOOK) { hands.read(book, null) })
        add(Line(t("ui.about"), Signs.STATS, hint = t("app.library.menu.about.hint")) { hands.about(book) })
        add(Line(t("app.library.menu.info"), Signs.PEN, hint = t("app.library.menu.info.hint")) { hands.edit(book) })
        add(Line(t("ui.edition.pick"), Signs.BOOK) { hands.update(book, false) })
        if (dev.orbit.reader.core.CloudKind.DROPBOX in hands.clouds) {
            add(Line(t(if (hands.hasUpdate(book)) "ui.edition.available" else "ui.edition.fetch"), Signs.FETCH) { hands.update(book, true) })
        }
        add(Line(if (book.liked) t("ui.favorite.off") else t("ui.favorite.on"), Signs.HEART) { hands.like(book) })
        for (shore in hands.shores(book)) add(Line(t("app.library.menu.upload", *forms(shore)), Signs.SEND) { hands.upload(book, shore) })
        add(Line(t("app.library.menu.remove"), Signs.TRASH, apart = true, wrong = true) { hands.remove(book) })
    } else {
        add(Line(t("app.library.menu.fetch.read"), Signs.BOOK, hint = lengthOf(book).ifEmpty { null }) { hands.fetch(book, true) })
        add(Line(t("app.library.menu.fetch"), Signs.FETCH) { hands.fetch(book, false) })
        add(Line(t("app.library.menu.files", "in" to inClouds(hands.clouds)), Signs.CLOUD) { hands.toClouds() })
        add(Line(t("app.library.menu.remove"), Signs.TRASH, apart = true, wrong = true, hint = t("app.library.menu.remove.cloud.hint", "in" to inClouds(book.file?.clouds.orEmpty()))) { hands.remove(book) })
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
