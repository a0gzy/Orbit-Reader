package dev.orbit.reader.library

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.data.told
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit

/**
 * Books on their way out of Dropbox, and those that did not come. There is one for the whole app, in a scope that lives as long: what was
 * begun goes on when its page is left, and the library and the page about Dropbox know the same. All of it runs on the main thread;
 * `bring` does its work beside it and gives the id a book has on this device.
 */
@Stable
class Fetches(private val scope: CoroutineScope, private val bring: suspend (Book) -> Result<String>) {
    /** Those that are coming now, and those that wait for their turn. */
    var coming by mutableStateOf<Set<String>>(emptySet())
        private set
    var waiting by mutableStateOf<Set<String>>(emptySet())
        private set
    /** Why a book did not come, until it is asked for again. */
    var failed by mutableStateOf<Map<String, String>>(emptyMap())
        private set
    /** How many books were asked for since nothing was under way; how many of them are here now, and how many did not come. */
    var asked by mutableIntStateOf(0)
        private set
    var came by mutableIntStateOf(0)
        private set
    var missed by mutableIntStateOf(0)
        private set
    val busy: Boolean get() = coming.isNotEmpty() || waiting.isNotEmpty()

    private val two = Semaphore(2)
    private val wishes = HashMap<String, (String) -> Unit>()
    private val turns = HashMap<String, Job>()

    /** Brings a book. `then` gets its id as soon as it is here; asked again while it is coming, the last wish counts. */
    fun fetch(book: Book, then: ((String) -> Unit)? = null) {
        val id = book.id
        if (then != null) wishes[id] = then
        if (id in coming || id in waiting) return
        if (!busy) {
            asked = 0
            came = 0
            missed = 0
        }
        asked++
        failed = failed - id
        waiting = waiting + id
        turns[id] = scope.launch {
            val result = try {
                two.withPermit {
                    waiting = waiting - id
                    coming = coming + id
                    try {
                        bring(book)
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (failure: Exception) {
                        Result.failure(failure)
                    }
                }
            } finally {
                waiting = waiting - id
                coming = coming - id
            }
            turns.remove(id)
            val wish = wishes.remove(id)
            result.onSuccess {
                came++
                wish?.invoke(it)
            }.onFailure {
                missed++
                failed = failed + (id to told(it))
            }
        }
    }

    /** Nobody waits for it any more; it comes all the same. */
    fun forget(book: Book) {
        wishes.remove(book.id)
    }

    /** Takes back the wish for a book whose turn has not come. One that is on its way comes all the same: the core cannot stop it. */
    fun drop(book: Book) = drop(book.id)

    /** The same for all that wait. */
    fun stop() = waiting.toList().forEach(::drop)

    private fun drop(id: String) {
        if (id !in waiting) return
        waiting = waiting - id
        wishes.remove(id)
        asked--
        turns.remove(id)?.cancel()
    }
}
