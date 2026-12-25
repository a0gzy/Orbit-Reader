package dev.orbit.reader.data

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.orbit.reader.core.CodeAnswer
import dev.orbit.reader.core.GoogleClient
import dev.orbit.reader.core.ShortCode
import dev.orbit.reader.core.googleBeginLogin
import dev.orbit.reader.core.googlePollLogin
import dev.orbit.reader.say.t
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Signing in to Google goes without its services on this device: Google gives a short code, somebody types it on a page of Google, here or on any other
 * device, and the app asks from time to time whether that is done. It goes on while the browser is in front.
 */
@Stable
class GoogleEntry internal constructor(private val scope: CoroutineScope, private val client: () -> GoogleClient, private val entered: (refresh: String) -> Unit) {
    /** The code to type and the page for it. Null when nobody signs in just now, and until Google has given one. */
    var code by mutableStateOf<ShortCode?>(null)
        private set
    /** Google is asked for a code. */
    var busy by mutableStateOf(false)
        private set
    /** Why it came to nothing the last time. */
    var error by mutableStateOf<String?>(null)
        private set
    private var asking: Job? = null

    fun begin() {
        asking?.cancel()
        code = null
        error = null
        busy = true
        asking = scope.launch {
            val short = withContext(Dispatchers.IO) { runCatching { googleBeginLogin(client()) } }
            busy = false
            short.onSuccess { code = it; error = wait(it) }.onFailure { error = told(it) }
            code = null
        }
    }

    /** Asks until there is an answer. Null when somebody is signed in now, otherwise why not. */
    private suspend fun wait(short: ShortCode): String? {
        var pause = short.every.toLong().coerceIn(1, 60)
        val end = System.currentTimeMillis() + short.lasts.toLong() * 1000
        while (System.currentTimeMillis() < end) {
            delay(pause * 1000)
            val answer = withContext(Dispatchers.IO) { runCatching { googlePollLogin(client(), short.device) } }
            answer.onFailure { if (it.code !in PASSING) return told(it) }
            when (val said = answer.getOrNull()) {
                CodeAnswer.Slower -> pause += 5
                CodeAnswer.Denied -> return t("cloud.trouble.page.denied")
                CodeAnswer.Over -> break
                // The Keystore may refuse to keep it: said here, and not a crash.
                is CodeAnswer.In -> return runCatching { entered(said.refresh) }.exceptionOrNull()?.let(::told)
                CodeAnswer.Waiting, null -> {}
            }
        }
        return t("app.cloud.code.over")
    }

    fun stop() {
        asking?.cancel()
        asking = null
        code = null
        busy = false
        error = null
    }

    private companion object {
        /** No network in between is no end: whoever goes to the browser may lose it for a moment. */
        val PASSING = setOf("cloud.offline", "cloud.late", "cloud.busy", "cloud.broken_off")
    }
}
