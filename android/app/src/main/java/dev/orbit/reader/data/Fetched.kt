package dev.orbit.reader.data

import java.io.File
import java.util.Locale

/** The file of a new version on its way onto this device. */
sealed interface Fetched {
    /** So many bytes are here; `whole` is 0 as long as nobody has said how many there are. */
    data class Coming(val got: Long, val whole: Long) : Fetched
    /** It is here and may be installed. */
    data class Ready(val file: File) : Fetched
    data class Failed(val why: String) : Fetched
}

/** What the file of a release is called; .github/workflows/release.yml gives it this name. */
internal fun releaseFile(version: String): String = "OrbitReader-$version.apk"

/** "5,2 из 21,8 МБ", and "5,2 МБ" as long as nobody knows how much it will be. */
internal fun fetchedTold(got: Long, whole: Long): String {
    fun megabytes(bytes: Long): String = String.format(Locale.ROOT, "%.1f", bytes / 1_000_000.0).replace('.', ',')
    return if (whole > 0) "${megabytes(got)} из\u00A0${megabytes(whole)}\u00A0МБ" else "${megabytes(got)}\u00A0МБ"
}
