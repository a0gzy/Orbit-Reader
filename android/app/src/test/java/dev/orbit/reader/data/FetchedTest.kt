package dev.orbit.reader.data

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

    /** The app looks for a file with the very name the release gives it. */
    @Test
    fun theReleaseNamesItsFileLikeThat() {
        assertEquals("OrbitReader-0.7.0.apk", releaseFile("0.7.0"))
        val release = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, ".github/workflows/release.yml") }.firstOrNull { it.isFile }
        assumeTrue(release != null)
        assertTrue(releaseFile("\${{ needs.version.outputs.version }}") in release!!.readText())
    }
}
