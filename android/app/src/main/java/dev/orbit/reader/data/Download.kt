package dev.orbit.reader.data

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.ConnectException
import java.net.HttpURLConnection
import java.net.URL
import java.net.UnknownHostException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Something went wrong, in words for the reader. */
internal class Trouble(message: String) : IOException(message)

/** The words for whatever stopped a download: those of the system are English and speak of sockets. */
internal fun troubleTold(failure: Throwable): String = when {
    failure is Trouble -> failure.message.orEmpty()
    failure is UnknownHostException || failure is ConnectException -> "Нет связи с GitHub"
    "ENOSPC" in failure.message.orEmpty() -> "На устройстве не хватает места"
    failure is IOException -> "Связь прервалась, попробуйте ещё раз"
    else -> failure.message ?: failure.toString()
}

/**
 * Brings a file from the network to `to`. It grows beside it as ".part" and gets its name only when it is whole; a try that was broken off is
 * taken up where it ended. `tell` hears how many bytes are here and how many there will be, 0 when nobody has said that.
 */
internal suspend fun download(from: String, to: File, agent: String, tell: suspend (Long, Long) -> Unit): Unit = withContext(Dispatchers.IO) {
    coroutineScope {
        to.parentFile?.mkdirs()
        val part = File(to.path + ".part")
        val line = URL(from).openConnection() as HttpURLConnection
        // A read that waits for the network does not hear that nobody wants the file any more.
        val guard = launch { try { awaitCancellation() } finally { line.disconnect() } }
        try {
            line.connectTimeout = 15_000
            line.readTimeout = 30_000
            line.setRequestProperty("User-Agent", agent)
            var got = if (part.isFile) part.length() else 0L
            if (got > 0) line.setRequestProperty("Range", "bytes=$got-")
            val answer = line.responseCode
            when (answer) {
                HttpURLConnection.HTTP_PARTIAL -> {}
                HttpURLConnection.HTTP_OK -> got = 0
                // There is nothing after what is here: it was whole already, or it is not the same file any more.
                416 -> if (line.getHeaderField("Content-Range")?.substringAfterLast('/')?.toLongOrNull() != got) {
                    part.delete()
                    throw Trouble("Файл скачался с ошибкой, попробуйте ещё раз")
                }
                HttpURLConnection.HTTP_NOT_FOUND -> throw Trouble("Файла этой версии на GitHub пока нет")
                else -> throw Trouble("GitHub ответил ошибкой $answer, попробуйте позже")
            }
            if (answer != 416) {
                val whole = line.contentLengthLong.let { if (it > 0) got + it else 0L }
                tell(got, whole)
                var told = System.nanoTime()
                line.inputStream.use { input ->
                    FileOutputStream(part, got > 0).use { output ->
                        val piece = ByteArray(64 * 1024)
                        while (true) {
                            val read = input.read(piece)
                            ensureActive()
                            if (read < 0) break
                            output.write(piece, 0, read)
                            got += read
                            val now = System.nanoTime()
                            if (now - told > 80_000_000) {
                                told = now
                                tell(got, whole)
                            }
                        }
                    }
                }
                if (whole > 0 && got != whole) throw Trouble("Связь прервалась, попробуйте ещё раз")
            }
            if (!part.renameTo(to)) throw Trouble("Файл не удалось сохранить")
        } finally {
            guard.cancel()
        }
    }
}
