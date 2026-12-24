package dev.orbit.reader.settings

import dev.orbit.reader.stats.NBSP
import dev.orbit.reader.stats.duration
import dev.orbit.reader.stats.plural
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
    if (goal <= 0) return "$read$NBSP${plural(read.toLong(), "день", "дня", "дней")}" to "вы${NBSP}читали за${NBSP}две недели"
    val done = days.count { it >= goal }
    if (done == 0) return "Ни${NBSP}разу" to "вы${NBSP}не${NBSP}выполнили бы${NBSP}её за${NBSP}две недели"
    return "$done$NBSP${plural(done.toLong(), "раз", "раза", "раз")}" to "вы${NBSP}выполнили бы${NBSP}её за${NBSP}две недели"
}

private val MONTHS = listOf("января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря")
private val DAYS_OF_WEEK = listOf("понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье")
internal val WEEKDAYS = listOf("пн", "вт", "ср", "чт", "пт", "сб", "вс")

/** The same about one day, for the finger on its column: "2 ч 5 мин" and "понедельник, 21 декабря". */
internal fun dayTold(date: LocalDate, minutes: Float): Pair<String, String> =
    (if (minutes < 1f) "Не${NBSP}читали" else duration(minutes * 60.0)) to "${DAYS_OF_WEEK[date.dayOfWeek.value - 1]}, ${date.dayOfMonth}$NBSP${MONTHS[date.monthValue - 1]}"

/** "Сегодня 20 мин". */
internal fun todayTold(minutes: Float): String = if (minutes < 1f) "Сегодня ещё не${NBSP}читали" else "Сегодня ${duration(minutes * 60.0)}"
