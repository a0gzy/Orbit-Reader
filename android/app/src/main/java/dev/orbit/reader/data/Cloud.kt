package dev.orbit.reader.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.CloudConfig
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.Door
import dev.orbit.reader.core.Exchange
import dev.orbit.reader.core.GoogleClient
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.PlaceLeft
import dev.orbit.reader.core.Said
import dev.orbit.reader.say.t
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * The clouds for this device, Dropbox and Google Drive, one of them or both: the sign-ins, where the books are, and the
 * exchange of positions with the other devices and Moon+ Reader. One round goes to all of them.
 */
class Cloud(context: Context, private val library: () -> OrbitLibrary?) {
    private val app = context.applicationContext
    private val prefs = context.getSharedPreferences("cloud", Context.MODE_PRIVATE)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val running = Mutex()
    private var pending: Job? = null
    private var queued = false

    var appKey by mutableStateOf(prefs.getString(APP_KEY, null) ?: BuildConfig.DROPBOX_APP_KEY)
        private set
    var root by mutableStateOf(prefs.getString(ROOT, null) ?: "/Apps/Books")
        private set
    /** A local stand-in for both clouds; only in debug builds, only on this device. */
    var testServer by mutableStateOf(if (BuildConfig.DEBUG) prefs.getString(TEST, "").orEmpty() else "")
        private set
    var autoSync by mutableStateOf(prefs.getBoolean(AUTO, true))
        private set
    /** Exchange positions with Moon+ Reader through its .po files in Dropbox. */
    var moonSync by mutableStateOf(prefs.getBoolean(MOON, true))
        private set
    /** Whose Google Drive it is; for the settings only, never for the journal. */
    var googleAccount by mutableStateOf(prefs.getString(GOOGLE_ACCOUNT, null).orEmpty())
        private set

    val dropbox: Account = run {
        keepOldRound()
        Account(CloudKind.DROPBOX, prefs, TokenVault(context, "orbit-dropbox", "refresh_token"), "dropbox_went") { Door.Dropbox(config(), it) }
    }
    val drive: Account = Account(CloudKind.DRIVE, prefs, TokenVault(context, "orbit-google", "google_token"), "drive_went") { Door.Drive(googleClient(), it) }
    private val both = listOf(dropbox, drive)
    /** The sign-in to Google with a code. */
    val google = GoogleEntry(scope, ::googleClient) { enter(CloudKind.DRIVE, it) }

    fun account(kind: CloudKind): Account = if (kind == CloudKind.DROPBOX) dropbox else drive

    /** Those that somebody can sign in to with this build of the app, and those where somebody is signed in already. */
    val offered: List<Account> get() = both.filter { it.kind == CloudKind.DROPBOX || it.signedIn || googleClient().let { client -> client.id.isNotBlank() && client.secret.isNotBlank() } }
    /** Those where somebody is signed in, also when they want a new sign-in. */
    val connected: List<Account> get() = both.filter { it.signedIn }
    val signedIn: Boolean get() = connected.isNotEmpty()
    /** No cloud accepts the sign-in of this device any more: nothing helps but a new one. */
    val refused: Boolean get() = connected.let { all -> all.isNotEmpty() && all.all { it.refused } }
    /** The cloud that wants something from the reader, or the one whose last round went wrong. */
    val worst: Account? get() = connected.let { all -> all.firstOrNull { it.refused } ?: all.firstOrNull { it.failed || it.went?.wrong == true } }
    /** The last round did not work as it should with one of them, whoever has asked for it. */
    val failed: Boolean get() = connected.any { it.failed }
    /** How the last round went: that of the worst, or else the older of the two times. Null as long as there was none. */
    val went: Went? get() = worst?.went ?: connected.mapNotNull { it.went }.minByOrNull { it.at }
    /** The same in words, for the screens: "Обмен был в 12:40" or the problem of the last round. */
    val status: String? get() = worst?.let { bad -> bad.went?.let { wentTold(it, bad.kind) } } ?: went?.let { exchangeTold(it.at) }

    /** Every cloud has answered in the last round, or has been silent for more than a day while another one answers: pages turned here count. */
    var heard by mutableStateOf(false)
        private set

    /** A round is going on now. */
    var syncing by mutableStateOf(false)
        private set

    /** What happened in the recent rounds, the newest first. */
    var log by mutableStateOf<List<Line>>(emptyList())
        private set

    init {
        for (account in both) if (account.unreadable) note(t("app.cloud.journal.unreadable", *named(account.kind)))
    }

    /** Up to 0.7.1 the last round was kept as a finished sentence: it is read once, and then it is gone. */
    private fun keepOldRound() {
        if (!prefs.contains(STATUS)) return
        val old = wentOf(prefs.getString(STATUS, null), prefs.getLong(STATUS_AT, 0))
        prefs.edit().remove(STATUS).remove(STATUS_AT).putString("dropbox_went", old?.kept()).apply()
    }

