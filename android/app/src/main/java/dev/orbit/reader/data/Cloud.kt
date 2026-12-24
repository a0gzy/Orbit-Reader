package dev.orbit.reader.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.CloudConfig
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.PlaceLeft
import dev.orbit.reader.core.SyncReport
import dev.orbit.reader.core.dropboxOffline
import dev.orbit.reader.core.dropboxSignedOut
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.security.KeyStore
import java.text.DateFormat
import java.util.Date
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The Dropbox refresh token, encrypted with a key that never leaves the
 * Android Keystore. A copy of the app data on another device (a backup) holds
 * only ciphertext it cannot read; the reader then simply signs in again.
 */
private class TokenVault(context: Context) {
    private val prefs = context.getSharedPreferences("cloud_secret", Context.MODE_PRIVATE)

    /** `getKey` and not `getEntry`: the latter hides every trouble behind a null. */
    private fun existing(): SecretKey? =
        KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.getKey(ALIAS, null) as? SecretKey

    /** For a new sign-in, in place of the old key: that may be lost, or there and no longer working. */
    private fun freshKey(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        )
        return generator.generateKey()
    }

    /** A sign-in is kept here, whether or not this device can read it. */
    val holds: Boolean get() = prefs.contains(TOKEN)

    /**
     * Null when there is nothing this device can ever read. Throws while the Keystore
     * does not answer: that passes, and must not look like a sign-out.
     */
    fun read(): String? {
        val stored = prefs.getString(TOKEN, null) ?: return null
        // Never a new key here: it would take the place of the one the token is sealed with.
        val key = existing() ?: return null
        return try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, raw, 0, 12))
            String(cipher.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8)
        } catch (_: AEADBadTagException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }
    }

    fun write(token: String?) {
        if (token == null) {
            prefs.edit().remove(TOKEN).apply()
            return
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, freshKey())
        val sealed = cipher.iv + cipher.doFinal(token.toByteArray(Charsets.UTF_8))
        prefs.edit().putString(TOKEN, Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
    }

    companion object {
        private const val ALIAS = "orbit-dropbox"
        private const val TOKEN = "refresh_token"
    }
}

/**
 * Dropbox for this device: where the books are, the sign-in, and the
 * exchange of positions with the other devices and Moon+ Reader.
 */
class Cloud(context: Context, private val library: () -> OrbitLibrary?) {
    private val app = context.applicationContext
    private val prefs = context.getSharedPreferences("cloud", Context.MODE_PRIVATE)
    private val vault = TokenVault(context)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val running = Mutex()
    private var pending: Job? = null
    private var queued = false

    var appKey by mutableStateOf(prefs.getString(APP_KEY, null) ?: BuildConfig.DROPBOX_APP_KEY)
        private set
    var root by mutableStateOf(prefs.getString(ROOT, null) ?: "/Apps/Books")
        private set
    /** A local stand-in for Dropbox; only in debug builds, only on this device. */
    var testServer by mutableStateOf(if (BuildConfig.DEBUG) prefs.getString(TEST, "").orEmpty() else "")
        private set
    var autoSync by mutableStateOf(prefs.getBoolean(AUTO, true))
        private set
    /** Exchange positions with Moon+ Reader through its .po files in Dropbox. */
    var moonSync by mutableStateOf(prefs.getBoolean(MOON, true))
        private set

    fun setMoon(on: Boolean) {
        moonSync = on
        prefs.edit().putBoolean(MOON, on).apply()
    }
    var signedIn by mutableStateOf(readable())
        private set

    /** Whether there is a sign-in to use; also while the Keystore does not answer. */
    private fun readable() = runCatching { vault.read() }.fold({ it != null }, { true })

    /** Dropbox no longer accepts the sign-in of this device: only a new one helps. */
    var refused by mutableStateOf(false)
        private set
    private val refusal by lazy { dropboxSignedOut() }
    private val silence by lazy { dropboxOffline() }

    /** A round is going on now. */
    var syncing by mutableStateOf(false)
        private set
    /** "Синхронизировано в 12:40" or the problem of the last round. */
    var status by mutableStateOf(prefs.getString(STATUS, null)?.let { it + dayOf(prefs.getLong(STATUS_AT, 0)) })
        private set

    /** ", 21.12.2026" when that was not today: the status itself tells only the time. */
    private fun dayOf(moment: Long): String {
        val day = DateFormat.getDateInstance(DateFormat.SHORT)
        val then = day.format(Date(moment))
        return if (moment == 0L || then == day.format(Date())) "" else ", $then"
    }
    /** Messages of recent rounds, newest first. */
    var log by mutableStateOf<List<String>>(emptyList())
        private set

    init {
        if (!signedIn && vault.holds) note("Сохранённый вход в Dropbox на этом устройстве не читается, войдите заново")
    }

