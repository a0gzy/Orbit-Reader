package dev.orbit.reader.say

import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SayTest {
    @After
    fun russianAgain() {
        Say.language = Language.Ru
    }

    @Test
    fun `a sentence stands in the language that is chosen, and in Russian or English when it is not there`() {
        assertEquals("сегодня", t("ui.today"))
        Say.language = Language.En
        assertEquals("today", t("ui.today"))
        Say.language = Language.De
        // Nobody has written this one down yet, or it is there: never the key.
        assertTrue(t("ui.today") != "ui.today")
        assertEquals("no.such.key", t("no.such.key"))
    }

    @Test
    fun `a number brings its word into the right form`() {
        fun days(count: Int) = many("ui.days", count).replace('\u00A0', ' ')
        assertEquals(listOf("0 дней", "1 день", "2 дня", "5 дней", "11 дней", "21 день", "104 дня"), listOf(0, 1, 2, 5, 11, 21, 104).map(::days))
        Say.language = Language.En
        assertEquals(listOf("0 days", "1 day", "2 days", "21 days"), listOf(0, 1, 2, 21).map(::days))
    }

    @Test
    fun `what is put into a hole may have brackets of its own`() {
        assertEquals("{b}, {a}", t("ui.list", "a" to "{b}", "b" to "{a}"))
        assertEquals("{a}, x", t("ui.list", "b" to "x"))
    }

    @Test
    fun `the core speaks through its codes`() {
        assertEquals("В книге нет доступного текста.", ofCore("book.no_text"))
        assertEquals("GitHub ответил отказом, код 503.", ofCore("github.refused", listOf("status" to 503, "status" to 1)))
    }

    @Test
    fun `the first language of the system that is there is taken, otherwise English`() {
        val there = { language: Language -> language != Language.Zh }
        fun of(vararg tags: String) = Language.ofSystem(tags.toList(), there)
        assertEquals(Language.Ru, of("ru-RU", "en-US"))
        assertEquals(Language.Pt, of("pt-PT"))
        assertEquals(Language.De, of("uk-UA", "de-AT"))
        assertEquals(Language.En, of("uk-UA"))
        assertEquals(Language.En, of("zh-Hans-CN"))
        assertEquals(Language.Zh, Language.ofSystem(listOf("zh-Hans-CN")) { true })
        assertEquals(Language.En, Language.ofSystem(listOf("zh-Hant-TW")) { true })
        assertEquals(listOf("Русский", "English", "Deutsch", "Español", "Français", "Português", "中文"), Language.entries.map { it.title })
    }

    @Test
    fun `numbers look as in the program for Windows`() {
        for (language in Language.entries) {
            Say.language = language
            val table = root.resolve("text/tests/numbers.${language.code}.json").takeIf { it.isFile }?.readText() ?: continue
            for ((number, words) in pairs(table, "grouped")) assertEquals(words, plain(grouped(number.toLong())))
            for ((number, words) in pairs(table, "decimal")) assertEquals(words, decimal(number.toDouble()))
        }
    }

    /** The lines [[7, "7"], [999, "999"]] of a name in such a file. */
    private fun pairs(table: String, name: String): List<Pair<String, String>> {
        val line = table.lines().first { it.trimStart().startsWith("\"$name\"") }
        return Regex("""\[([\d.]+), "([^"]*)"]""").findAll(line).map { it.groupValues[1] to plain(it.groupValues[2]) }.toList()
    }

    private fun plain(text: String) = text.replace('\u202F', ' ').replace('\u00A0', ' ')

    // ---- What stands in the code -----------------------------------------------------------------------------------------------------

    private val root = File(System.getProperty("orbit.root") ?: "../..")
    private val sources by lazy { File(root, "android/app/src/main/java").walk().filter { it.extension == "kt" }.associate { it.invariantSeparatorsPath.substringAfter("orbit/reader/") to it.readText() } }

    @Test
    fun `every key that is asked for has words`() {
        val asked = Regex("""\b(?:t|many|list|pick)\("([a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+)"""")
        val without = sources.flatMap { (file, code) -> asked.findAll(code).map { it.groupValues[1] }.filter { Say.find(it) == null }.map { "$file: $it" } }
        assertTrue("no words for $without", without.isEmpty())
    }

    @Test
    fun `nobody carries words that are not shown`() {
        val code = sources.values.joinToString("\n")
        val own = File(root, "text/ru").listFiles { file -> file.name.startsWith("app.") }.orEmpty()
        val keys = own.flatMap { file -> Regex("""(?m)^\s*"([^"]+)":""").findAll(file.readText()).map { it.groupValues[1] } }
        val unused = keys.filter { "\"$it\"" !in code }
        assertTrue("nobody shows $unused", unused.isEmpty())
        assertEquals("a key stands there twice", keys.size, keys.toSet().size)
    }
}
