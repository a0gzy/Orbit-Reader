package dev.orbit.reader.say

import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.roundToLong

// The signs in a number, as the language writes them; text/tests/numbers.<language>.json says how all of it looks, for both programs.

/** A thin space. */
private const val THIN = "\u202F"

/** What stands between thousands. */
private val thousands: String
    get() = when (Say.language) {
        Language.Ru, Language.Es, Language.Fr -> THIN
        Language.De, Language.Pt -> "."
        Language.En, Language.Zh -> ","
    }

/** What stands before the tenths. */
private val tenths: Char get() = if (Say.language == Language.En || Say.language == Language.Zh) '.' else ','

/** 14200 as "14 200"; four digits are split too, so columns of numbers look the same. */
fun grouped(number: Long): String {
    val text = abs(number).toString().reversed().chunked(3).joinToString(thousands.reversed()).reversed()
    return if (number < 0) "-$text" else text
}

/** So many places after the comma at most, and only when needed: "1,5", "2". */
fun decimal(value: Double, places: Int = 1): String {
    val unit = 10.0.pow(places)
    val whole = (abs(value) * unit).roundToLong()
    val (before, after) = whole / unit.toLong() to (whole % unit.toLong()).toString().padStart(places, '0').trimEnd('0')
    return (if (value < 0 && whole != 0L) "-" else "") + grouped(before) + if (after.isEmpty()) "" else "$tenths$after"
}