    /** For the statistics: whether what was read on the other devices is in them; null without Dropbox. */
    val exchange: String?
        get() = when {
            !signedIn -> null
            syncing -> "Сверяемся с другими устройствами…"
            trouble.isNotEmpty() -> "$status. Чтение с других устройств может быть неполным."
            else -> status
        }
    /** Bumped after each round that changed positions, with the books moved. */
    var moved by mutableStateOf<Pair<Int, List<String>>>(0 to emptyList())
        private set
    /**
     * Where this device was in books whose position another device replaced,
     * kept until the book is opened: the reader may want to stay there.
     */
    private val left = HashMap<String, PlaceLeft>().apply {
        prefs.getString(LEFT, null)?.split(";")?.forEach { item ->
            val parts = item.split(":")
            if (parts.size == 4) {
                runCatching {
                    put(parts[0], PlaceLeft(parts[0], parts[1].toUInt(), parts[2].toUInt(), parts[3].toFloat()))
                }
            }
        }
    }

    private fun keepLeft() {
        prefs.edit().putString(LEFT, left.values.joinToString(";") { "${it.bookId}:${it.chapter}:${it.offset}:${it.percent}" }).apply()
    }

    /** The place left in a book by a position from elsewhere, once. */
    fun takeLeft(bookId: String): PlaceLeft? = left.remove(bookId)?.also { keepLeft() }

    /** Keeps such a place: as long as the reader was not asked about it, or has not answered. */
    fun leave(place: PlaceLeft) {
        left[place.bookId] = place
        keepLeft()
    }

    /** Books about which the reader has answered during the round that is going on: at its end nothing is left to ask. */
    private val settled = HashSet<String>()

    fun answered(bookId: String) {
        settled += bookId
        takeLeft(bookId)
    }

    /**
     * The last round that carried the open book, for a short message in the
     * reader: a running number and the text.
     */
    var notice by mutableStateOf<Pair<Int, String>?>(null)
        private set

    /** Bumped when the shelf changed through the cloud (downloads). */
    var shelfVersion by mutableStateOf(0)
        private set

    fun config(): CloudConfig = CloudConfig(appKey, root, testServer.ifBlank { null }, moonSync)

    /** Asked for by every request; the message is for the journal. */
    fun token(): String = try {
        vault.read().orEmpty()
    } catch (error: Exception) {
        throw IllegalStateException("$LOCKED: ${error.message ?: error}", error)
    }

    fun configure(appKey: String, root: String, testServer: String) {
        this.appKey = appKey.trim()
        this.root = root.trim().ifEmpty { "/Apps/Books" }
        this.testServer = if (BuildConfig.DEBUG) testServer.trim() else ""
        prefs.edit()
            .putString(APP_KEY, this.appKey)
            .putString(ROOT, this.root)
            .putString(TEST, this.testServer)
            .apply()
    }

    fun setAuto(on: Boolean) {
        autoSync = on
        prefs.edit().putBoolean(AUTO, on).apply()
    }

    fun signedIn(token: String) {
        vault.write(token)
        signedIn = true
        refused = false
        failed = false
        note("Dropbox подключён")
    }

    fun signOut() {
        vault.write(null)
        signedIn = false
        refused = false
        failed = false
        note("Dropbox отключён на этом устройстве")
    }

    private fun note(line: String) {
        val time = DateFormat.getTimeInstance(DateFormat.SHORT).format(Date())
        // Two rounds within one minute have the same thing to say.
        if (log.firstOrNull() == "$time · $line") return
        log = (listOf("$time · $line") + log).take(40)
    }

    /** The last round did not work as it should, whoever has asked for it. */
    var failed by mutableStateOf(false)
        private set

    /** What the journal has told about the last round; empty after a good one. */
    private var trouble = emptyList<String>()

    /** A day without a network is a line or two in the journal, not two lines for every page turn. */
    private fun noteTrouble(lines: List<String>) {
        lines.filter { it !in trouble }.forEach(::note)
        trouble = lines
    }

