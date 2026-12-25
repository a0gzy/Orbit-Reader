package dev.orbit.reader.library

import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePlace

/** A book that lies in these clouds: in Dropbox under its name, in Google Drive under an id. */
internal fun remote(name: String, here: String? = null, size: ULong = 1_000uL, vararg clouds: CloudKind = arrayOf(CloudKind.DROPBOX)): RemoteBook {
    val places = clouds.map { RemotePlace(it, if (it == CloudKind.DROPBOX) name else "id-$name", name, size, "r", null, "h", 0uL) }
    return RemoteBook(if (CloudKind.DROPBOX in clouds) name else "drive:id-$name", name, size, places, here)
}
