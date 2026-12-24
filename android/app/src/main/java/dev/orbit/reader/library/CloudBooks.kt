package dev.orbit.reader.library

import android.content.Context
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.isUncertain
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** Whether a file of the folder is a book. A zip file may hold anything: until somebody has looked into it, it is none, unless its name says so. */
internal fun isBook(file: RemoteBook, peek: RemotePeek?): Boolean = file.bookId != null || if (peek == null) !isUncertain(file.name) else !peek.other

/**
 * The book files in the Dropbox folder, as they were seen last. The list is kept on the device: the shelf knows at once, and without a
 * network, which books wait there.
 */
@Stable
class CloudBooks(context: Context, private val library: OrbitLibrary, private val cloud: Cloud) {
    private val scope = MainScope()
    private val kept = File(context.filesDir, "remote-books.json")
    private val seeing = Mutex()
    /** The page about Dropbox shows all files with their covers; the shelf needs only those that wait. */
    private var whole = false
    private var read = false

    /** Everything there that may be a book. */
    private var all by mutableStateOf<List<RemoteBook>?>(null)
    /** Title, author, series and cover, by the name of the file. */
    var peeks by mutableStateOf<Map<String, RemotePeek>>(emptyMap())
        private set
    /** Those that are books, see [isBook]. Null until something is known. */
    val files: List<RemoteBook>? by derivedStateOf { all?.filter { isBook(it, peeks[it.name]) } }
    /** The folder is being asked. */
    var loading by mutableStateOf(false)
        private set
    /** Files are being looked into: covers and titles come one after the other. */
    var looking by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    /** Files nobody could look into at the last try: they are shown by their names. */
    var unread by mutableStateOf<Set<String>>(emptySet())
        private set
    /** When the folder was asked last, by the clock of the system; 0 when it was not since the start. */
    var asked = 0L
        private set

    /** Files that somebody took off the shelf: they are seen on the page about Dropbox only. Kept with the list. */
    private var away by mutableStateOf<Set<String>>(emptySet())

    /** Those that are not on this device and stand on the shelf all the same. */
    val waiting: List<Book>
        get() = if (!cloud.signedIn) emptyList() else files.orEmpty().filter { it.bookId == null && it.name !in away }.map { bookOf(it, peeks[it.name]) }

    /** What was kept from the last time. */
    suspend fun recall() {
        if (read) return
        val (list, known, gone) = withContext(Dispatchers.IO) {
            val all = runCatching { JSONArray(kept.readText()).let { all -> List(all.length()) { fileOf(all.getJSONObject(it)) to all.getJSONObject(it).optBoolean("away") } } }.getOrNull()
                ?: return@withContext Triple(null, emptyMap(), emptySet())
            val list = all.map { it.first }
            Triple(list, list.mapNotNull { file -> library.remoteKnown(file)?.let { file.name to it } }.toMap(), all.filter { it.second }.map { it.first.name }.toSet())
        }
        // Not before it is read: whoever asked for it may have gone away meanwhile, and the next one has to read it then.
        if (read) return
        read = true
        away = away + gone
        if (all == null && list != null) {
            peeks = known
            all = list
        }
    }

    /**
     * The same as [ask], and it goes on when whoever wanted it is gone: a page that is left, a window that is made anew. `all`: also files whose
     * books are here already are looked into. Nobody but the page about Dropbox wants that: it costs a request or two for each of them.
     */
    fun askAlong(all: Boolean = false) {
        if (all) whole = true
        scope.launch { ask() }
    }

