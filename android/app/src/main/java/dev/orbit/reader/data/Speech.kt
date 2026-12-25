package dev.orbit.reader.data

import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.os.LocaleList
import dev.orbit.reader.core.Names
import dev.orbit.reader.core.speak
import dev.orbit.reader.say.Language
import dev.orbit.reader.say.Say
import dev.orbit.reader.say.t
import java.util.Locale

/** The language of the app: the one that was chosen, otherwise the first one of the system that is there. */
internal object Speech {
    private fun system(): List<String> = Resources.getSystem().configuration.locales.let { all -> List(all.size()) { all[it].toLanguageTag() } }

    /** Before the first word is said, and once more when the activity is made anew: somebody has chosen another one, here or in the system. */
    fun begin(settings: Settings) {
        Say.language = Language.by(settings.language) ?: Language.ofSystem(system())
    }

    /** The names that no book has written: the core puts them into contents, bookmarks and reports. */
    fun names() = speak(
        Names(
            chapter = t("app.names.chapter"), part = t("app.names.part"), notes = t("app.names.notes"), comments = t("app.names.comments"), text = t("app.names.text"),
            beginning = t("app.names.beginning"), noAuthor = t("app.names.author.none"), favorites = t("ui.group.favorites"), elsewhere = t("app.names.elsewhere"),
        )
    )

    /** What the system says inside of the app, as the menu over a selected text, is in the same language. Null when it is already. */
    fun dress(): Configuration? {
        val now = Resources.getSystem().configuration.locales
        if (!now.isEmpty && Language.by(now[0].language) == Say.language) return null
        // Nothing but the language: everything else comes from the screen as it is.
        return Configuration().apply { setLocales(LocaleList(Locale.forLanguageTag(Say.language.tag))) }
    }
}
