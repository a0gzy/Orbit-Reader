package dev.orbit.reader.say

/** A language in which the app can speak. Portuguese is that of Brazil, Chinese has the simplified letters. In the order in which they are offered, that of `books.languages`. */
enum class Language {
    Ru, En, De, Es, Fr, Pt, Zh;

    /** The name of its folder, and how the preferences call it. */
    val code: String = name.lowercase()

    /** As Android knows it. */
    val tag: String
        get() = when (this) {
            Pt -> "pt-BR"
            Zh -> "zh-CN"
            else -> code
        }

    /** As it calls itself, the same in every language. */
    val title: String get() = pick("books.languages", ordinal)

    /** It has words of its own, and they may be shown to everybody: Chinese waits until its pictures are right. */
    val offered: Boolean get() = this != Zh && Say.has(this)

    companion object {
        fun by(code: String?): Language? = entries.firstOrNull { it.code == code }

        /** The language that Android calls by this name, "pt-PT" or "zh-Hans-CN". Whoever reads the traditional letters is not served with the simplified ones. */
        private fun of(tag: String): Language? {
            val parts = tag.lowercase().split('-', '_')
            val language = by(parts.first())
            return language.takeIf { it != Zh || parts.none { part -> part in listOf("hant", "tw", "hk", "mo") } }
        }

        /** The first of the languages of the system that is there, otherwise English. */
        fun ofSystem(tags: List<String>, there: (Language) -> Boolean = Language::offered): Language = tags.firstNotNullOfOrNull { tag -> of(tag)?.takeIf(there) } ?: En
    }
}
