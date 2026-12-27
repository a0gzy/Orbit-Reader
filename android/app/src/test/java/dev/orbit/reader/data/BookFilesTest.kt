package dev.orbit.reader.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BookFilesTest {
    @Test
    fun knowsWhatTheCoreCanRead() {
        for (name in listOf("a.epub", "Море. Том 2.FB2", "a.txt", "a.md", "a.fb2.zip", "photos.zip")) assertTrue(name, isBookFile(name))
        for (name in listOf("a.PDF", "a.cbz", "a.xhtml", "a.htm", "a.html", "a.markdown")) assertTrue(name, isBookFile(name))
        for (name in listOf("a.rtf", "zip", "a.fb2.rar", "book", "")) assertFalse(name, isBookFile(name))
    }

    @Test
    fun onlySomeArchivesSayWhatIsInThem() {
        for (name in listOf("photos.zip", "photos.jpg.zip", "Книга 1.zip")) assertTrue(name, isUncertain(name))
        for (name in listOf("a.fb2.zip", "Море.EPUB.Zip", "a.epub", "a.txt")) assertFalse(name, isUncertain(name))
    }

    @Test
    fun callsABookByItsFile() {
        assertEquals("Море. Том 2", titleOf("Море. Том 2.FB2.zip"))
        assertEquals("Море", titleOf("Море.epub"))
        assertEquals("photos.jpg", titleOf("photos.jpg.zip"))
        // The same names as in the core, or a title would change as soon as somebody has looked into the file.
        assertEquals("The quiet sea", titleOf("The_quiet__sea_.txt.zip"))
        assertEquals("What now Part 2", titleOf("What now_ Part 2.fb2"))
        assertEquals("__", titleOf("__.txt"))
        assertEquals("FB2", kindOf("a.fb2.zip"))
        assertEquals("EPUB", kindOf("a.Epub"))
        assertEquals("ZIP", kindOf("a.zip"))
        assertEquals("", kindOf("a"))
    }

    /** Gives at most three bytes at a time, as a slow app may. */
    private fun slow(bytes: ByteArray) = object : java.io.ByteArrayInputStream(bytes) {
        override fun read(b: ByteArray, off: Int, len: Int): Int = super.read(b, off, minOf(len, 3))
    }

    @Test
    fun readsAFileWhateverIsSaidAboutItsSize() {
        val bytes = ByteArray(100) { it.toByte() }
        // Rightly, not at all, too little, too much.
        for (size in listOf(100L, -1L, 0L, 1L, 40L, 99L, 101L, 120L)) assertTrue("$size", readAll(slow(bytes), size, 120).contentEquals(bytes))
        assertTrue(readAll(slow(bytes), -1, 100).contentEquals(bytes))
        assertEquals(0, readAll(slow(ByteArray(0)), -1, 100).size)
        for (size in listOf(100L, -1L, 10L)) assertTrue("$size", runCatching { readAll(slow(bytes), size, 99) }.exceptionOrNull() is IllegalStateException)
    }

    @Test
    fun givesAnEndingToFilesWithoutOne() {
        assertEquals("4_589.epub", withEnding("4_589", "application/epub+zip"))
        assertEquals("book.fb2", withEnding("book", "application/x-fictionbook+xml; charset=utf-8"))
        assertEquals("book.fb2.zip", withEnding("book", "application/fb2+zip"))
        assertEquals("book.zip", withEnding("book", "Application/Zip"))
        assertEquals("book.txt", withEnding("book", "text/plain"))
        // The name knows better than the type, and nobody knows what an unknown one is.
        assertEquals("book.fb2.zip", withEnding("book.fb2.zip", "application/octet-stream"))
        assertEquals("book", withEnding("book", "application/octet-stream"))
        assertEquals("book.pdf", withEnding("book.pdf", null))
        assertEquals("book.pdf", withEnding("book", "application/pdf"))
        assertEquals("book.cbz", withEnding("book", "application/vnd.comicbook+zip"))
    }
}
