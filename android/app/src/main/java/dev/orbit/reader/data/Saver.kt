package dev.orbit.reader.data

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.withContext
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * Writes of positions, bookmarks and reading time: one after another in the
 * order they were asked for, and not tied to a screen. The scope of the reader
 * is cancelled the moment the book closes, and with it went the time and the
 * words of the last page; here they are always written.
 */
@OptIn(ExperimentalCoroutinesApi::class)
object Saver {
    private val queue = Dispatchers.IO.limitedParallelism(1)
    private val scope = CoroutineScope(SupervisorJob() + queue)

    /** Queues a write; await the result only if the screen needs it. */
    fun <T> write(block: () -> T): Deferred<T> = scope.async { block() }

    /** Returns once everything queued before is on the disk. */
    suspend fun flush() = withContext(queue) {}
}

/** The hour on the reader's clock as the statistics keep it: yyyymmddhh. */
fun localHour(now: LocalDateTime = LocalDateTime.now()): UInt =
    ((now.year * 100 + now.monthValue) * 10_000 + now.dayOfMonth * 100 + now.hour).toUInt()

/** Today as the statistics count days: yyyymmdd. */
fun localDay(today: LocalDate = LocalDate.now()): UInt =
    (today.year * 10_000 + today.monthValue * 100 + today.dayOfMonth).toUInt()
