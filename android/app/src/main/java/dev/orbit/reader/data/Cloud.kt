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

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        )
        return generator.generateKey()
    }

    fun read(): String? {
        val stored = prefs.getString(TOKEN, null) ?: return null
        return try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, raw, 0, 12))
            String(cipher.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8)
        } catch (_: Exception) {
            null
        }
    }

    fun write(token: String?) {
        if (token == null) {
            prefs.edit().remove(TOKEN).apply()
            return
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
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
    var signedIn by mutableStateOf(vault.read() != null)
        private set

    /** A round is going on now. */
    var syncing by mutableStateOf(false)
        private set
    /** "Синхронизировано в 12:40" or the problem of the last round. */
    var status by mutableStateOf(prefs.getString(STATUS, null))
        private set
    /** Messages of recent rounds, newest first. */
    var log by mutableStateOf<List<String>>(emptyList())
        private set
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

    /** Bumped when the shelf changed through the cloud (downloads). */
    var shelfVersion by mutableStateOf(0)
        private set

    fun config(): CloudConfig = CloudConfig(appKey, root, testServer.ifBlank { null }, moonSync)

    fun token(): String = vault.read().orEmpty()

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
        note("Dropbox подключён")
    }

    fun signOut() {
        vault.write(null)
        signedIn = false
        note("Dropbox отключён на этом устройстве")
    }

    fun changedShelf() {
        shelfVersion++
    }

    private fun note(line: String) {
        log = (listOf(line) + log).take(40)
    }

    /**
     * One exchange now (or right after the one going on). `current` is the
     * book open in the reader; its position is offered to Moon+ Reader.
     */
    fun syncNow(current: String? = null, quiet: Boolean = false) {
        if (!signedIn) return
        pending?.cancel()
        pending = null
        // Requests that come while one waits are one round (closing a book also
        // pauses the reader, and both ask for a round).
        if (queued) return
        queued = true
        scope.launch {
            running.withLock {
                queued = false
                val shelf = library() ?: return@withLock
                syncing = true
                val report: Result<SyncReport> = withContext(Dispatchers.IO) {
                    runCatching { shelf.sync(config(), token(), current) }
                }
                syncing = false
                val time = DateFormat.getTimeInstance(DateFormat.SHORT).format(Date())
                report.onSuccess { round ->
                    round.log.forEach(::note)
                    status = if (round.complete) "Синхронизировано в $time" else "Отправлено не всё ($time), повторим позже"
                    // The first place left counts: that is where this device was reading.
                    for (place in round.replaced) left.putIfAbsent(place.bookId, place)
                    if (round.replaced.isNotEmpty()) keepLeft()
                    if (round.moved.isNotEmpty()) moved = (moved.first + 1) to round.moved
                    shelfVersion++
                }.onFailure { error ->
                    val message = error.message ?: error.toString()
                    status = "Нет связи с Dropbox ($time)"
                    if (!quiet) note(message)
                }
                prefs.edit().putString(STATUS, status).apply()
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
    fun syncAuto(current: String?) {
        if (autoSync) syncNow(current, quiet = true)
    }

    companion object {
        private const val APP_KEY = "app_key"
        private const val ROOT = "root"
        private const val TEST = "test_server"
        private const val AUTO = "auto"
        private const val MOON = "moon"
        private const val STATUS = "status"
        private const val LEFT = "places_left"
    }
}
