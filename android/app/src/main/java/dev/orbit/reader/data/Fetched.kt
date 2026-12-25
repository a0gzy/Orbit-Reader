package dev.orbit.reader.data

import dev.orbit.reader.say.Say
import dev.orbit.reader.say.t
import java.io.File
import java.util.Locale

/** The file of a new version on its way onto this device. */
sealed interface Fetched {
    /** So many bytes are here; `whole` is 0 as long as nobody has said how many there are. */
    data class Coming(val got: Long, val whole: Long) : Fetched
    /** It is here and may be installed. */
    data class Ready(val file: File) : Fetched
    /** It did not come, or it must not be installed. Kept is what has happened and no sentence, for the language may change meanwhile. `said`: what belongs into the sentence. */
    data class Failed(val fault: Fault, val said: String = "") : Fetched {
        /** What nobody has foreseen is told as it came. */
        constructor(said: String) : this(Fault.Other, said)

        /** The words for it, made when somebody looks. */
        val why: String
            get() = when (fault) {
                Fault.Offline -> t("app.charts.update.fault.offline")
                Fault.Full -> t("app.charts.update.fault.full")
                Fault.BrokenOff -> t("app.charts.update.fault.broken.off")
                Fault.Damaged -> t("app.charts.update.fault.damaged")
                Fault.NotThere -> t("app.charts.update.fault.not.there")
                Fault.Refused -> t("app.charts.update.fault.refused", "status" to said)
                Fault.NotSaved -> t("app.charts.update.fault.not.saved")
                Fault.NotOpened -> t("app.charts.update.fault.not.opened", "why" to said)
                Fault.OtherApp -> t("app.charts.update.fault.other.app")
                Fault.NotNewer -> t("app.charts.update.fault.not.newer")
                Fault.OtherKey -> t("app.charts.update.fault.other.key")
                Fault.Other -> said
            }
    }
}

/** What can go wrong between GitHub and the installer of the system. */
enum class Fault {
    Offline,
    /** No room on this device. */
    Full,
    BrokenOff, Damaged, NotThere,
    /** GitHub has answered with an error; `said` is its number. */
    Refused,
    NotSaved,
    /** The installer of the system did not open; `said` is why. */
    NotOpened,
    OtherApp, NotNewer, OtherKey, Other,
}

/** What the file of a release is called; .github/workflows/release.yml gives it this name. */
internal fun releaseFile(version: String): String = "OrbitReader-$version.apk"

/** "5,2 из 21,8 МБ", and "5,2 МБ" as long as nobody knows how much it will be. */
internal fun fetchedTold(got: Long, whole: Long): String {
    // Always with its tenth, unlike decimal(): the words would jump while the number grows.
    fun megabytes(bytes: Long): String = String.format(Locale.forLanguageTag(Say.language.tag), "%.1f", bytes / 1_000_000.0)
    return if (whole > 0) t("app.charts.update.got.of", "got" to megabytes(got), "whole" to megabytes(whole)) else t("app.charts.update.got", "got" to megabytes(got))
}
