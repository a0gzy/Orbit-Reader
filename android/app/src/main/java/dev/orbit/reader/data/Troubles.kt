package dev.orbit.reader.data

import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.OrbitException
import dev.orbit.reader.core.Said
import dev.orbit.reader.say.ofCore
import dev.orbit.reader.say.t

// What the core says in codes, in the words of the app. Plain, without Android.

/** The forms of the name of a cloud, for the holes {name} {in} {from} {to} {service} of a sentence. */
internal fun named(kind: CloudKind): Array<Pair<String, Any>> = when (kind) {
    CloudKind.DROPBOX -> arrayOf(
        "name" to t("cloud.name.dropbox"), "in" to t("cloud.name.dropbox.in"), "from" to t("cloud.name.dropbox.from"), "to" to t("cloud.name.dropbox.to"),
        "service" to t("cloud.name.dropbox.service"),
    )
    CloudKind.DRIVE -> arrayOf(
        "name" to t("cloud.name.drive"), "in" to t("cloud.name.drive.in"), "from" to t("cloud.name.drive.from"), "to" to t("cloud.name.drive.to"),
        "service" to t("cloud.name.drive.service"),
    )
}

/** "в Dropbox", "в Google Диске", or "в облаках" where both are meant. */
internal fun inClouds(kinds: Collection<CloudKind>): String = when {
    kinds.toSet().size > 1 -> t("cloud.both.in")
    kinds.firstOrNull() == CloudKind.DRIVE -> t("cloud.name.drive.in")
    else -> t("cloud.name.dropbox.in")
}

/** What the page about them is called: "Dropbox", "Google Диск", or "Облака". */
internal fun cloudsName(kinds: Collection<CloudKind>): String = when {
    kinds.toSet().size != 1 -> t("app.cloud.all")
    kinds.first() == CloudKind.DRIVE -> t("cloud.name.drive")
    else -> t("cloud.name.dropbox")
}

/** The cloud that a trouble or a line of the journal is about, if it is about one. */
internal val Said.cloud: CloudKind?
    get() = when (with["cloud"]) {
        "dropbox" -> CloudKind.DROPBOX
        "drive" -> CloudKind.DRIVE
        else -> null
    }

/** The sentence for what the core says. Its own values go first: in two sentences {name} is the name of a file. */
fun told(said: Said): String = ofCore(said.code, said.with.toList() + said.cloud?.let(::named).orEmpty())

/** Why something did not work, for the screen. */
fun told(error: Throwable): String = when (error) {
    is OrbitException.Trouble -> told(error.said)
    is OrbitException.NoNumber -> t("app.cloud.no.number")
    else -> error.message ?: error.toString()
}

/** The code of the core behind an error, null for one that is not from there. */
internal val Throwable.code: String? get() = (this as? OrbitException.Trouble)?.said?.code
