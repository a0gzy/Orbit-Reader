package dev.orbit.reader.data

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import androidx.core.content.pm.PackageInfoCompat
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.UpdateInfo
import dev.orbit.reader.core.releasesPage
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * New versions of the app on GitHub: checked at start at most twice a day when the reader wants it, or by hand from the settings. The file of
 * a release is fetched by the app itself, looked at and handed to the installer of the system, which asks once more and puts it over the old one.
 */
class Updates(context: Context, private val settings: Settings) {
    private val app = context.applicationContext
    // Kept apart from the settings, so an export does not carry them.
    private val prefs = context.getSharedPreferences("updates", Context.MODE_PRIVATE)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val folder = File(app.cacheDir, "updates")
    private var fetching: Job? = null

    /** Somebody looks at the app now; its page says so. From the background no window may be opened. */
    var inFront = false

    /** A newer release to tell about; null when there is none or it was put off. */
    var offered by mutableStateOf<UpdateInfo?>(null)
        private set
    /** The newest release found by the last check, even if skipped. */
    var latest by mutableStateOf<UpdateInfo?>(null)
        private set
    var checking by mutableStateOf(false)
        private set
    /** How far the file of [latest] is; null as long as nobody has asked for it. */
    var fetched by mutableStateOf<Fetched?>(null)
        private set
    /** What the last check has found, and when; null as long as there was none since this version runs. */
    var checked by mutableStateOf(Checked.read(prefs.getString(CHECKED, null)))
        private set

    init {
        // Up to 0.7.0 a finished sentence was kept in its place. Nobody has to read that: it is checked anew anyway.
        if (prefs.contains(STATUS)) prefs.edit().remove(STATUS).apply()
    }

    val version: String get() = BuildConfig.VERSION_NAME

    /** For trying an update: in debug builds a server in place of GitHub and the version it has, "http://127.0.0.1:8788/ 0.6.1". */
    private val testServer: Pair<String, String>?
        get() = if (!BuildConfig.DEBUG) null else prefs.getString(TEST, null)?.split(' ')?.takeIf { it.size == 2 }?.let { it[0] to it[1] }

    /** At start: a quiet check when it is on and the last one was long ago. */
    fun checkSoon() {
        if (!settings.checkUpdates) return
        val last = prefs.getLong(LAST, 0L)
        if (System.currentTimeMillis() - last < INTERVAL) return
        check(manual = false)
    }