    /** Asks the folder anew and looks into files that were not seen yet, two at a time. Asked while it is asking already it does nothing more. */
    suspend fun ask() {
        if (!cloud.signedIn || loading) return
        loading = true
        error = null
        try {
            // What was taken off the shelf is known from there, and the new list is written over the old one.
            recall()
            val list = withContext(Dispatchers.IO) { library.remoteBooks(cloud.config(), cloud.token()) }
            asked = System.currentTimeMillis()
            // Another file under an old name: what was seen in that one says nothing about it.
            val old = all.orEmpty().associate { it.name to it.rev }
            peeks = peeks - list.filter { file -> old[file.name].let { it != null && it != file.rev } }.map { it.name }.toSet()
            all = list
            unread = emptySet()
            keep(list)
            peeks = peeks + withContext(Dispatchers.IO) { list.filter { it.name !in peeks }.mapNotNull { file -> library.remoteKnown(file)?.let { file.name to it } } }
        } catch (cancelled: kotlinx.coroutines.CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
            error = failure.message ?: failure.toString()
        } finally {
            loading = false
        }
        look()
    }

    private suspend fun look() = seeing.withLock {
        // Handed on in some steps and not one by one: with every title the shelf is laid out anew.
        val found = LinkedHashMap<String, RemotePeek?>()
        fun handOn() {
            if (found.isEmpty()) return
            peeks = peeks + found.mapNotNull { (name, peek) -> peek?.let { name to it } }
            unread = unread + found.filterValues { it == null }.keys
            found.clear()
        }
        try {
            while (true) {
                val unseen = all.orEmpty().filter { (whole || it.bookId == null) && it.name !in peeks && it.name !in unread }
                if (unseen.isEmpty()) break
                looking = true
                coroutineScope {
                    val two = Dispatchers.IO.limitedParallelism(2)
                    val steps = launch {
                        while (true) {
                            delay(1_500)
                            handOn()
                        }
                    }
                    unseen.map { file ->
                        async { found[file.name] = withContext(two) { runCatching { library.remotePeek(cloud.config(), cloud.token(), file) }.getOrNull() } }
                    }.awaitAll()
                    steps.cancel()
                }
                handOn()
            }
        } finally {
            handOn()
            looking = false
        }
    }

    /** A file is a book on this device now. */
    suspend fun became(name: String, id: String) {
        away = away - name
        change { if (it.name == name) it.copy(bookId = id) else it }
    }

    /** A book was taken off this device, or only off the shelf (`hidden`). Its file waits in Dropbox again; in the second case nobody wants to see it on the shelf. */
    suspend fun left(id: String, hidden: Boolean) {
        val names = all.orEmpty().filter { it.bookId == id }.map { it.name }.toSet()
        away = if (hidden) away + names else away - names
        change { if (it.bookId == id) it.copy(bookId = null) else it }
        // As long as the book was here nobody looked into its file: the shelf would know no more of it than the name of the file.
        if (!hidden) scope.launch { look() }
    }

    /** Takes a file that waits off the shelf; it stays in Dropbox and on the page about it. */
    suspend fun putAway(name: String) {
        away = away + name
        change { it }
    }

    private suspend fun change(what: (RemoteBook) -> RemoteBook) {
        val list = all?.map(what) ?: return
        all = list
        keep(list)
    }

    private suspend fun keep(list: List<RemoteBook>) = withContext(Dispatchers.IO) {
        runCatching {
            val fresh = File(kept.path + ".new")
            fresh.writeText(JSONArray(list.map(::jsonOf)).toString())
            fresh.renameTo(kept)
        }
        Unit
    }

    private fun jsonOf(file: RemoteBook) = JSONObject().put("name", file.name).put("size", file.size.toLong()).put("rev", file.rev)
        .put("hash", file.contentHash ?: JSONObject.NULL).put("modified", file.serverModified).put("book", file.bookId ?: JSONObject.NULL)
        .put("away", file.name in away)

    private fun fileOf(from: JSONObject) = RemoteBook(
        name = from.getString("name"), size = from.getLong("size").toULong(), rev = from.getString("rev"), contentHash = from.optString("hash").takeUnless { from.isNull("hash") },
        serverModified = from.getString("modified"), bookId = from.optString("book").takeUnless { from.isNull("book") },
    )
}
