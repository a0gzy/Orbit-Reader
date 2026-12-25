package dev.orbit.reader.say

import java.util.concurrent.ConcurrentHashMap

// The words of the app. They lie in text/<language>/ beside the three programs. A
// sentence that a language does not have yet comes from the English table, then from the Russian one, which is always whole.
// In the files "~" is a space at which no line ends, and "|" stands between the forms of a word that is counted. Lists are arrays. Plain, without Android.

/** The tables, and the language in which the app speaks now. */
object Say {
    /** Words are asked for on every thread. Whoever has kept one asks anew after a change: the activity is made anew then. */
    @Volatile
    var language: Language = Language.Ru

    private val tables = ConcurrentHashMap<String, Map<String, Any>>()

    /** The table of a file, read when the first word of it is asked for. Empty when there is none. */
    private fun table(path: String): Map<String, Any> = tables.getOrPut(path) {
        val file = Say::class.java.classLoader?.getResourceAsStream("text/$path.json") ?: return@getOrPut emptyMap()
        Tables(file.use { it.readBytes().decodeToString() }).read()
    }

    /** "app.library.search" stands in app.library.json, "ui.today" in ui.json. */
    private fun fileOf(key: String): String {
        val end = key.indexOf('.', if (key.startsWith("app.")) 4 else 0)
        return if (end < 0) key else key.substring(0, end)
    }

    /** What stands behind a key: a text, or a list of them. */
    internal fun find(key: String): Any? {
        val file = fileOf(key)
        // The sentences of the core have the names of their codes, "cloud.busy": they are asked for as "core.cloud.busy".
        val name = if (file == CORE) key.substring(CORE.length + 1) else key
        if (file == BOOKS) return table(BOOKS)[name]
        return sequenceOf(language, Language.En, Language.Ru).firstNotNullOfOrNull { table("${it.code}/$file")[name] }
    }

    fun has(language: Language): Boolean = table("${language.code}/ui").isNotEmpty()

    private const val CORE = "core"
    /** What does not follow the language. */
    private const val BOOKS = "books"
}

/** The words for a key; the key itself when there are none, so a gap is seen on the screen. */
fun t(key: String): String = Say.find(key) as? String ?: key

/** The same with the holes `{name}` filled in. */
fun t(key: String, vararg values: Pair<String, Any>): String = filled(t(key), values)

/** The number with its word in the right form: "{n} day|{n} days". Every form has all its holes; `{n}` is the number itself. */
fun many(key: String, count: Long, vararg values: Pair<String, Any>): String = filled(formOf(t(key), count), arrayOf("n" to grouped(count), *values))

fun many(key: String, count: Int, vararg values: Pair<String, Any>): String = many(key, count.toLong(), *values)

/** A list. */
fun list(key: String): List<String> = (Say.find(key) as? List<*>)?.filterIsInstance<String>().orEmpty()

/** Word number `index` of a list. */
fun pick(key: String, index: Int): String = list(key).getOrElse(index) { key }

/** First letter in upper case, for words that begin a line of their own. */
fun sentence(text: String): String = text.replaceFirstChar { it.titlecase() }

/** What the core says: the sentence for one of its codes. Where two values have one name the first counts. */
fun ofCore(code: String, values: List<Pair<String, Any>> = emptyList()): String = filled(t("core.$code"), values.toTypedArray())

/** Fills the holes one after the other: what is put in may have brackets of its own. */
private fun filled(text: String, values: Array<out Pair<String, Any>>): String {
    val out = StringBuilder(text.length + 24)
    var at = 0
    while (true) {
        val open = text.indexOf('{', at)
        val close = if (open < 0) -1 else text.indexOf('}', open)
        if (close < 0) return out.append(text, at, text.length).toString()
        out.append(text, at, open)
        val value = values.firstOrNull { it.first == text.substring(open + 1, close) }?.second
        out.append(value ?: '{')
        at = if (value == null) open + 1 else close + 1
    }
}

/** The form for a number. A sentence from another table brings its own number of forms, so the rule goes by the text too. */
private fun formOf(text: String, count: Long): String {
    if ('|' !in text) return text
    val forms = text.split('|')
    val (tens, last) = Math.abs(count) % 100 to Math.abs(count) % 10
    val index = when {
        forms.size > 2 -> if (tens in 11..14) 2 else if (last == 1L) 0 else if (last in 2..4) 1 else 2
        Say.language == Language.Fr || Say.language == Language.Pt -> if (count > 1) 1 else 0
        else -> if (count != 1L) 1 else 0
    }
    return forms[index]
}

/** Reads a file of words: one object with texts, lists of texts and lists of lists. org.json is only a shadow of itself in the tests on a computer. */
private class Tables(private val json: String) {
    private var at = 0

    fun read(): Map<String, Any> {
        val table = HashMap<String, Any>()
        expect('{')
        while (next() != '}') {
            val key = text()
            expect(':')
            table[key] = value()
            if (next() == ',') at++
        }
        return table
    }

    private fun value(): Any {
        if (next() != '[') return text().replace('~', '\u00A0')
        at++
        val items = ArrayList<Any>()
        while (next() != ']') {
            items += value()
            if (next() == ',') at++
        }
        at++
        return items
    }

    /** The next sign that is no space; it is not taken yet. */
    private fun next(): Char {
        while (json[at].isWhitespace()) at++
        return json[at]
    }

    private fun expect(sign: Char) {
        check(next() == sign) { "words: $sign expected at $at" }
        at++
    }

    private fun text(): String {
        expect('"')
        val out = StringBuilder()
        while (json[at] != '"') {
            if (json[at] != '\\') { out.append(json[at++]); continue }
            when (val sign = json[at + 1]) {
                'n' -> out.append('\n')
                'u' -> { out.append(json.substring(at + 2, at + 6).toInt(16).toChar()); at += 4 }
                else -> out.append(sign)
            }
            at += 2
        }
        at++
        return out.toString()
    }
}
