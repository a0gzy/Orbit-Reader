package dev.orbit.reader.ui

import android.app.Activity
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.orbit.reader.data.ScreenLock
import dev.orbit.reader.data.Settings
import dev.orbit.reader.say.t
import kotlinx.coroutines.delay

/**
 * Whether the system leaves a frozen screen as it stands. Some turn it upright
 * instead (the MuMu emulator does), and freezing it again and again would keep
 * the screen turning to and fro; upright or sideways is enough for them.
 */
private var freezes = true

/** Upright or sideways, with the sensor choosing which side is up. */
private fun turning(lock: ScreenLock): Int = when (lock) {
    ScreenLock.Free -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    ScreenLock.Portrait -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
    ScreenLock.Landscape -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
}

/**
 * Keeps the screen upright or sideways as the reader chose, in every part of
 * the app and after a restart. Until the screen stands the right way the
 * sensor picks which side is up, so it never starts upside down; then it is
 * frozen and stays put. While the app is away it is not frozen: "as it is
 * now" would mean the way the home screen stands at the return.
 */
@Composable
fun KeepScreenLock(activity: Activity?, settings: Settings) {
    val lock = settings.screenLock
    val now = LocalConfiguration.current.orientation
    var shown by remember { mutableStateOf(false) }
    LifecycleResumeEffect(activity, lock) {
        shown = true
        onPauseOrDispose {
            shown = false
            activity?.requestedOrientation = turning(lock)
        }
    }
    LaunchedEffect(activity, lock, now, shown) {
        if (activity == null || !shown) return@LaunchedEffect
        val wanted = if (lock == ScreenLock.Landscape) Configuration.ORIENTATION_LANDSCAPE else Configuration.ORIENTATION_PORTRAIT
        if (lock == ScreenLock.Free || now != wanted) {
            val frozen = activity.requestedOrientation == ActivityInfo.SCREEN_ORIENTATION_LOCKED
            if (frozen && lock != ScreenLock.Free && !activity.isInMultiWindowMode) freezes = false
            // Locked, this runs again once the screen has turned.
            activity.requestedOrientation = turning(lock)
        } else if (freezes) {
            delay(SETTLE_MILLIS)
            activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LOCKED
        }
    }
}

/** Locks the screen the way it is held now, or lets it turn again. */
fun toggleScreenLock(settings: Settings, now: Configuration) {
    settings.screenLock = when {
        settings.screenLock != ScreenLock.Free -> ScreenLock.Free
        now.orientation == Configuration.ORIENTATION_LANDSCAPE -> ScreenLock.Landscape
        else -> ScreenLock.Portrait
    }
}

/** What a tap on the button will do. */
fun lockLabel(lock: ScreenLock): String =
    if (lock == ScreenLock.Free) t("app.charts.screen.lock.button") else t("app.charts.screen.free.button")

/** What a tap on the button has just done, in words. */
fun screenLockText(lock: ScreenLock): String = when (lock) {
    ScreenLock.Free -> t("app.charts.screen.free.done")
    ScreenLock.Portrait -> t("app.charts.screen.upright.done")
    ScreenLock.Landscape -> t("app.charts.screen.sideways.done")
}

/** Lets the turn of the screen come to its end before it is frozen. */
private const val SETTLE_MILLIS = 400L
