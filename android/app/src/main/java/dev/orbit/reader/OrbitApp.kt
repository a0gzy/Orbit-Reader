package dev.orbit.reader

import android.app.Application
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import java.io.File

class OrbitApp : Application() {
    /** The library of this device; a failure to open it is shown, not hidden. */
    val library: Result<OrbitLibrary> by lazy {
        runCatching { OrbitLibrary.open(File(filesDir, "library").absolutePath) }
    }

    val settings: Settings by lazy { Settings(this) }

    val cloud: Cloud by lazy { Cloud(this) { library.getOrNull() } }

    val updates: dev.orbit.reader.data.Updates by lazy { dev.orbit.reader.data.Updates(this, settings) }
}
