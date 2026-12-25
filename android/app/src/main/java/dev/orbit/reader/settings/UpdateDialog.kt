package dev.orbit.reader.settings

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.UpdateInfo
import dev.orbit.reader.data.Fetched
import dev.orbit.reader.data.Updates
import dev.orbit.reader.data.fetchedTold
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Question
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t

/** A new version from the word that there is one to the installer of the system: everything happens in this one dialog. */
@Composable
fun UpdateDialog(updates: Updates) {
    val found = updates.offered ?: return
    val file = updates.fetched
    val coming = file is Fetched.Coming
    val words = sayLetters(15.5f, FontWeight.Medium, 22f)
    // One dialog that changes, not one after the other.
    Question(
        when (file) {
            null -> t("app.charts.update.found", "version" to found.version)
            is Fetched.Coming -> t("app.charts.update.coming", "version" to found.version)
            is Fetched.Ready -> t("app.charts.update.ready", "version" to found.version)
            is Fetched.Failed -> t("app.charts.update.failed")
        },
        when (file) {
            null -> t("app.charts.update.get.button")
            is Fetched.Coming -> t("app.charts.update.hide.button")
            is Fetched.Ready -> t("app.charts.update.install.button")
            is Fetched.Failed -> t("app.charts.update.again.button")
        },
        if (coming) updates::later else updates::update, updates::later, no = if (coming) null else t("app.charts.update.later.button"),
        more = if (coming) ({ PlainButton(t("app.charts.update.stop.button"), colour = { quiet }) { updates.stop() } }) else null
    ) {
        when (file) {
            null -> {
                Words(t("app.charts.update.now", "version" to updates.version), words)
                News(found)
                // Not beside the two answers: on a small phone three of them have no room in one line.
                PlainButton(t("app.charts.update.skip.button"), Modifier.padding(top = 8.dp).offset(x = (-14).dp), colour = { if (eink) text else soft }) { updates.skip() }
            }
            is Fetched.Coming -> {
                Words(if (file.got == 0L) t("app.charts.update.asking") else fetchedTold(file.got, file.whole), words)
                Way(if (file.whole > 0) file.got.toFloat() / file.whole else 0f)
                Words(t("app.charts.update.coming.about"), words) { quiet }
            }
            is Fetched.Ready -> Words(t("app.charts.update.ready.about"), words)
            is Fetched.Failed -> {
                Words(file.why, words)
                PlainButton(t("app.charts.update.page.button"), Modifier.padding(top = 8.dp).offset(x = (-14).dp), colour = { if (eink) text else soft }) {
                    updates.later()
                    updates.open(found)
                }
            }
        }
    }
}

@Composable
private fun News(found: UpdateInfo) {
    val notes = remember(found) { plainNotes(found.notes) }
    if (notes.isNotEmpty()) Words(notes, sayLetters(15.5f, FontWeight.Medium, 22f), Modifier.padding(top = 14.dp)) { quiet }
}

/** How much of the file is here: the lamp runs along a line. */
@Composable
private fun Way(share: Float) {
    val look = LocalLook.current
    Spacer(Modifier.padding(top = 14.dp, bottom = 16.dp).fillMaxWidth().height(14.dp).drawBehind {
        val c = look.now
        val y = size.height / 2
        val end = 5.dp.toPx()
        val at = end + (size.width - 2 * end) * share.coerceIn(0f, 1f)
        drawLine(c.faint(if (c.eink) 1f else 0.35f), Offset(end, y), Offset(size.width - end, y), 1.5.dp.toPx(), StrokeCap.Round)
        drawLine(c.lamp, Offset(end, y), Offset(at, y), 3.dp.toPx(), StrokeCap.Round)
        drawCircle(c.lamp, end, Offset(at, y))
    })
}

/** The notes of a release as words: they are written with the marks of Markdown, and nobody reads more than a screen of them here. */
internal fun plainNotes(notes: String): String = notes.trim().lines().joinToString("\n") { line ->
    line.trimEnd().replace(Regex("^\\s*#+\\s*"), "").replace(Regex("^(\\s*)[-*]\\s+"), "$1– ").replace(Regex("\\*\\*(.+?)\\*\\*"), "$1").replace("`", "")
}.replace(Regex("\n{3,}"), "\n\n").let { if (it.length <= NOTES) it else it.take(NOTES).substringBeforeLast(' ') + "…" }

private const val NOTES = 1500
