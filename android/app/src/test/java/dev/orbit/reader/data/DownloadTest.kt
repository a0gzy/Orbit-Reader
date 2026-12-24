package dev.orbit.reader.data

import com.sun.net.httpserver.HttpServer
import java.io.File
import java.io.IOException
import java.net.InetSocketAddress
import java.nio.file.Files
import java.util.concurrent.Executors
import kotlin.random.Random
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class DownloadTest {
    private val body = Random(7).nextBytes(700_000)
    private val folder = Files.createTempDirectory("orbit-download").toFile()
    private val file = File(folder, "updates/OrbitReader-9.9.9.apk")
    private val part = File(file.path + ".part")
    private val asked = mutableListOf<String?>()
    private val hands = Executors.newCachedThreadPool()
    /** How many bytes of an answer are sent before the server hangs up; null: all of them. */
    private var breaksAfter: Int? = null
    private var slow = false
    private var answers: Int? = null

    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        executor = hands
        createContext("/") { ask ->
            val range = ask.requestHeaders.getFirst("Range")
            asked += range
            val from = range?.removePrefix("bytes=")?.removeSuffix("-")?.toInt() ?: 0
            try {
                when {
                    answers != null -> ask.sendResponseHeaders(answers!!, -1)
                    from >= body.size -> {
                        ask.responseHeaders.add("Content-Range", "bytes */${body.size}")
                        ask.sendResponseHeaders(416, -1)
                    }
                    else -> {
                        ask.sendResponseHeaders(if (range == null) 200 else 206, (body.size - from).toLong())
                        val rest = body.copyOfRange(from, body.size)
                        val piece = if (slow) 10_000 else rest.size
                        for (at in 0 until minOf(rest.size, breaksAfter ?: rest.size) step piece) {
                            ask.responseBody.write(rest, at, minOf(piece, rest.size - at, (breaksAfter ?: rest.size) - at))
                            ask.responseBody.flush()
                            if (slow) Thread.sleep(50)
                        }
                    }
                }
                ask.close()
            } catch (_: IOException) {
                // The other side has hung up.
            } catch (_: InterruptedException) {
            }
        }
        start()
    }
    private val address = "http://127.0.0.1:${server.address.port}/OrbitReader-9.9.9.apk"

    @After
    fun close() {
        server.stop(0)
        hands.shutdownNow()
        folder.deleteRecursively()
    }

    private fun fetch(tell: (Long, Long) -> Unit = { _, _ -> }) = runBlocking { withTimeout(20_000) { download(address, file, "test") { got, whole -> tell(got, whole) } } }

    private fun failure(): String = try {
        fetch()
        "none"
    } catch (failure: Exception) {
        troubleTold(failure)
    }

    @Test
    fun bringsTheWholeFile() {
        val told = mutableListOf<Pair<Long, Long>>()
        fetch { got, whole -> told += got to whole }
        assertArrayEquals(body, file.readBytes())
        assertFalse(part.exists())
        assertEquals(0L to body.size.toLong(), told.first())
        assertEquals(listOf<String?>(null), asked)
    }

    @Test
    fun goesOnWhereItWasBrokenOff() {
        breaksAfter = 300_000
        assertEquals("Связь прервалась, попробуйте ещё раз", failure())
        assertFalse(file.exists())
        val here = part.length()
        assertTrue("$here", here in 1L..300_000L)
        breaksAfter = null
        val told = mutableListOf<Pair<Long, Long>>()
        fetch { got, whole -> told += got to whole }
        assertEquals("bytes=$here-", asked.last())
        assertEquals(here to body.size.toLong(), told.first())
        assertArrayEquals(body, file.readBytes())
    }

    @Test
    fun aWholePartOnlyGetsItsName() {
        part.parentFile!!.mkdirs()
        part.writeBytes(body)
        fetch()
        assertArrayEquals(body, file.readBytes())
        assertFalse(part.exists())
    }

    @Test
    fun aPartOfAnotherFileIsThrownAway() {
        part.parentFile!!.mkdirs()
        part.writeBytes(body + body)
        assertEquals("Файл скачался с ошибкой, попробуйте ещё раз", failure())
        assertFalse(part.exists())
        fetch()
        assertArrayEquals(body, file.readBytes())
    }

    @Test
    fun saysWhatWentWrong() {
        answers = 404
        assertEquals("Файла этой версии на GitHub пока нет", failure())
        answers = 503
        assertEquals("GitHub ответил ошибкой 503, попробуйте позже", failure())
        server.stop(0)
        assertEquals("Нет связи с GitHub", failure())
        assertEquals("На устройстве не хватает места", troubleTold(IOException("write failed: ENOSPC (No space left on device)")))
        assertFalse(file.exists())
    }

    /** "Остановить" in the middle: it is over at once, nothing more is written, and what is here is of use the next time. */
    @Test
    fun stopsInTheMiddle() = runBlocking {
        slow = true
        val way = launch(Dispatchers.IO) {
            download(address, file, "test") { _, _ -> }
            fail("nobody has stopped it")
        }
        withTimeout(5_000) { while (part.length() < 30_000) delay(10) }
        withTimeout(3_000) { way.cancelAndJoin() }
        val here = part.length()
        delay(300)
        assertEquals(here, part.length())
        assertFalse(file.exists())
        slow = false
        download(address, file, "test") { _, _ -> }
        assertEquals("bytes=$here-", asked.last())
        assertArrayEquals(body, file.readBytes())
    }
}
