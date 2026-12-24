package dev.orbit.reader.library

import dev.orbit.reader.core.RemoteBook
import dev.orbit.reader.core.RemotePeek
import dev.orbit.reader.stats.NBSP
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CloudShelfTest {
    private fun file(name: String, here: String? = null) = RemoteBook(name, 1_000uL, "r", "h", "2026-12-20", here)
    private fun book(name: String) = bookOf(file("$name.epub"), null)

    // ---- What the page shows.

    @Test
    fun newFilesStandApart() {
        val files = listOf(file("a.epub", "1"), file("b.epub"), file("c.epub"))
        val folder = folderOf(files, emptyMap(), "")
        assertEquals(listOf("b.epub", "c.epub"), folder.new.map { it.file.name })
        assertEquals(listOf("a.epub"), folder.here.map { it.file.name })
        assertEquals("1", folder.here[0].here)
        assertEquals(3, folder.all)
    }

    @Test
    fun findsByAllThatIsKnown() {
        val files = listOf(file("lighthouse-01.epub"), file("x.epub"), file("y.fb2", "1"))
        val peeks = mapOf("lighthouse-01.epub" to RemotePeek("Северный маяк", "Лев Островский", "Хроники побережья", 1f, null))
        fun found(query: String) = folderOf(files, peeks, query).let { (it.new + it.here).map { one -> one.file.name } }
        assertEquals(listOf("lighthouse-01.epub"), found("маяк"))
        assertEquals(listOf("lighthouse-01.epub"), found(" ОСТРОВ "))
        assertEquals(listOf("lighthouse-01.epub"), found("хроники"))
        // Nobody has looked into it yet, but its name is known.
        assertEquals(listOf("y.fb2"), found("fb2"))
        assertTrue(found("паром").isEmpty())
        // What is searched does not change how many there are.
        assertEquals(3, folderOf(files, peeks, "паром").all)
    }

    @Test
    fun anArchiveIsABookWhenSomebodyHasFoundOneInIt() {
        val book = RemotePeek("Северный маяк", "Лев Островский", null, null, null)
        val other = RemotePeek("photos", "", null, null, null, other = true)
        // What its name says is enough, as long as nobody knows better.
        assertTrue(isBook(file("a.fb2.zip"), null) && isBook(file("a.epub"), null) && !isBook(file("photos.zip"), null))
        assertTrue(isBook(file("a.zip"), book) && !isBook(file("photos.zip"), other) && !isBook(file("a.fb2.zip"), other))
        // It stands on the shelf already.
        assertTrue(isBook(file("a.zip", "1"), null))
        assertEquals("Море", bookOf(file("Море.fb2.zip"), null).title)
    }

    @Test
    fun whatHasComeStaysWhereItWas() {
        val stays = setOf("b.epub", "c.epub")
        val folder = folderOf(listOf(file("a.epub", "1"), file("b.epub", "2"), file("c.epub")), emptyMap(), "", stays)
        assertEquals(listOf("b.epub", "c.epub"), folder.new.map { it.file.name })
        assertEquals("2", folder.new[0].here)
        assertEquals(listOf("a.epub"), folder.here.map { it.file.name })
    }

    @Test
    fun saysHowItStandsWithAFile() {
        assertEquals("скачиваем", stateWords(FileState.Coming, 5uL))
        assertEquals("в${NBSP}очереди", stateWords(FileState.Waiting, 5uL))
        assertEquals("12,3${NBSP}МБ", stateWords(FileState.New, 12_340_000uL))
        assertEquals("12,3${NBSP}МБ", stateWords(FileState.Failed, 12_340_000uL))
        assertEquals("на${NBSP}полке", stateWords(FileState.Here, 12_340_000uL))
        assertEquals("1${NBSP}КБ", megabytes(12uL))
        assertEquals("840${NBSP}КБ", megabytes(840_000uL))
    }

    @Test
    fun countsOnlyWhatHasCome() {
        assertEquals("Всего 12,3${NBSP}МБ", fetchWords(asked = 0, came = 0, missed = 0, busy = false, left = 3, size = 12_340_000uL))
        assertEquals("Скачано 1 из${NBSP}5", fetchWords(asked = 5, came = 1, missed = 0, busy = true, left = 4, size = 0uL))
        assertEquals("Скачано 1 из${NBSP}5, не${NBSP}вышло 3", fetchWords(asked = 5, came = 1, missed = 3, busy = true, left = 4, size = 0uL))
        // What did not come is told after the end as well.
        assertEquals("Скачано 2 из${NBSP}5, не${NBSP}вышло 3", fetchWords(asked = 5, came = 2, missed = 3, busy = false, left = 3, size = 0uL))
        assertEquals("Все уже на${NBSP}полке", fetchWords(asked = 5, came = 5, missed = 0, busy = false, left = 0, size = 0uL))
    }

    @Test
    fun saysWhereABookBelongs() {
        fun of(series: String?, number: Float?) = bookOf(file("a.epub"), RemotePeek("Маяк", "Лев Островский", series, number, null)).let { volumeOf(it) to originOf(it) }
        assertEquals("Книга${NBSP}2,5" to "Хроники побережья", of("Хроники побережья", 2.5f))
        assertEquals("" to "Хроники побережья", of("Хроники побережья", null))
        // A number without a series says nothing.
        assertEquals("" to "Лев Островский", of(null, 3f))
    }

    @Test
    fun readsTheJournal() {
        assertEquals("12:40" to "Позиция отправлена: Маяк", journalLine("12:40 · Позиция отправлена: Маяк"))
        assertEquals("" to "Без времени", journalLine("Без времени"))
        // A sign in the middle of the words is not the one behind the time.
        assertEquals("" to "Позиция синхронизирована с Dropbox · 12:40", journalLine("Позиция синхронизирована с Dropbox · 12:40"))
    }

    // ---- Bringing books.

    /** Books come when the test says so. */
    private class Post {
        val scope = CoroutineScope(Dispatchers.Unconfined + Job())
        val asked = ArrayList<String>()
        val answers = HashMap<String, CompletableDeferred<Result<String>>>()
        val fetches = Fetches(scope) { book ->
            asked += book.name
            answers.getOrPut(book.name) { CompletableDeferred() }.await()
        }
        fun come(name: String) = answers.getValue(name).complete(Result.success("id-$name"))
        fun fail(name: String, why: String) = answers.getValue(name).complete(Result.failure(IllegalStateException(why)))
    }

    @Test
    fun bringsTwoAtATime() {
        val post = Post()
        for (name in listOf("a", "b", "c")) post.fetches.fetch(book(name))
        assertEquals(listOf("a", "b"), post.asked)
        assertEquals(setOf("cloud:a.epub", "cloud:b.epub"), post.fetches.coming)
        assertEquals(setOf("cloud:c.epub"), post.fetches.waiting)
        assertEquals(0 to 3, post.fetches.came to post.fetches.asked)
        post.come("a")
        assertEquals(listOf("a", "b", "c"), post.asked)
        assertEquals(1 to 3, post.fetches.came to post.fetches.asked)
        post.come("b")
        post.come("c")
        assertFalse(post.fetches.busy)
        assertEquals(3 to 3, post.fetches.came to post.fetches.asked)
        // The next one begins to count anew.
        post.fetches.fetch(book("d"))
        assertEquals(0 to 1, post.fetches.came to post.fetches.asked)
    }

    @Test
    fun whatDidNotComeSaysWhy() {
        val post = Post()
        post.fetches.fetch(book("a"))
        post.fail("a", "Нет связи")
        assertEquals(mapOf("cloud:a.epub" to "Нет связи"), post.fetches.failed)
        assertEquals(0 to 1, post.fetches.came to post.fetches.missed)
        assertFalse(post.fetches.busy)
        // Asked again it is not failed any more.
        post.answers.clear()
        post.fetches.fetch(book("a"))
        assertTrue(post.fetches.failed.isEmpty())
        assertTrue(post.fetches.busy)
        post.come("a")
        assertTrue(post.fetches.failed.isEmpty())
    }

    @Test
    fun takesBackWhatHasNotBegun() {
        val post = Post()
        for (name in listOf("a", "b", "c", "d", "e")) post.fetches.fetch(book(name))
        post.fetches.drop(book("c"))
        assertEquals(setOf("cloud:d.epub", "cloud:e.epub"), post.fetches.waiting)
        assertEquals(4, post.fetches.asked)
        // One that is on its way cannot be stopped.
        post.fetches.drop(book("a"))
        assertTrue("cloud:a.epub" in post.fetches.coming)
        post.come("a")
        assertEquals(listOf("a", "b", "d"), post.asked)
        post.fetches.stop()
        assertTrue(post.fetches.waiting.isEmpty())
        post.come("b")
        post.come("d")
        assertFalse(post.fetches.busy)
        assertEquals(3 to 3, post.fetches.came to post.fetches.asked)
        assertTrue(post.fetches.failed.isEmpty())
        // Wanted after all, it comes like any other.
        post.fetches.fetch(book("c"))
        post.come("c")
        assertEquals(listOf("a", "b", "d", "c"), post.asked)
        assertEquals(1 to 1, post.fetches.came to post.fetches.asked)
    }

    @Test
    fun opensWhatWasWishedLast() {
        val post = Post()
        val opened = ArrayList<String>()
        post.fetches.fetch(book("a"))
        // Tapped while it is on its way already: it is asked for once, and opens.
        post.fetches.fetch(book("a")) { opened += it }
        assertEquals(listOf("a"), post.asked)
        post.come("a")
        assertEquals(listOf("id-a"), opened)
        // The page was left meanwhile: the book comes, and nothing opens.
        post.fetches.fetch(book("b")) { opened += it }
        post.fetches.forget(book("b"))
        post.come("b")
        assertEquals(listOf("id-a"), opened)
        assertFalse(post.fetches.busy)
        // One that fails opens nothing either, and leaves no wish behind for the next time.
        post.fetches.fetch(book("c")) { opened += it }
        post.fail("c", "Нет связи")
        post.answers.clear()
        post.fetches.fetch(book("c"))
        post.come("c")
        assertEquals(listOf("id-a"), opened)
    }

    @Test
    fun theEndOfTheAppLeavesNothingUnderWay() {
        val post = Post()
        for (name in listOf("a", "b", "c")) post.fetches.fetch(book(name))
        post.scope.cancel()
        assertFalse(post.fetches.busy)
    }
}
