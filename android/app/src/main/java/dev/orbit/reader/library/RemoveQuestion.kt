package dev.orbit.reader.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.settings.SwitchLamp
import dev.orbit.reader.stats.NBSP

/**
 * Asked before a book leaves the shelf: hidden only, or taken off the device together with its pictures. It is closed before `act` is
 * called; `delete` tells which of both was chosen.
 */
@Composable
fun RemoveQuestion(book: Book, act: (delete: Boolean) -> Unit, close: () -> Unit) {
    var delete by rememberSaveable(book.id) { mutableStateOf(false) }
    Question(
        "Убрать книгу с${NBSP}полки?", if (delete) "Удалить" else "Убрать", close = close,
        act = {
            close()
            act(delete)
        }
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            val letters = sayLetters(15.5f, FontWeight.Medium, 22f)
            Words(removalWords(book.name, delete), letters)
            val shape = RoundedCornerShape(16.dp)
            Row(
                Modifier
                    .fillMaxWidth()
                    .ground(shape) { if (eink) room else well.copy(alpha = 0.6f) }
                    .clip(shape)
                    .toggleable(delete, role = Role.Switch) { delete = it }
                    .heightIn(min = 60.dp)
                    .padding(start = 16.dp, end = 12.dp, top = 6.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(Modifier.weight(1f)) {
                    Words("Удалить с${NBSP}устройства", sayLetters(15.5f))
                    book.card?.let { Words("Освободится ${megabytes(it.size)}", sayLetters(13.5f, FontWeight.Medium)) { quiet } }
                }
                Spacer(Modifier.width(12.dp))
                SwitchLamp(delete)
            }
            Words("Файл в${NBSP}Dropbox не${NBSP}трогается", letters) { quiet }
        }
    }
}

/** What will happen to the book. */
internal fun removalWords(name: String, delete: Boolean): String =
    if (delete) "«$name» будет удалена с${NBSP}устройства вместе с${NBSP}картинками. Позиция и${NBSP}закладки сохранятся: если добавить или скачать " +
        "книгу снова, чтение продолжится с${NBSP}того${NBSP}же места."
    else "«$name» пропадёт с${NBSP}полки, но${NBSP}останется на${NBSP}устройстве: добавить или скачать её снова можно мгновенно, без${NBSP}интернета."
