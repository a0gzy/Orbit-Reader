package dev.orbit.reader.stats

import dev.orbit.reader.core.ReadingReport
import dev.orbit.reader.core.ReportDevice

/** What the ids of all programs for a computer begin with. */
private const val COMPUTER = "desktop"

/** Which places of a list go into one: all computers into that of the first of them. */
private fun List<ReportDevice>.together(): List<List<Int>> {
    val desks = indices.filter { this[it].device.startsWith(COMPUTER) }
    return indices.filter { it !in desks || it == desks.first() }.map { if (it in desks) desks else listOf(it) }
}

/**
 * The computer as one device. Every program that counts reading has an id of its own, and a new one for Windows does not take over that of the old:
 * without this there would be "Компьютер 1" and "Компьютер 2" for the one that stands on the table.
 */
internal fun List<ReportDevice>.oneComputer(): List<ReportDevice> = if (count { it.device.startsWith(COMPUTER) } < 2) this else together().map { places ->
    if (places.size == 1) this[places[0]]
    else ReportDevice(COMPUTER, places.any { this[it].own }, places.sumOf { this[it].seconds }, places.sumOf { this[it].words.toLong() }.toULong())
}

/** The same for a whole report; its bars tell what was read on every device, one by one in the order of the devices. */
internal fun ReadingReport.oneComputer(): ReadingReport {
    val one = devices.oneComputer()
    if (one.size == devices.size) return this
    val places = devices.together()
    return copy(devices = one, bars = bars.map { bar -> if (bar.devices.size != devices.size) bar else bar.copy(devices = places.map { all -> all.sumOf { bar.devices[it] } }) })
}