    /** For the statistics: whether what was read on the other devices is in them; null without a cloud. */
    val exchange: String?
        get() = when {
            !signedIn -> null
            syncing -> t("app.cloud.exchange.busy")
            trouble.isNotEmpty() -> t("app.cloud.exchange.gaps", "status" to status.orEmpty())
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

    // ---- The ways in -------------------------------------------------------------------------------------------------------------------

    fun config(): CloudConfig = CloudConfig(appKey, root, testServer.ifBlank { null }, moonSync)

    /** A stand-in takes any client; without one, and without the two words of the build, this app knows no Google Drive. */
    fun googleClient(): GoogleClient {
        val (id, secret) = if (testServer.isBlank()) BuildConfig.GOOGLE_CLIENT_ID to BuildConfig.GOOGLE_CLIENT_SECRET else "test" to "test"
        return GoogleClient(id, secret, testServer.ifBlank { null })
    }

    /** The way into one cloud, for one request; not on the main thread. The message of the error is for the reader. */
    fun door(kind: CloudKind): Door = try {
        account(kind).door()
    } catch (error: Exception) {
        throw IllegalStateException(t("app.cloud.locked", *named(kind)), error)
    } ?: throw IllegalStateException(t("cloud.out", *named(kind)))

    /** The ways into all clouds where somebody is signed in. One that Android does not hand out just now is left out, as long as there is another one. */
    fun doors(): List<Door> {
        val ways = connected.map { account -> runCatching { door(account.kind) } }
        return ways.mapNotNull { it.getOrNull() }.ifEmpty { throw ways.firstNotNullOfOrNull { it.exceptionOrNull() } ?: IllegalStateException(t("cloud.none")) }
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

    fun setMoon(on: Boolean) {
        moonSync = on
        prefs.edit().putBoolean(MOON, on).apply()
    }

    /** Somebody has signed in: the token is kept, and the first round goes off. Throws when the Keystore does not keep it. */
    fun enter(kind: CloudKind, refresh: String) {
        account(kind).enter(refresh)
        note(t("cloud.journal.in", *named(kind)))
        if (kind == CloudKind.DRIVE) scope.launch {
            val address = withContext(Dispatchers.IO) { runCatching { library()?.googleAccount(door(kind)) }.getOrNull() } ?: return@launch
            googleAccount = address
            prefs.edit().putString(GOOGLE_ACCOUNT, address).apply()
        }
        syncNow()
    }

    fun signOut(kind: CloudKind) {
        account(kind).leave()
        if (kind == CloudKind.DRIVE) {
            googleAccount = ""
            prefs.edit().remove(GOOGLE_ACCOUNT).apply()
        }
        trouble = emptyList()
        note(t("cloud.journal.out", *named(kind)))
        // What it was told is forgotten, too: whoever signs in again hears everything. Not before the round that is going on is over, it would write that down once more.
        scope.launch { running.withLock { withContext(Dispatchers.IO) { runCatching { library()?.leftCloud(kind, last = !signedIn) } } } }
    }

    private fun note(words: String) {
        // The sentences of the core are whole ones, the lines of the journal are not.
        log = noted(log, Line(System.currentTimeMillis(), words.removeSuffix(".")))
    }

    /** What the journal has told about the last round; empty after a good one. */
    private var trouble = emptyList<String>()

    /** A day without a network is a line or two in the journal, not two lines for every page turn. Whether it is the same line again is all that is asked here: nobody reads it. */
    private fun noteTrouble(lines: List<String>) {
        lines.filter { it !in trouble }.forEach(::note)
        trouble = lines
    }

    // ---- A round -----------------------------------------------------------------------------------------------------------------------

    /** How a round went with every cloud that was wanted; [said] is null where all is well. */
    private class Report(val exchange: Exchange?, val ends: Map<CloudKind, End>, val heard: Boolean)
    private class End(val how: Went.How, val words: String?)

    /** Not on the main thread. */
    private fun round(shelf: OrbitLibrary, wanted: List<Account>, current: String?): Report {
        val ends = LinkedHashMap<CloudKind, End>()
        val doors = wanted.mapNotNull { account ->
            runCatching { door(account.kind) }.onFailure { ends[account.kind] = End(Went.How.Locked, told(it)) }.getOrNull()
        }
        val exchange = if (doors.isEmpty()) null else runCatching { shelf.exchange(doors, ends.keys.toList(), current) }.getOrElse { error ->
            for (account in wanted) ends.getOrPut(account.kind) { End(Went.How.Part, told(error)) }
            null
        }
        exchange?.ends?.forEach { ends[it.cloud] = End(howOf(it.trouble?.code), it.trouble?.let(::told)) }
        val good = ends.filterValues { it.how == Went.How.Done }.keys
        return Report(exchange, ends, heard = good.isNotEmpty() && ends.keys.all { it in good || !shelf.waitsFor(it) })
    }

    /**
     * One exchange now (or right after the one going on). `current` is the
     * book open in the reader; its position is offered to Moon+ Reader.
     */
    fun syncNow(current: String? = null, leaving: Boolean = false) {
        both.forEach { it.lookAgain() }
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
                val wanted = connected
                // The app may be leaving the screen or the screen going off: the
                // device is kept awake until the position is in the cloud.
                val away = leavingRound
                leavingRound = false
                val awake = if (away) wakeLock() else null
                settled.clear()
                syncing = true
                val report = try {
                    withContext(Dispatchers.IO) {
                        // What was read last is written before it is sent.
                        Saver.flush()
                        round(shelf, wanted, current)
                    }
                } finally {
                    if (awake?.isHeld == true) awake.release()
                    syncing = false
                }
                over(report, current, away)
            }
        }
    }

