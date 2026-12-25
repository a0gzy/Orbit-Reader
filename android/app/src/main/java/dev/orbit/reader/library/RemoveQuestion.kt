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
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.data.inClouds
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.ground
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import dev.orbit.reader.settings.SwitchLamp

/**
 * Asked before a book leaves the shelf: hidden only, or taken off the device together with its pictures. It is closed before `act` is
 * called; `delete` tells which of both was chosen.
 */
@Composable
fun RemoveQuestion(book: Book, clouds: Set<CloudKind>, act: (delete: Boolean) -> Unit, close: () -> Unit) {
    var delete by rememberSaveable(book.id) { mutableStateOf(false) }
    Question(
        t("app.library.remove.ask"), if (delete) t("app.library.remove.delete.button") else t("app.library.remove.hide.button"), close = close,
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
                    Words(t("app.library.remove.device"), sayLetters(15.5f))
                    book.card?.let { Words(t("app.library.remove.device.frees", "size" to megabytes(it.size)), sayLetters(13.5f, FontWeight.Medium)) { quiet } }
                }
                Spacer(Modifier.width(12.dp))
                SwitchLamp(delete)
            }
            if (clouds.isNotEmpty()) Words(t("app.library.remove.cloud", "in" to inClouds(clouds)), letters) { quiet }
        }
    }
}

/** What will happen to the book. */
internal fun removalWords(name: String, delete: Boolean): String =
    if (delete) t("app.library.remove.delete", "title" to name) else t("app.library.remove.hide", "title" to name)
