package dev.orbit.reader.library

import android.content.Context
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.core.RemotePlace
import dev.orbit.reader.core.Said
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.isUncertain
import dev.orbit.reader.data.told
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

/** The clouds in which it lies. */
internal val RemoteBook.clouds: Set<CloudKind> get() = places.mapTo(LinkedHashSet()) { it.cloud }

/** Another one when somebody has put another file there under the same name. */
private val RemoteBook.version: Set<String> get() = places.mapTo(HashSet()) { "${it.cloud} ${it.key} ${it.version}" }

/** Whether a file in a cloud is a book. A zip file may hold anything: until somebody has looked into it, it is none, unless its name says so. */
internal fun isBook(file: RemoteBook, peek: RemotePeek?): Boolean = file.bookId != null || if (peek == null) !isUncertain(file.name) else !peek.other

/**
 * The books in the clouds, as they were seen last; one that lies in both of them stands here once. The list is kept on the device: the shelf
 * knows at once, and without a network, which books wait there.
 */
@Stable
class CloudBooks(context: Context, private val library: OrbitLibrary, private val cloud: Cloud) {
    private val scope = MainScope()
    private val kept = File(context.filesDir, "remote-books.json")
    private val seeing = Mutex()
    /** The page about the clouds shows all files with their covers; the shelf needs only those that wait. */
    private var whole = false
    private var read = false

    /** Everything there that may be a book. */
    private var all by mutableStateOf<List<RemoteBook>?>(null)
    /** Title, author, series and cover, by the key of the book. */
    var peeks by mutableStateOf<Map<String, RemotePeek>>(emptyMap())
        private set
    /** Those that are books, see [isBook], in the clouds where somebody is signed in. Null until something is known. */
    val files: List<RemoteBook>? by derivedStateOf { all?.filter { isBook(it, peeks[it.key]) && reachable(it) } }
    /** The clouds are being asked. */
    var loading by mutableStateOf(false)
        private set
    /** Files are being looked into: covers and titles come one after the other. */
    var looking by mutableStateOf(false)
        private set
    /** Why nobody could be asked. A cloud that did not answer while the other did stands in [silent]. */
    var error by mutableStateOf<String?>(null)
        private set
    /** What went wrong with single clouds at the last try. Their books are shown as they were known. */
    var silent by mutableStateOf<Map<CloudKind, Said>>(emptyMap())
        private set
    /** Files nobody could look into at the last try: they are shown by their names. */
    var unread by mutableStateOf<Set<String>>(emptySet())
        private set
    /** When the clouds were asked last, by the clock of the system; 0 when it was not since the start. */
    var asked = 0L
        private set
    var updates by mutableStateOf(emptyList<dev.orbit.reader.core.EditionOffer>())
        private set

    suspend fun defer(offer: dev.orbit.reader.core.EditionOffer) {
        updates = updates.map { if (it == offer) it.copy(deferred = true) else it }
        withContext(Dispatchers.IO) { library.deferUpdate(offer.id, offer.version) }
    }
    /** Which clouds were asked then. */
    var askedOf = emptyList<CloudKind>()
        private set

    /** Books that somebody took off the shelf: they are seen on the page about the clouds only. Kept with the list. */
    private var away by mutableStateOf<Set<String>>(emptySet())

    /** Those that are not on this device and stand on the shelf all the same. */
    val waiting: List<Book>
        get() = files.orEmpty().filter { it.bookId == null && it.key !in away }.map { bookOf(it, peeks[it.key]) }

    /** Somebody is signed in where it lies. */
    private fun reachable(file: RemoteBook): Boolean = file.places.any { cloud.account(it.cloud).signedIn }

    /** The clouds in which the file of a book lies that is on this device. */
    fun cloudsOf(id: String): Set<CloudKind> = all.orEmpty().firstOrNull { it.bookId == id }?.clouds.orEmpty()