    /** A check now; a manual one also shows a release the reader skipped before. */
    fun check(manual: Boolean) {
        if (checking) return
        checking = true
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { testServer?.let { UpdateInfo(it.second, it.first, "Test version") } ?: dev.orbit.reader.core.checkUpdate(version) } }
            checking = false
            val now = System.currentTimeMillis()
            result.onSuccess { found ->
                prefs.edit().putLong(LAST, now).apply()
                if (found?.version != latest?.version) stop()
                latest = found
                checked = if (found == null) Checked.Latest(now) else Checked.Newer(found.version, now)
                val skipped = prefs.getString(SKIPPED, null)
                if (found != null && (manual || found.version != skipped)) offered = found
            }.onFailure { error ->
                checked = Checked.Failed(told(error), now)
            }
            prefs.edit().putString(CHECKED, checked?.kept()).apply()
        }
    }

    /** Tells once more about the release that was found, with what is known about its file. */
    fun offer() {
        offered = latest
    }

    /** "Позже": the dialog goes away until the next check. What is on its way comes all the same. */
    fun later() {
        offered = null
    }

    /** "Пропустить": this version is not offered again at start. */
    fun skip() {
        offered?.let { prefs.edit().putString(SKIPPED, it.version).apply() }
        offered = null
        stop()
    }

    /** Brings the file of the release that was found, and installs it as soon as it is here. One that is here already is only installed. */
    fun update() {
        val found = latest ?: return
        when (val now = fetched) {
            is Fetched.Coming -> return
            is Fetched.Ready -> if (now.file.isFile) return install(now.file)
            else -> {}
        }
        fetched = Fetched.Coming(0, 0)
        val before = fetching
        fetching = scope.launch {
            // Two of them must not write into the same file.
            before?.join()
            fetched = try {
                Fetched.Ready(fetch(found.version))
            } catch (failure: Exception) {
                // Stopped by hand: then nobody wants to hear about it.
                ensureActive()
                failed(failure)
            }
            // Who has put the dialog away reads meanwhile: then it waits, and so it does while the app is in the background.
            if (inFront && offered != null) (fetched as? Fetched.Ready)?.let { install(it.file) }
        }
    }

    private suspend fun fetch(version: String): File = withContext(Dispatchers.IO) {
        val file = File(folder, releaseFile(version))
        // Files of older versions are of no use to anybody.
        folder.listFiles()?.filter { !it.name.startsWith(file.name) }?.forEach(File::delete)
        if (!file.isFile) {
            val where = testServer?.first ?: "${releasesPage()}/download/v$version/"
            download(where + file.name, file, "OrbitReader/${this@Updates.version}") { got, whole -> withContext(Dispatchers.Main) { fetched = Fetched.Coming(got, whole) } }
        }
        faultOf(file)?.let { fault ->
            file.delete()
            throw Trouble(fault)
        }
        file
    }

    /** What has come stays: the next try goes on from there. */
    fun stop() {
        fetching?.cancel()
        fetched = null
    }

    /** The installer of the system asks whether to update, the first time also whether this app may bring versions at all. */
    @Suppress("DEPRECATION")
    private fun install(file: File) {
        val at = FileProvider.getUriForFile(app, "${app.packageName}.updates", file)
        fun window(action: String) = Intent(action).setDataAndType(at, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
        runCatching {
            // Only the installer answers to this. Asked to show the file, file managers want to do it as well, and one has to choose first.
            try {
                app.startActivity(window(Intent.ACTION_INSTALL_PACKAGE))
            } catch (_: ActivityNotFoundException) {
                app.startActivity(window(Intent.ACTION_VIEW))
            }
        }.onFailure { fetched = Fetched.Failed(Fault.NotOpened, it.message ?: it.toString()) }
    }

    /** Why this file must not be installed; null when it is a newer version of this app, signed with the same key. Android would refuse others as well. */
    @Suppress("DEPRECATION")
    private fun faultOf(file: File): Fault? {
        val packages = app.packageManager
        // The newer way to ask for the signature gives nothing for files on some versions of Android.
        val new = packages.getPackageArchiveInfo(file.path, PackageManager.GET_SIGNATURES) ?: return Fault.Damaged
        val own = packages.getPackageInfo(app.packageName, PackageManager.GET_SIGNATURES)
        fun keys(of: PackageInfo) = of.signatures?.map { it.toCharsString() }?.toSet()
        return when {
            new.packageName != own.packageName -> Fault.OtherApp
            PackageInfoCompat.getLongVersionCode(new) <= PackageInfoCompat.getLongVersionCode(own) -> Fault.NotNewer
            keys(new) != null && keys(new) != keys(own) -> Fault.OtherKey
            else -> null
        }
    }

    /** Opens the release page (or the list of releases) in the browser. */
    fun open(info: UpdateInfo? = latest) {
        val url = info?.url ?: releasesPage()
        val view = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { app.startActivity(view) }
    }

    /** The version that runs for the first time after an update, once; null otherwise, on a fresh device too. */
    fun arrived(): String? {
        val before = prefs.getString(RAN, null)
        if (before == version) return null
        // The last check has found the version that runs now, and that is no news any more.
        prefs.edit().putString(RAN, version).remove(CHECKED).apply()
        checked = null
        scope.launch(Dispatchers.IO) { folder.listFiles()?.forEach(File::delete) }
        return version.takeIf { before != null }
    }

    companion object {
        private const val LAST = "last_check"
        private const val SKIPPED = "skipped_version"
        private const val CHECKED = "checked"
        /** The sentence of the versions up to 0.7.0. */
        private const val STATUS = "status"
        private const val TEST = "test_server"
        private const val RAN = "ran_version"
        private const val INTERVAL = 12L * 60 * 60 * 1000
    }
}
