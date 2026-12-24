package dev.orbit.reader.stats

import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportBar
import dev.orbit.reader.core.ReportDevice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class DevicesTest {
    private fun device(id: String, minutes: Int, own: Boolean = false) = ReportDevice(id, own, minutes * 60.0, (minutes * 200).toULong())

    private fun report(devices: List<ReportDevice>, vararg bars: List<Double>) = ReadingReport(
        from = 20261221u, to = 20261222u, bars = bars.mapIndexed { at, read -> ReportBar((20261221 + at).toUInt(), read.sum(), 0uL, read, emptyList(), emptyList()) },
        seconds = devices.sumOf { it.seconds }, words = 0uL, wordsPerMinute = 0, previousSeconds = 0.0, previousWords = 0uL, hasEarlier = false, hasLater = false, activeDays = 2u, days = 2u,
        bestDay = null, hours = emptyList(), weekHours = emptyList(), books = emptyList(), devices = devices, undatedSeconds = 0.0, undatedWords = 0uL, byDay = emptyList()
    )

    /** The new program for Windows has an id of its own; the hours of the old one stay with the old one. */
    @Test
    fun twoProgramsAreOneComputer() {
        val all = listOf(device("android-a", 50, own = true), device("desktop-old", 40), device("android-b", 20), device("desktop-new", 5))
        val one = all.oneComputer()
        assertEquals(listOf("android-a" to 3000.0, "desktop" to 2700.0, "android-b" to 1200.0), one.map { it.device to it.seconds })
        assertEquals(9000uL, one[1].words)
        val names = deviceNames(one.map { it.device to it.own }).mapValues { it.value.replace('\u00A0', ' ') }
        assertEquals(listOf("Это устройство", "Компьютер", "Другой Android"), one.map { names[it.device] })
        assertEquals(all.sumOf { it.seconds }, one.sumOf { it.seconds }, 0.001)
    }

    @Test
    fun theBarsGoAlong() {
        val devices = listOf(device("desktop-new", 3), device("android-a", 2, own = true), device("desktop-old", 1))
        val one = report(devices, listOf(120.0, 60.0, 0.0), listOf(60.0, 60.0, 60.0)).oneComputer()
        assertEquals(listOf(listOf(120.0, 60.0), listOf(120.0, 60.0)), one.bars.map { it.devices })
        assertEquals(listOf("desktop", "android-a"), one.devices.map { it.device })
    }

    @Test
    fun oneProgramStaysAsItIs() {
        val devices = listOf(device("desktop-7", 3), device("android-a", 2, own = true))
        assertSame(devices, devices.oneComputer())
        val whole = report(devices, listOf(120.0, 60.0))
        assertSame(whole, whole.oneComputer())
    }
}
