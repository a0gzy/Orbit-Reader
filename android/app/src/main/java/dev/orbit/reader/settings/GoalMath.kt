package dev.orbit.reader.settings

import dev.orbit.reader.say.many
import dev.orbit.reader.say.pick
import dev.orbit.reader.say.t
import dev.orbit.reader.stats.duration
import java.time.LocalDate
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.roundToInt

// The goal of a day on its dial: one turn is three hours, a step five minutes. Without Android.

internal const val DIAL_MINUTES = 180
internal const val DIAL_STEP = 5

/** The goal as a part of the turn; more than three hours stand at its end. */
internal fun dialShare(minutes: Int): Float = (minutes / DIAL_MINUTES.toFloat()).coerceIn(0f, 1f)

/** The place of a finger on the dial, 0 to 1 from the top with the clock. */
internal fun dialTurn(dx: Float, dy: Float): Float = ((atan2(dy, dx) / (2 * PI) + 1.25) % 1).toFloat().let { if (it > 0.9999f) 0f else it }

/** From one place to the next under a finger: over the top there is no way from the whole turn to nothing. Only between two moves of one gesture. */
internal fun dialFollow(last: Float, next: Float): Float = if (abs(next - last) <= 0.5f) next else if (last > 0.5f) 1f else 0f

/**
 * A finger on the dial. Where it took the lamp itself (`byLamp`), the lamp keeps its distance to it and does not move by a touch alone; anywhere
 * else on the ring it comes to the finger, however far it had been.
 */
internal class DialHand(lamp: Float, finger: Float, byLamp: Boolean) {
    private val beside = if (byLamp) lamp - finger else 0f
    var at: Float = if (byLamp) lamp else finger
        private set

    /** The finger is at this part of the turn now. */
    fun follow(finger: Float): Float {
        val turn = (finger + beside) % 1f
        at = dialFollow(at, if (turn < 0f) turn + 1f else turn)
        return at
    }
}

internal fun dialMinutes(share: Float): Int = (share * DIAL_MINUTES / DIAL_STEP).roundToInt() * DIAL_STEP

/** What the last days say about a goal, a large figure and its words: "9 раз" and "вы выполнили бы её за две недели". */
internal fun daysTold(days: List<Float>, goal: Int): Pair<String, String> {
    val read = days.count { it >= 1f }
    if (goal <= 0) return many("ui.days", read) to t("app.settings.goal.read.small")
    val done = days.count { it >= goal }
    if (done == 0) return t("app.settings.goal.never.large") to t("app.settings.goal.never.small")
    return many("app.settings.goal.times.large", done) to t("app.settings.goal.times.small")
}

/** The same about one day, for the finger on its column: "2 ч 5 мин" and "понедельник, 21 декабря". */
internal fun dayTold(date: LocalDate, minutes: Float): Pair<String, String> {
    // In some languages the first day of a month has an ending.
    val day = if (date.dayOfMonth == 1) t("ui.day.first") else "${date.dayOfMonth}"
    val month = t("ui.date", "day" to day, "month" to pick("ui.months.of", date.monthValue - 1))
    return (if (minutes < 1f) t("app.settings.goal.unread.large") else duration(minutes * 60.0)) to t("ui.date.week", "weekday" to pick("ui.weekdays", date.dayOfWeek.value - 1), "date" to month)
}

/** "Сегодня 20 мин". */
internal fun todayTold(minutes: Float): String = if (minutes < 1f) t("app.settings.goal.today.none") else t("app.settings.goal.today", "time" to duration(minutes * 60.0))