    /** What was kept from the last time. */
    suspend fun recall() {
        if (read) return
        val (list, known, gone) = withContext(Dispatchers.IO) {
            val all = runCatching { JSONArray(kept.readText()).let { all -> List(all.length()) { fileOf(all.getJSONObject(it)) to all.getJSONObject(it).optBoolean("away") } } }.getOrNull()
                ?: return@withContext Triple(null, emptyMap(), emptySet())
            val list = all.map { it.first }
            Triple(list, list.mapNotNull { file -> library.remoteKnown(file)?.let { file.key to it } }.toMap(), all.filter { it.second }.map { it.first.key }.toSet())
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
     * books are here already are looked into. Nobody but the page about the clouds wants that: it costs a request or two for each of them.
     */
    fun askAlong(all: Boolean = false) {
        if (all) whole = true
        scope.launch { ask() }
    }

    /** Asks the clouds anew and looks into files that were not seen yet, two at a time. Asked while it is asking already it does nothing more. */
    suspend fun ask() {
        if (!cloud.signedIn || loading) return
        loading = true
        error = null
        try {
            // What was taken off the shelf is known from there, and the new list is written over the old one.
            recall()
            askedOf = cloud.connected.map { it.kind }
            val answer = withContext(Dispatchers.IO) { library.remoteBooks(cloud.doors(), all.orEmpty()) }
            silent = answer.ends.mapNotNull { end -> end.trouble?.let { end.cloud to it } }.toMap()
            // Nobody has answered: the list is the old one, and the next one who needs it asks again.
            if (answer.ends.isNotEmpty() && answer.ends.all { it.trouble != null }) {
                error = told(answer.ends.first().trouble!!)
                return
            }
            val list = answer.books
            if (CloudKind.DROPBOX !in silent) updates = answer.updates
            asked = System.currentTimeMillis()
            // Another file under an old name: what was seen in that one says nothing about it.
            val old = all.orEmpty().associate { it.key to it.version }
            peeks = peeks - list.filter { file -> old[file.key].let { it != null && it.none(file.version::contains) } }.map { it.key }.toSet()
            // A book that was taken off the shelf and lies in Dropbox, too, by now has got another key.
            val gone = all.orEmpty().filter { it.key in away }
            away = away + list.filter { file -> file.key !in away && gone.any { it.version.any(file.version::contains) } }.map { it.key }
            all = list
            unread = emptySet()
            keep(list)
            peeks = peeks + withContext(Dispatchers.IO) { list.filter { it.key !in peeks }.mapNotNull { file -> library.remoteKnown(file)?.let { file.key to it } } }
        } catch (cancelled: kotlinx.coroutines.CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
            error = told(failure)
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
            peeks = peeks + found.mapNotNull { (key, peek) -> peek?.let { key to it } }
            unread = unread + found.filterValues { it == null }.keys
            found.clear()
        }
        try {
            while (true) {
                val unseen = all.orEmpty().filter { (whole || it.bookId == null) && it.key !in peeks && it.key !in unread }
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
                        async { found[file.key] = withContext(two) { runCatching { library.remotePeek(cloud.doors(), file) }.getOrNull() } }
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
    suspend fun became(key: String, id: String) {
        away = away - key
        change { if (it.key == key) it.copy(bookId = id) else it }
    }

    /** A book was taken off this device, or only off the shelf (`hidden`). Its file waits in the cloud again; in the second case nobody wants to see it on the shelf. */
    suspend fun left(id: String, hidden: Boolean) {
        val keys = all.orEmpty().filter { it.bookId == id }.map { it.key }.toSet()
        away = if (hidden) away + keys else away - keys
        change { if (it.bookId == id) it.copy(bookId = null) else it }
        // As long as the book was here nobody looked into its file: the shelf would know no more of it than the name of the file.
        if (!hidden) scope.launch { look() }
    }

    /** Takes a file that waits off the shelf; it stays where it lies and on the page about the clouds. */
    suspend fun putAway(key: String) {
        away = away + key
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

    private fun jsonOf(file: RemoteBook) = JSONObject().put("key", file.key).put("name", file.name).put("size", file.size.toLong()).put("book", file.bookId ?: JSONObject.NULL)
        .put("away", file.key in away).put("places", JSONArray(file.places.map(::jsonOf)))

    private fun jsonOf(place: RemotePlace) = JSONObject().put("cloud", place.cloud.name).put("key", place.key).put("name", place.name).put("size", place.size.toLong())
        .put("version", place.version).put("sha", place.sha256 ?: JSONObject.NULL).put("hash", place.hash ?: JSONObject.NULL).put("modified", place.modified.toLong())

    private fun fileOf(from: JSONObject): RemoteBook {
        val name = from.getString("name")
        val size = from.getLong("size").toULong()
        // Up to 0.7.1 there was Dropbox alone, and a book was one file of its folder.
        val places = from.optJSONArray("places")?.let { all -> List(all.length()) { placeOf(all.getJSONObject(it)) } }
            ?: listOf(RemotePlace(CloudKind.DROPBOX, name, name, size, from.getString("rev"), null, from.words("hash"), 0uL))
        return RemoteBook(from.optString("key", name), name, size, places, from.words("book"))
    }

    private fun placeOf(from: JSONObject) = RemotePlace(
        CloudKind.valueOf(from.getString("cloud")), from.getString("key"), from.getString("name"), from.getLong("size").toULong(), from.getString("version"),
        from.words("sha"), from.words("hash"), from.getLong("modified").toULong(),
    )

    private fun JSONObject.words(name: String): String? = optString(name).takeUnless { isNull(name) }
}
