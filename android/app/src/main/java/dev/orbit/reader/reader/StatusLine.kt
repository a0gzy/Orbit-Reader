package dev.orbit.reader.reader

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.text.format.DateFormat
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import dev.orbit.reader.look.sayLetters
import kotlinx.coroutines.delay
import java.util.Date

/** The time of day in the format of the system (12 or 24 hours), updated every minute. */
@Composable
fun rememberClock(): String {
    val context = LocalContext.current
    var text by remember { mutableStateOf(DateFormat.getTimeFormat(context).format(Date())) }
    LaunchedEffect(context) {
        while (true) {
            text = DateFormat.getTimeFormat(context).format(Date())
            val now = System.currentTimeMillis()
            delay(60_000 - now % 60_000 + 50)
        }
    }
    return text
}

/** Battery charge in percent, or null where the system does not tell it. */
@Composable
fun rememberBattery(): Int? {
    val context = LocalContext.current
    var level by remember { mutableStateOf<Int?>(null) }
    DisposableEffect(context) {
        fun read(intent: Intent?) {
            val raw = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
            val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
            level = if (raw >= 0 && scale > 0) raw * 100 / scale else null
        }
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) = read(intent)
        }
        // The broadcast is sticky: registering returns the current state at once.
        read(
            ContextCompat.registerReceiver(
                context, receiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED),
                ContextCompat.RECEIVER_NOT_EXPORTED
            )
        )
        onDispose { context.unregisterReceiver(receiver) }
    }
    return level
}

/** A small battery outline with the charge written inside, as Moon+ shows it. */
@Composable
fun BatteryBadge(level: Int, color: Color) {
    Box(contentAlignment = Alignment.Center) {
        Canvas(Modifier.width(24.dp).height(13.dp)) {
            val stroke = 1.dp.toPx()
            val nub = 2.dp.toPx()
            drawRoundRect(
                color, Offset(stroke / 2 + nub, stroke / 2),
                Size(size.width - stroke - nub, size.height - stroke),
                CornerRadius(3.dp.toPx()), style = Stroke(stroke)
            )
            drawRect(color, Offset(0f, size.height * 0.3f), Size(nub, size.height * 0.4f))
        }
        BasicText("$level", Modifier.padding(start = 2.dp), sayLetters(8.5f, FontWeight.Bold, 9f).copy(color = color), maxLines = 1, softWrap = false)
    }
}
