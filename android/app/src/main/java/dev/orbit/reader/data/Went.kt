package dev.orbit.reader.data

import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.say.t
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

// How the exchange went: a state that the app can ask, and the words that are made of it when somebody looks. Nobody has to read a sentence to know
// what has happened. Plain, without Android.

/** How the last round with a cloud went, and when it was over. Where there was none yet stands null. */
data class Went(val how: How, val at: Long) {
    /** Their names are kept in the preferences: do not rename them. */
    enum class How {
        Done,
        /** Something did not get through; the next round tries again. */
        Part,
        Offline,
        /** The cloud does not accept the sign-in of this device any more: only a new one helps. */
        SignedOut,
        /** Android did not hand out the sign-in that is kept here. That passes. */
        Locked,
    }

    /** Anything but a round that has brought everything here and there. */
    val wrong: Boolean get() = how != How.Done

    /** As it outlives the program: "Done|1766560800000". */
    fun kept(): String = "${how.name}|$at"

    companion object {
        /** What [kept] has written. Null for nothing, and for what nobody can read: the next round tells anew. */
        fun read(kept: String?): Went? {
            val parts = kept?.split('|')?.takeIf { it.size == 2 } ?: return null
            val how = How.entries.firstOrNull { it.name == parts[0] } ?: return null
            val at = parts[1].toLongOrNull()?.takeIf { it > 0 } ?: return null
            return Went(how, at)
        }
    }
}

/** What a trouble of the core means for the whole round with a cloud. */
internal fun howOf(code: String?): Went.How = when (code) {
    null -> Went.How.Done
    "cloud.signed_out" -> Went.How.SignedOut
    "cloud.offline", "cloud.late" -> Went.How.Offline
    else -> Went.How.Part
}

/** "Обмен был в 12:40", or what went wrong with this cloud. When it was another day the day stands there. */
internal fun wentTold(went: Went, cloud: CloudKind, now: Long = System.currentTimeMillis()): String = when (went.how) {
    Went.How.Done -> exchangeTold(went.at, now)
    Went.How.Part -> t("app.cloud.went.part", "time" to moment(went.at, now))
    Went.How.Offline -> t("app.cloud.went.offline", "time" to moment(went.at, now), *named(cloud))
    Went.How.SignedOut -> t("cloud.refused", *named(cloud))
    Went.How.Locked -> t("app.cloud.went.locked", "time" to moment(went.at, now), *named(cloud))
}

/** "Обмен был в 12:40", "Обмен был 22 декабря". */
internal fun exchangeTold(at: Long, now: Long = System.currentTimeMillis()): String = when {
    dayOf(at) == dayOf(now) -> t("cloud.last.time", "time" to clock(at))
    dayOf(at).year == dayOf(now).year -> t("cloud.last.day", "day" to dayTold(dayOf(at)))
    else -> t("cloud.last.year", "year" to dayOf(at).year)
}

/** "12:40", or the day when that was not today. */
private fun moment(at: Long, now: Long): String = if (dayOf(at) == dayOf(now)) clock(at) else dayTold(dayOf(at))

private fun dayTold(day: LocalDate): String =
    t("ui.date", "day" to if (day.dayOfMonth == 1) t("ui.day.first") else day.dayOfMonth, "month" to dev.orbit.reader.say.pick("ui.months.of", day.monthValue - 1))

/**
 * The last round as 0.6.0 and 0.7.0 have kept it: the finished sentence, and its moment beside it. It is read once, after the update, and only here
 * somebody still looks at the words: they are those that these versions wrote, whatever the app says by now. Null for a sentence that nobody knows,
 * and for one without its moment, because its time alone does not tell the day.
 */
internal fun wentOf(sentence: String?, at: Long): Went? {
    if (sentence == null || at <= 0) return null
    val how = when {
        sentence.startsWith("Синхронизировано") -> Went.How.Done
        sentence.startsWith("Отправлено не всё") -> Went.How.Part
        sentence.startsWith("Нет связи") -> Went.How.Offline
        sentence.startsWith("Войдите в Dropbox заново") -> Went.How.SignedOut
        sentence.startsWith("Android сейчас не отдаёт") -> Went.How.Locked
        else -> return null
    }
    return Went(how, at)
}

/** "12:40": a moment on the clock, with 24 hours in every language. */
internal fun clock(at: Long): String = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).let { "%02d:%02d".format(java.util.Locale.ROOT, it.hour, it.minute) }

private fun dayOf(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
/** The short message in the reader after a round that carried the open book. Of several clouds the one counts that wants something. */
internal fun noticeTold(ends: Map<CloudKind, Went.How>, now: Long): String {
    val refused = ends.entries.firstOrNull { it.value == Went.How.SignedOut }?.key
    val wrong = ends.entries.firstOrNull { it.value != Went.How.Done }?.key
    return when {
        refused != null -> t("app.cloud.notice.refused", *named(refused))
        wrong != null -> t("app.cloud.notice.later", *named(wrong))
        ends.size > 1 -> t("app.cloud.notice.both", "time" to clock(now))
        else -> t("app.cloud.notice.done", "time" to clock(now), *named(ends.keys.firstOrNull() ?: CloudKind.DROPBOX))
    }
}
