package dev.orbit.reader.library

import android.content.Context
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Saver
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * Books that an older version of the app has put on the shelf are read once more from their files: this one knows more about the same text, its
 * italics, its footnotes, the parts of its contents. Places, bookmarks and hours stay as they are. It takes about a second for each book, once,
 * and goes on only while no book is open, one after the other: whoever opens one waits for the one before it at most.
 */
class Renewal(context: Context, private val library: OrbitLibrary, private val version: String) {
    private val prefs = context.getSharedPreferences("renewal", Context.MODE_PRIVATE)

    /** Goes on until all are read or the caller is gone; `done` comes at the end when there was something to do. */
    suspend fun run(done: suspend () -> Unit) {
        // The shelf comes first, with its covers and the first answers of the other devices.
        delay(CALM)
        val waiting = withContext(Dispatchers.IO) { runCatching { library.outdatedBooks() }.getOrDefault(emptyList()) }
        if (waiting.isEmpty()) return
        val tries = Tries(version, prefs.getString(KEPT, null))
        var any = false
        for (id in waiting) {
            if (!tries.may(id)) continue
            // One that was begun comes to its end, also when somebody opens a book meanwhile.
            withContext(NonCancellable + Dispatchers.IO) {
                // Written down before: should this file end the app, it must not do so at every start.
                keep(tries.begins(id))
                // The place that was read last is on the disk before the text under it is another one.
                Saver.flush()
                if (runCatching { library.readAnew(id) }.isSuccess) {
                    keep(tries.done(id))
                    any = true
                }
            }
            delay(PAUSE)
        }
        if (any) done()
    }

    private fun keep(tries: String) {
        prefs.edit().putString(KEPT, tries).commit()
    }

    private companion object {
        const val KEPT = "tries"
        const val CALM = 4_000L
        const val PAUSE = 250L
    }
}

/**
 * How often each book was tried by this version of the app, as one line that is kept: "0.7.0;id=2;id=1". One that comes to no good end three times,
 * whatever the reason, is left as it is, and stays as good as it was; the next version tries it again.
 */
internal class Tries(private val version: String, kept: String?) {
    private val counts = LinkedHashMap<String, Int>()

    init {
        val parts = kept.orEmpty().split(';')
        if (parts.first() == version) for (part in parts.drop(1)) {
            val (id, count) = part.split('=').takeIf { it.size == 2 } ?: continue
            counts[id] = count.toIntOrNull() ?: MOST
        }
    }

    fun may(id: String): Boolean = (counts[id] ?: 0) < MOST
    fun begins(id: String): String = told { counts[id] = (counts[id] ?: 0) + 1 }
    fun done(id: String): String = told { counts.remove(id) }

    private fun told(change: () -> Unit): String {
        change()
        return (listOf(version) + counts.map { (id, count) -> "$id=$count" }).joinToString(";")
    }

    private companion object {
        const val MOST = 3
    }
}
