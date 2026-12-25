package dev.orbit.reader.data

import dev.orbit.reader.say.t

/** What the last look for a new version has found, and when that was. A state and no sentence: the words are made when somebody looks, see [checkedTold]. Plain, without Android. */
sealed interface Checked {
    val at: Long

    /** The version that runs is the newest one. */
    data class Latest(override val at: Long) : Checked
    data class Newer(val version: String, override val at: Long) : Checked
    /** Nobody could tell. `why` is said as it came. */
    data class Failed(val why: String, override val at: Long) : Checked

    /** As it outlives the program: "Latest|1766560800000", "Newer|1766560800000|0.7.1". These names are kept in the preferences: do not change them. */
    fun kept(): String = when (this) {
        is Latest -> "$LATEST|$at"
        is Newer -> "$NEWER|$at|$version"
        is Failed -> "$FAILED|$at|$why"
    }

    companion object {
        private const val LATEST = "Latest"
        private const val NEWER = "Newer"
        private const val FAILED = "Failed"

        /** What [kept] has written. Null for nothing, and for what nobody can read: it is checked anew anyway. */
        fun read(kept: String?): Checked? {
            // The last part may hold any signs, a line more of them too: nobody knows what a failure says.
            val parts = kept?.split('|', limit = 3) ?: return null
            val at = parts.getOrNull(1)?.toLongOrNull()?.takeIf { it > 0 } ?: return null
            val more = parts.getOrNull(2)?.ifBlank { null }
            return when (parts[0]) {
                LATEST -> Latest(at).takeIf { more == null }
                NEWER -> more?.let { Newer(it, at) }
                FAILED -> more?.let { Failed(it, at) }
                else -> null
            }
        }
    }
}

/** "Установлена последняя версия (12:40)", or what else was found. */
internal fun checkedTold(checked: Checked): String = when (checked) {
    is Checked.Latest -> t("app.charts.update.latest", "time" to clock(checked.at))
    is Checked.Newer -> t("app.charts.update.newer", "version" to checked.version, "time" to clock(checked.at))
    is Checked.Failed -> t("app.charts.update.unknown", "why" to checked.why, "time" to clock(checked.at))
}