    private fun over(report: Report, current: String?, away: Boolean) {
        val now = System.currentTimeMillis()
        for ((kind, end) in report.ends) account(kind).ended(end.how, now)
        heard = report.heard
        val round = report.exchange
        val complete = round?.complete == true && report.ends.values.all { it.how == Went.How.Done }
        val before = trouble
        // Lines about Moon+ Reader are news every time, the others stand there until they are over.
        val (moon, others) = round?.log.orEmpty().partition { it.code.startsWith("moon.") }
        moon.forEach { note(told(it)) }
        noteTrouble(report.ends.values.mapNotNull { it.words } + others.map(::told))
        val nobody = report.ends.values.none { it.how == Went.How.Done || it.how == Went.How.Part }
        if (current != null) {
            val words = noticeTold(report.ends.mapValues { it.value.how }, now)
            notice = ((notice?.first ?: 0) + 1) to words
            if (away) {
                if (complete) note(t("app.cloud.journal.away"))
                else if (before.isEmpty()) note(t("app.cloud.journal.away.part"))
                // Shown over whatever is on the screen, as Moon+ does.
                if (!nobody) android.widget.Toast.makeText(app, "Orbit: $words", android.widget.Toast.LENGTH_SHORT).show()
            }
        }
        if (round == null) return
        // The first place left counts: that is where this device was reading.
        for (place in round.replaced) if (place.bookId !in settled) left.putIfAbsent(place.bookId, place)
        if (round.replaced.isNotEmpty()) keepLeft()
        if (round.moved.isNotEmpty()) moved = (moved.first + 1) to round.moved
        shelfVersion++
    }

    /** A round after a pause, e.g. some time after the last page turn. */
    fun syncSoon(current: String?, delayMillis: Long = 25_000) {
        if (!signedIn || !autoSync) return
        pending?.cancel()
        pending = scope.launch {
            delay(delayMillis)
            pending = null
            syncNow(current)
        }
    }

    /** Automatic rounds: at start, when a book opens or closes, when the app leaves the screen. */
    fun syncAuto(current: String?, leaving: Boolean = false) {
        if (autoSync) syncNow(current, leaving = leaving)
    }

    // ---- The file with the settings ---------------------------------------------------------------------------------------------------

    /** Saves the exported settings in a cloud; `done` gets the error or null. */
    fun saveSettings(kind: CloudKind, text: String, done: (String?) -> Unit) {
        val shelf = library() ?: return done(t("cloud.out", *named(kind)))
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { shelf.writeCloudFile(door(kind), Settings.CLOUD_FILE, text) }
            }
            result.onSuccess { note(t("app.cloud.journal.settings", *named(kind))) }
            done(result.exceptionOrNull()?.let(::told))
        }
    }

    /** The settings saved in a cloud: their text, null when there are none, or the error. */
    fun loadSettings(kind: CloudKind, done: (Result<String?>) -> Unit) {
        val shelf = library() ?: return done(Result.failure(IllegalStateException(t("cloud.out", *named(kind)))))
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { shelf.readCloudFile(door(kind), Settings.CLOUD_FILE) }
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

    private companion object {
        const val APP_KEY = "app_key"
        const val ROOT = "root"
        const val TEST = "test_server"
        const val AUTO = "auto"
        const val MOON = "moon"
        const val GOOGLE_ACCOUNT = "google_account"
        /** Here the versions up to 0.7.1 kept the last round, see [keepOldRound]. */
        const val STATUS = "status"
        const val STATUS_AT = "status_at"
        const val LEFT = "places_left"
    }
}
