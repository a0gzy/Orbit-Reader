package dev.orbit.reader.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import dev.orbit.reader.data.Settings
import dev.orbit.reader.look.Drawer
import dev.orbit.reader.look.Field
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.RoundButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.say.t

// Names that are shown differently in all books: "Санни" as "Sunny". They are kept as lines "было = стало", as they always were; here they
// stand as pairs of fields.

/** "было = стало" lines, without blanks and comments. */
fun parseReplacements(text: String): List<Pair<String, String>> =
    text.lines().mapNotNull { line ->
        val (from, to) = line.split('=', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
        val key = from.trim()
        if (key.isEmpty() || key.startsWith("#")) null else key to to.trim()
    }

/** One line of the editor. `kept`: it came from the settings, where an empty right side is meant: the word is left out. */
internal data class NameRow(val from: String, val to: String, val kept: Boolean = false)

/** All names, and the lines that are none: comments of somebody who wrote them by hand are not lost. */
internal data class NameList(val rows: List<NameRow>, val other: List<String>) {
    /** As it is kept: a pair that is only half written waits until it is whole. */
    fun write(): String {
        val whole = rows.filter { it.from.isNotBlank() && (it.to.isNotBlank() || it.kept) }.map { "${it.from.trim()} = ${it.to.trim()}" }
        return (whole + other).joinToString("\n")
    }

    /** What is typed into a field; several lines or a whole pair pasted into it become rows of their own. */
    fun typed(at: Int, left: Boolean, text: String): NameList {
        if ('\n' in text.trim() || '=' in text) {
            val pasted = parseReplacements(text).map { NameRow(it.first, it.second) }
            if (pasted.isNotEmpty()) return copy(rows = rows.take(at) + pasted + rows.drop(at + 1))
        }
        val clean = text.replace("\n", " ").replace("=", "")
        return copy(rows = rows.mapIndexed { index, row -> if (index != at) row else if (left) row.copy(from = clean) else row.copy(to = clean, kept = false) })
    }

    companion object {
        fun read(text: String): NameList {
            val other = text.lines().filter { line -> line.isNotBlank() && parseReplacements(line).isEmpty() }
            return NameList(parseReplacements(text).map { NameRow(it.first, it.second, kept = true) }, other)
        }
    }
}

/**
 * The names while somebody writes them. They go to the settings only when something was typed, and give way to names that came there from
 * elsewhere meanwhile, with a file or out of Dropbox: what was read once and never touched must not come back over them.
 */
@Stable
internal class NamesDraft(kept: String) {
    var list by mutableStateOf(NameList.read(kept))
        private set
    /** What the settings held when they were read or written last. */
    private var known = kept
    private var typed = false

    fun type(to: NameList) {
        list = to
        typed = true
    }

    /** The settings hold this now. */
    fun seen(now: String) {
        if (now == known) return
        known = now
        typed = false
        list = NameList.read(now)
    }

    /** What has to be written, or null when there is nothing new. */
    fun taken(): String? {
        if (!typed) return null
        typed = false
        val now = list.write()
        if (now == known) return null
        known = now
        return now
    }
}

/** The names of the settings to be written on. `atOnce`: kept with every letter; otherwise when they are left, or somebody asks for them. */
@Composable
internal fun rememberNames(settings: Settings, atOnce: Boolean): Names {
    val names = remember(settings, atOnce) { Names(settings, atOnce) }
    val now = settings.replacements
    SideEffect { names.draft.seen(now) }
    DisposableEffect(names) { onDispose { names.keep() } }
    return names
}

@Stable
internal class Names(private val settings: Settings, private val atOnce: Boolean) {
    val draft = NamesDraft(settings.replacements)

    fun type(to: NameList) {
        draft.type(to)
        if (atOnce) keep()
    }

    fun keep() {
        // Something else may have come in this very moment: that counts.
        draft.seen(settings.replacements)
        draft.taken()?.let { settings.replacements = it }
    }
}

/** The pairs under each other; a press puts an empty one at the end. */
@Composable
internal fun NamesEditor(names: NameList, change: (NameList) -> Unit, modifier: Modifier = Modifier) {
    // A new pair is there to be typed: its first field has the keyboard at once.
    var fresh by remember { mutableIntStateOf(-1) }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        names.rows.forEachIndexed { at, row ->
            val focus = remember { FocusRequester() }
            if (at == fresh) LaunchedEffect(at) {
                focus.requestFocus()
                fresh = -1
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                val options = KeyboardOptions(capitalization = KeyboardCapitalization.Words)
                Field(row.from, { change(names.typed(at, true, it)) }, Modifier.weight(1f).focusRequester(focus), hint = t("app.settings.names.from.hint"), options = options, high = 46f)
                Sign(Signs.ARROW, Modifier.padding(horizontal = 9.dp), size = 18.dp)
                Field(row.to, { change(names.typed(at, false, it)) }, Modifier.weight(1f), hint = t("app.settings.names.to.hint"), options = options, high = 46f)
                RoundButton(Signs.CROSS, t("app.settings.names.remove.spoken", "name" to row.from), size = 44.dp, signSize = 18.dp) { change(names.copy(rows = names.rows.filterIndexed { index, _ -> index != at })) }
            }
        }
        if (names.rows.none { it.from.isBlank() && it.to.isBlank() }) PlainButton(t("app.settings.names.add.button"), Modifier.offset(x = (-14).dp), sign = Signs.PLUS) {
            fresh = names.rows.size
            change(names.copy(rows = names.rows + NameRow("", "")))
        }
    }
}

/**
 * The names among the other settings. They are written as soon as a pair is whole; over an open book only when somebody leaves them, or the
 * page would be laid out anew with every letter.
 */
@Composable
internal fun NamesControls(names: Names) {
    Column {
        Hint(t("app.settings.names.hint"))
        Spacer(Modifier.height(12.dp))
        NamesEditor(names.draft.list, names::type)
    }
}

/** The names over an open book. */
@Composable
fun NamesDialog(settings: Settings, close: () -> Unit) = Drawer(t("app.settings.names.title"), close) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 12.dp, bottom = 24.dp)) { NamesControls(rememberNames(settings, atOnce = false)) }
}