    /**
     * One exchange now (or right after the one going on). `current` is the
     * book open in the reader; its position is offered to Moon+ Reader.
     */
    fun syncNow(current: String? = null, quiet: Boolean = false, leaving: Boolean = false) {
        // One bad moment of the Keystore at the start must not last as long as the app.
        if (!signedIn && vault.holds) signedIn = readable()
        if (!signedIn) return
        pending?.cancel()
        pending = null
        if (leaving) leavingRound = true
        // Requests that come while one waits are one round (closing a book also
        // pauses the reader, and both ask for a round).
        if (queued) return
        queued = true
        scope.launch {
            running.withLock {
                queued = false
                val shelf = library() ?: return@withLock
                // The app may be leaving the screen or the screen going off: the
                // device is kept awake until the position is in Dropbox.
                val away = leavingRound
                leavingRound = false
                val awake = if (away) wakeLock() else null
                settled.clear()
                syncing = true
                val report: Result<SyncReport> = try {
                    withContext(Dispatchers.IO) {
                        // What was read last is written before it is sent.
                        Saver.flush()
                        runCatching { shelf.sync(config(), token(), current) }
                    }
                } finally {
                    if (awake?.isHeld == true) awake.release()
                }
                syncing = false
                val time = DateFormat.getTimeInstance(DateFormat.SHORT).format(Date())
                failed = report.getOrNull()?.complete != true
                report.onSuccess { round ->
                    val before = trouble
                    if (round.complete) {
                        round.log.forEach(::note)
                        trouble = emptyList()
                    } else {
                        noteTrouble(round.log)
                    }
                    refused = round.log.any { refusal in it }
                    status = when {
                        round.complete -> "Синхронизировано в $time"
                        refused -> SIGN_IN_AGAIN
                        round.log.any { silence in it } -> "Нет связи с Dropbox ($time)"
                        else -> "Отправлено не всё ($time), повторим позже"
                    }
                    if (current != null) {
                        val text = when {
                            round.complete -> "Позиция синхронизирована с Dropbox · $time"
                            refused -> SAVED_HERE
                            else -> "Позиция сохранена на устройстве; Dropbox — позже"
                        }
                        notice = ((notice?.first ?: 0) + 1) to text
                        if (away) {
                            if (round.complete) note("Позиция отправлена при сворачивании")
                            else if (before.isEmpty()) note("При сворачивании отправлено не всё")
                            // Shown over whatever is on the screen, as Moon+ does.
                            android.widget.Toast.makeText(app, "Orbit: $text", android.widget.Toast.LENGTH_SHORT).show()
                        }
                    }
                    // The first place left counts: that is where this device was reading.
                    for (place in round.replaced) if (place.bookId !in settled) left.putIfAbsent(place.bookId, place)
                    if (round.replaced.isNotEmpty()) keepLeft()
                    if (round.moved.isNotEmpty()) moved = (moved.first + 1) to round.moved
                    shelfVersion++
                }.onFailure { error ->
                    val message = error.message ?: error.toString()
                    refused = refusal in message
                    status = when {
                        refused -> SIGN_IN_AGAIN
                        message.startsWith(LOCKED) -> "$LOCKED ($time)"
                        else -> "Нет связи с Dropbox ($time)"
                    }
                    val before = trouble
                    if (!quiet || refused) noteTrouble(listOf(message))
                    if (current != null) {
                        notice = ((notice?.first ?: 0) + 1) to
                            if (refused) SAVED_HERE else "Позиция сохранена на устройстве; Dropbox недоступен"
                        if (away && before.isEmpty()) {
                            note("Не удалось отправить позицию при сворачивании: $message")
                            trouble = trouble + message
                        }
                    }
                }
                prefs.edit().putString(STATUS, status).putLong(STATUS_AT, System.currentTimeMillis()).apply()
            }
        }
    }

    /** A round after a pause, e.g. some time after the last page turn. */
    fun syncSoon(current: String?, delayMillis: Long = 25_000) {
        if (!signedIn || !autoSync) return
        pending?.cancel()
        pending = scope.launch {
            delay(delayMillis)
            pending = null
            syncNow(current, quiet = true)
        }
    }

    /** Automatic rounds: at start, when a book opens or closes, when the app leaves the screen. */
    fun syncAuto(current: String?, leaving: Boolean = false) {
        if (autoSync) syncNow(current, quiet = true, leaving = leaving)
    }

    /** Saves the exported settings in the Dropbox folder; `done` gets the error or null. */
    fun saveSettings(text: String, done: (String?) -> Unit) {
        val shelf = library()
        if (!signedIn || shelf == null) return done("Dropbox не подключён")
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { shelf.writeCloudFile(config(), token(), Settings.CLOUD_FILE, text) }
            }
            result.onSuccess { note("Настройки сохранены в Dropbox") }
            done(result.exceptionOrNull()?.let { it.message ?: it.toString() })
        }
    }

    /** The settings saved in Dropbox: their text, null when there are none, or the error. */
    fun loadSettings(done: (Result<String?>) -> Unit) {
        val shelf = library()
        if (!signedIn || shelf == null) return done(Result.failure(IllegalStateException("Dropbox не подключён")))
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { shelf.readCloudFile(config(), token(), Settings.CLOUD_FILE) }
            }
            done(result)
        }
    }

    private var leavingRound = false

    /** Keeps the processor running for one round, at most a minute. */
    private fun wakeLock(): android.os.PowerManager.WakeLock? = try {
        val power = app.getSystemService(Context.POWER_SERVICE) as android.os.PowerManager
        power.newWakeLock(android.os.PowerManager.PARTIAL_WAKE_LOCK, "orbit:sync").apply {
            setReferenceCounted(false)
            acquire(60_000)
        }
    } catch (_: Exception) {
        null
    }

    companion object {
        private const val SIGN_IN_AGAIN = "Войдите в Dropbox заново"
        private const val SAVED_HERE = "Позиция сохранена на устройстве; войдите в Dropbox заново"
        private const val LOCKED = "Android сейчас не отдаёт сохранённый вход в Dropbox"
        private const val APP_KEY = "app_key"
        private const val ROOT = "root"
        private const val TEST = "test_server"
        private const val AUTO = "auto"
        private const val MOON = "moon"
        private const val STATUS = "status"
        private const val STATUS_AT = "status_at"
        private const val LEFT = "places_left"
    }
}
