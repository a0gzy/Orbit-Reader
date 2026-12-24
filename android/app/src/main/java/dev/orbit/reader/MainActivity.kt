package dev.orbit.reader

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.orbit.reader.look.OrbitTheme
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.look.sky
import dev.orbit.reader.ui.KeepScreenLock

class MainActivity : ComponentActivity() {
    /**
     * Set by the reader while a book is open: receives +1 for volume down and
     * -1 for volume up and tells whether it used the key.
     */
    var volumeKeys: ((Int) -> Boolean)? = null

    /** A book file another app asked us to open ("Открыть с помощью"). */
    private var incoming by mutableStateOf<Uri?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) incoming = viewed(intent)
        val app = application as OrbitApp
        setContent {
            app.program.fold(
                onSuccess = { program ->
                    KeepScreenLock(this, app.settings)
                    Orbit(program, incoming) { incoming = null }
                },
                onFailure = { OrbitTheme(app.settings.look, app.settings.lampPalette) { Broken(it.message ?: it.toString()) } },
            )
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        viewed(intent)?.let { incoming = it }
    }

    private fun viewed(intent: Intent?): Uri? =
        intent?.takeIf { it.action == Intent.ACTION_VIEW || it.action == Intent.ACTION_SEND }
            ?.let {
                it.data ?: it.clipData?.takeIf { clip -> clip.itemCount > 0 }?.getItemAt(0)?.uri
                    ?: androidx.core.content.IntentCompat.getParcelableExtra(it, Intent.EXTRA_STREAM, Uri::class.java)
            }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val direction = when (event.keyCode) {
            KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_PAGE_DOWN -> +1
            KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_PAGE_UP -> -1
            else -> 0
        }
        val handler = volumeKeys
        if (direction != 0 && handler != null) {
            // The key release is swallowed too, or the system shows its volume panel.
            if (event.action != KeyEvent.ACTION_DOWN) return true
            if (handler(direction)) return true
        }
        return super.dispatchKeyEvent(event)
    }
}

@Composable
private fun Broken(message: String) {
    Box(Modifier.fillMaxSize().sky().safeDrawingPadding().padding(32.dp), contentAlignment = Alignment.Center) {
        Words("Библиотека не открылась.\n$message", sayLetters(17f))
    }
}
