package dev.orbit.reader.data

import dev.orbit.reader.core.CloudKind
import dev.orbit.reader.data.Went.How
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test

class WentTest {
    @get:Rule val russian = RussianClock()

    private val day = LocalDate.of(2026, 12, 21)

    /** What the screens say of a round with a cloud. */
    private fun told(how: How, cloud: CloudKind = CloudKind.DROPBOX, now: Long = russian.at(23, 59, day)) = wentTold(Went(how, russian.at(12, 40, day)), cloud, now).replace('\u00A0', ' ')

    /** What the versions up to 0.7.1 have kept as a sentence. */
    private val said = mapOf(
        How.Done to "Синхронизировано в 12:40",
        How.Part to "Отправлено не всё (12:40), повторим позже",
        How.Offline to "Нет связи с Dropbox (12:40)",
        How.SignedOut to "Войдите в Dropbox заново",
        How.Locked to "Android сейчас не отдаёт сохранённый вход в Dropbox (12:40)",
    )

    @Test
    fun everyEndOfARoundHasItsWordsForBothClouds() {
        val dropbox = listOf(
            "Обмен был в 12:40", "Отправлено не всё (12:40), повторим позже", "Нет связи с Dropbox (12:40)", "Dropbox просит войти заново",
            "Android сейчас не отдаёт сохранённый вход в Dropbox (12:40)",
        )
        assertEquals(dropbox, How.entries.map { told(it) })
        val drive = listOf(
            "Обмен был в 12:40", "Отправлено не всё (12:40), повторим позже", "Нет связи с Google (12:40)", "Google просит войти заново",
            "Android сейчас не отдаёт сохранённый вход в Google Диск (12:40)",
        )
        assertEquals(drive, How.entries.map { told(it, CloudKind.DRIVE) })
    }

    @Test
    fun ofAnotherDayTheDayIsToldAndNotTheTime() {
        val next = russian.at(0, 0, day.plusDays(1))
        assertEquals("Обмен был 21 декабря", told(How.Done, now = next))
        assertEquals("Нет связи с Dropbox (21 декабря)", told(How.Offline, now = next))
        assertEquals("Обмен был в 2026 году", told(How.Done, now = russian.at(12, 40, day.plusYears(1))))
        // Asked for without a day it is the one that is now.
        assertEquals("Обмен был в 00:05", wentTold(Went(How.Done, russian.at(0, 5)), CloudKind.DROPBOX))
    }

    /** The codes of the core say what a round has come to; what nobody knows here is something that did not get through. */
    @Test
    fun aTroubleOfTheCoreIsAnEndOfTheRound() {
        val codes = mapOf(null to How.Done, "cloud.signed_out" to How.SignedOut, "cloud.offline" to How.Offline, "cloud.late" to How.Offline, "cloud.busy" to How.Part, "cloud.full" to How.Part, "inner" to How.Part)
        for ((code, how) in codes) assertEquals("$code", how, howOf(code))
    }

    @Test
    fun theReaderIsToldAboutTheCloudThatWantsSomething() {
        val at = russian.at(12, 40)
        fun notice(vararg ends: Pair<CloudKind, How>) = noticeTold(mapOf(*ends), at).replace('\u00A0', ' ')
        assertEquals("Место отправлено в Dropbox · 12:40", notice(CloudKind.DROPBOX to How.Done))
        assertEquals("Место отправлено в Google Диск · 12:40", notice(CloudKind.DRIVE to How.Done))
        assertEquals("Место отправлено в оба облака · 12:40", notice(CloudKind.DROPBOX to How.Done, CloudKind.DRIVE to How.Done))
        assertEquals("Место сохранено здесь, Google пока не отвечает", notice(CloudKind.DROPBOX to How.Done, CloudKind.DRIVE to How.Offline))
        assertEquals("Место сохранено здесь, Google просит войти заново", notice(CloudKind.DROPBOX to How.Offline, CloudKind.DRIVE to How.SignedOut))
    }

    @Test
    fun onlyARoundThatBroughtEverythingIsAGoodOne() {
        assertEquals(listOf(How.Done), How.entries.filter { !Went(it, 1).wrong })
    }

    @Test
    fun itComesBackAsItWasKept() {
        assertEquals("Done|1766560800000", Went(How.Done, 1766560800000).kept())
        for (how in How.entries) Went(how, 1766560800000).let { assertEquals(it, Went.read(it.kept())) }
        // They lie in the preferences of people under these names.
        assertEquals(listOf("Done", "Part", "Offline", "SignedOut", "Locked"), How.entries.map { it.name })
    }

    @Test
    fun whatNobodyCanReadIsNoRound() {
        val broken = listOf(null, "", "|", "Done", "Done|", "|1766560800000", "Done|yesterday", "Done|0", "Done|-5", "Done|1766560800000|", "done|1766560800000", "Never|1766560800000", "Синхронизировано в 12:40")
        for (kept in broken) assertNull("$kept", Went.read(kept))
    }

    /** The versions 0.6.0 and 0.7.0 kept the finished sentence, without the day, and the moment beside it. */
    @Test
    fun theSentencesOfOlderVersionsAreUnderstood() {
        val at = russian.at(12, 40, day)
        for ((how, words) in said) assertEquals(words, Went(how, at), wentOf(words, at))
        // The moment beside the words counts, and not the time in them, however the device wrote it.
        assertEquals(Went(How.Done, at), wentOf("Синхронизировано в 9:12", at))
    }

    @Test
    fun aSentenceThatNobodyKnowsTellsNothing() {
        assertNull(wentOf(null, 1766560800000))
        assertNull(wentOf("", 1766560800000))
        assertNull(wentOf("Позиция синхронизирована с Dropbox · 12:40", 1766560800000))
        // Without its moment nobody knows the day of it, and 1970 it was not.
        assertNull(wentOf("Синхронизировано в 12:40", 0))
    }

    @Test
    fun theClockHasTwentyFourHours() {
        assertEquals(listOf("00:00", "09:12", "12:40", "23:59"), listOf(0 to 0, 9 to 12, 12 to 40, 23 to 59).map { (hour, minute) -> clock(russian.at(hour, minute)) })
    }
}
