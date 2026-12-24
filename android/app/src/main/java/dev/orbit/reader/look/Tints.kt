package dev.orbit.reader.look

import android.content.Context
import android.graphics.Bitmap
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import dev.orbit.reader.library.thumbnail
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** What decides about the colours of a book. */
data class BookFace(val id: String, val title: String, val series: String?, val number: Float?, val coverPath: String?)


/**
 * The colours of all books, the same in the library, the reader and the statistics. A cover is looked at once: what was found is
 * kept, so the colours are there at once on every later start.
 */
@Stable
class Tints(context: Context) {
    private val prefs = context.getSharedPreferences("covers", Context.MODE_PRIVATE)
    private val faces = LinkedHashMap<String, BookFace>()
    private val measures = HashMap<String, CoverMeasure>()
    private val learning = Mutex()

    /** Changes only when a book gets its colours or other ones. */
    var known by mutableStateOf<Map<String, Tint>>(emptyMap())
        private set

    /** The colours of a book; for one nobody has looked at yet those its name gives. */
    fun of(id: String?): Tint = known[id] ?: Tint((nameHash(id.orEmpty()) % HUES.toUInt()).toInt(), 0, null)

    /** Tells of books, new ones or known ones with other titles and covers. The colours of a volume hang on its neighbours, so all are given anew. */
    suspend fun learn(books: List<BookFace>) = learning.withLock {
        if (books.all { faces[it.id] == it && it.id in known }) return@withLock
        for (book in books) faces[book.id] = book
        val all = faces.values.toList()
        val given = withContext(Dispatchers.Default) {
            val found = measured(all.mapNotNull { it.coverPath }.distinct())
            val palettes = givePalettes(all.map { Volume(it.id, it.title, it.series, it.number, it.coverPath?.let(found::get)) })
            all.associate { it.id to Tint(palettes.getValue(it.id), clothTone(it.title, it.number), it.coverPath?.let(found::get)) }
        }
        if (given != known) known = given
    }

    /** What is seen on these covers; those that were not looked at yet are read now, a few at a time. */
    private suspend fun measured(paths: List<String>): Map<String, CoverMeasure> = coroutineScope {
        val room = Dispatchers.IO.limitedParallelism(3)
        val fresh = paths.filter { it !in measures }.map { path ->
            async(room) {
                val key = keyOf(path)
                val kept = CoverMeasure.read(prefs.getString(key, null))
                Triple(path, key, kept) to if (kept == null) runCatching { thumbnail(path)?.let(::measureOf) }.getOrNull() else null
            }
        }.awaitAll()
        val edit = prefs.edit()
        for ((about, seen) in fresh) {
            val (path, key, kept) = about
            if (seen != null) edit.putString(key, seen.write())
            (kept ?: seen)?.let { measures[path] = it }
        }
        edit.apply()
        measures
    }

    /** Another picture under the same name is another cover. */
    private fun keyOf(path: String): String = if (path.startsWith("sample:")) path else File(path).let { "${it.parentFile?.name}/${it.name} ${it.length()}" }
}

val LocalTints = staticCompositionLocalOf<Tints> { error("No colours of books: LocalTints is missing") }

/** Halved step by step: scaled at one stroke only a few points of the picture would vote. */
private fun measureOf(cover: Bitmap): CoverMeasure {
    var picture = cover
    while (picture.width >= MEASURED_WIDTH * 4 && picture.height >= MEASURED_HEIGHT * 4) picture = Bitmap.createScaledBitmap(picture, picture.width / 2, picture.height / 2, true)
    val small = Bitmap.createScaledBitmap(picture, MEASURED_WIDTH, MEASURED_HEIGHT, true)
    val pixels = IntArray(MEASURED_WIDTH * MEASURED_HEIGHT)
    small.getPixels(pixels, 0, MEASURED_WIDTH, 0, 0, MEASURED_WIDTH, MEASURED_HEIGHT)
    return measureCover(pixels)
}
