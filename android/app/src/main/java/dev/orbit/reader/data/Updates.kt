package dev.orbit.reader.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.UpdateInfo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.text.DateFormat
import java.util.Date

/**
 * New versions of the app on GitHub: checked at start at most twice a day
 * when the reader wants it, or by hand from the settings.
 */
class Updates(context: Context, private val settings: Settings) {
    private val app = context.applicationContext
    // Kept apart from the settings, so an export does not carry them.
    private val prefs = context.getSharedPreferences("updates", Context.MODE_PRIVATE)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    /** A newer release to tell about; null when there is none or it was put off. */
    var offered by mutableStateOf<UpdateInfo?>(null)
        private set
    /** The newest release found by the last check, even if skipped. */
    var latest by mutableStateOf<UpdateInfo?>(null)
        private set
    var checking by mutableStateOf(false)
        private set
    /** "Установлена последняя версия (12:40)" or the problem of the last check. */
    var status by mutableStateOf(prefs.getString(STATUS, null))
        private set

    val version: String get() = BuildConfig.VERSION_NAME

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
            val result = withContext(Dispatchers.IO) { runCatching { dev.orbit.reader.core.checkUpdate(version) } }
            checking = false
            val time = DateFormat.getTimeInstance(DateFormat.SHORT).format(Date())
            result.onSuccess { found ->
                prefs.edit().putLong(LAST, System.currentTimeMillis()).apply()
                latest = found
                status = if (found == null) "Установлена последняя версия ($time)" else "Доступна версия ${found.version} ($time)"
                val skipped = prefs.getString(SKIPPED, null)
                if (found != null && (manual || found.version != skipped)) offered = found
            }.onFailure { error ->
                status = "Не удалось проверить: ${error.message ?: error} ($time)"
            }
            prefs.edit().putString(STATUS, status).apply()
        }
    }

    /** "Позже": the dialog goes away until the next check. */
    fun later() {
        offered = null
    }

    /** "Пропустить": this version is not offered again at start. */
    fun skip() {
        offered?.let { prefs.edit().putString(SKIPPED, it.version).apply() }
        offered = null
    }

    /** Opens the release page (or the list of releases) in the browser. */
    fun open(info: UpdateInfo? = latest) {
        offered = null
        val url = info?.url ?: dev.orbit.reader.core.releasesPage()
        val view = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { app.startActivity(view) }
    }

    companion object {
        private const val LAST = "last_check"
        private const val SKIPPED = "skipped_version"
        private const val STATUS = "status"
        private const val INTERVAL = 12L * 60 * 60 * 1000
    }
}
