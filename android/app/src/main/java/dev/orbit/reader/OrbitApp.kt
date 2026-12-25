package dev.orbit.reader

import android.app.Application
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Speech
import dev.orbit.reader.library.CloudBooks
import dev.orbit.reader.library.LibraryState
import dev.orbit.reader.library.Renewal
import dev.orbit.reader.look.Tints
import dev.orbit.reader.reader.Fonts
import dev.orbit.reader.say.Language
import java.io.File
import kotlinx.coroutines.MainScope

class OrbitApp : Application() {
    /** The library of this device; a failure to open it is shown, not hidden. */
    val library: Result<OrbitLibrary> by lazy {
        runCatching {
            Speech.names()
            OrbitLibrary.open(File(filesDir, LIBRARY).absolutePath, installation(), installedAt().toULong())
        }
    }

    /**
     * A mark of this very installation, kept where backups do not reach: a
     * library copied to another device is told from the original by it, and
     * the two then count their reading apart. Empty when it cannot be kept.
     */
    private fun installation(): String = runCatching {
        val file = File(noBackupFilesDir, "installation")
        val kept = if (file.isFile) file.readText().trim() else ""
        kept.ifEmpty { java.util.UUID.randomUUID().toString().also(file::writeText) }
    }.getOrDefault("")

    /** When the app first came to this device, in seconds; 0 when the system does not say. */
    private fun installedAt(): Long =
        runCatching { packageManager.getPackageInfo(packageName, 0).firstInstallTime / 1000 }.getOrDefault(0)

    val settings: Settings by lazy { Settings(this) }

    val cloud: Cloud by lazy { Cloud(this) { library.getOrNull() } }

    val updates: dev.orbit.reader.data.Updates by lazy { dev.orbit.reader.data.Updates(this, settings) }

    /** The colours of all books. */
    val tints: Tints by lazy { Tints(this) }

    /** What the pages of the app share; it outlives them, see [LibraryState]. */
    val program: Result<Program> by lazy {
        library.map { Program(LibraryState(it, settings, cloud, tints, CloudBooks(this, it, cloud)), settings, cloud, updates, tints, Renewal(this, it, BuildConfig.VERSION_NAME), MainScope()) }
    }

    override fun onCreate() {
        super.onCreate()
        // Whoever had the app before it could speak other languages goes on in Russian until he chooses; everybody else is spoken to as the system speaks.
        if (!settings.languageKnown) settings.language = if (File(filesDir, LIBRARY).exists()) Language.Ru.code else ""
        Speech.begin(settings)
        Fonts.prepare(this)
    }

    private companion object {
        const val LIBRARY = "library"
    }
}
