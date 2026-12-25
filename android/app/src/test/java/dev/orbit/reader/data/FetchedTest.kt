package dev.orbit.reader.data

import dev.orbit.reader.say.Language
import dev.orbit.reader.say.Say
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

class FetchedTest {
    @Test
    fun tellsHowMuchIsHere() {
        assertEquals(listOf("8,4 из 21,8 МБ", "0,0 из 21,8 МБ", "3,1 МБ"), listOf(8_400_000L to 21_761_272L, 1L to 21_761_272L, 3_100_000L to 0L).map { (got, whole) -> fetchedTold(got, whole).replace('\u00A0', ' ') })
    }

    @Test
    fun theNumbersAreWrittenAsInTheLanguage() {
        Say.language = Language.En
        try {
            assertTrue(fetchedTold(8_000_000, 21_761_272).let { "8.0" in it && "21.8" in it })
        } finally {
            Say.language = Language.Ru
        }
    }

    /** What went wrong is a state: it is told anew in whatever language the app speaks by then. */
    @Test
    fun aFailureIsKeptAsWhatHasHappened() {
        assertEquals(Fetched.Failed(Fault.Refused, "503"), failed(Trouble(Fault.Refused, "503")))
        assertEquals("GitHub ответил ошибкой 503, попробуйте позже", failed(Trouble(Fault.Refused, "503")).why)
        assertEquals("Установщик не открылся: no activity", Fetched.Failed(Fault.NotOpened, "no activity").why)
        // Nobody has foreseen this one: it is told as it came.
        assertEquals("out of luck", failed(IllegalStateException("out of luck")).why)
        // Every one has words of its own, and none of them is the name of a key.
        val told = Fault.entries.filter { it != Fault.Other }.map { Fetched.Failed(it).why }
        assertTrue("$told", told.toSet().size == told.size && told.none { it.isEmpty() || it.startsWith("app.") })
    }

    /** The app looks for a file with the very name the release gives it. */
    @Test
    fun theReleaseNamesItsFileLikeThat() {
        assertEquals("OrbitReader-0.7.0.apk", releaseFile("0.7.0"))
        val release = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, ".github/workflows/release.yml") }.firstOrNull { it.isFile }
        assumeTrue(release != null)
        assertTrue(releaseFile("\${{ needs.version.outputs.version }}") in release!!.readText())
    }
}
