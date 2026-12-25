package dev.orbit.reader.data

import java.time.LocalDate
import java.time.ZoneId
import java.util.Locale
import org.junit.rules.ExternalResource

/** Times and dates are written as on a Russian device, "12:40" and "21.12.2026", whatever the machine speaks that runs the tests. */
class RussianClock : ExternalResource() {
    private val kinds = Locale.Category.entries
    private lateinit var before: Locale
    private lateinit var each: List<Locale>

    override fun before() {
        before = Locale.getDefault()
        each = kinds.map(Locale::getDefault)
        Locale.setDefault(Locale.forLanguageTag("ru-RU"))
    }

    override fun after() {
        Locale.setDefault(before)
        for ((kind, locale) in kinds.zip(each)) Locale.setDefault(kind, locale)
    }

    /** The moment at which such a clock shows this; today when nothing else is said. */
    fun at(hour: Int, minute: Int, day: LocalDate = LocalDate.now()): Long = day.atTime(hour, minute).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
}
