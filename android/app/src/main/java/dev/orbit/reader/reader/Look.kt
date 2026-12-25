package dev.orbit.reader.reader

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.Typeface
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.Texture
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.say.t
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import kotlin.random.Random

/** Colours and surface of the reading page as they are drawn now. */
data class PageLook(
    val paper: Color,
    val ink: Color,
    val muted: Color,
    val texture: Texture,
    val dark: Boolean,
)

/** The look of the page from the settings: the theme, the own colours or e-ink. */
@Composable
fun pageLook(settings: Settings): PageLook {
    if (settings.eink) {
        return PageLook(Color.White, Color.Black, Color(0xFF333333), Texture.None, false)
    }
    val light = LocalLook.current.goal
    return when (val theme = settings.readerTheme) {
        // The page of the program itself lies in the light of the open book.
        ReaderTheme.App -> PageLook(light.page, light.print, light.quiet, Texture.None, light.dark)
        ReaderTheme.Custom -> {
            val paper = Color(settings.customPaper)
            val ink = Color(settings.customInk)
            PageLook(paper, ink, mixColor(ink, paper, 0.4f), settings.customTexture, paper.luminanceValue() < 0.5f)
        }
        else -> PageLook(Color(theme.paper), Color(theme.ink), Color(theme.muted), theme.texture, theme.dark)
    }
}

fun Color.luminanceValue(): Float = 0.2126f * red + 0.7152f * green + 0.0722f * blue

fun mixColor(a: Color, b: Color, t: Float): Color = Color(
    a.red + (b.red - a.red) * t,
    a.green + (b.green - a.green) * t,
    a.blue + (b.blue - a.blue) * t,
)

/**
 * Surfaces of the page made here from a seed, so every device draws the same
 * cloth or paper: a small tile repeated over the page.
 */
object Textures {
    private const val TILE = 128
    private val made = ConcurrentHashMap<Pair<Texture, Int>, Bitmap>()

    /** A paint that fills with the page colour and its texture. */
    fun paint(texture: Texture, paper: Int): Paint {
        val fill = Paint()
        fill.color = paper
        if (texture == Texture.None) return fill
        val tile = made.getOrPut(texture to paper) { draw(texture, paper) }
        fill.shader = BitmapShader(tile, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT)
        return fill
    }

    private fun draw(texture: Texture, paper: Int): Bitmap {
        val random = Random(if (texture == Texture.Linen) 7 else 11)
        val size = TILE
        val shade = FloatArray(size * size)
        when (texture) {
            Texture.Linen -> {
                // Threads: every row and every column a little lighter or darker,
                // with fine grain on top; both repeat with the tile.
                val r = FloatArray(size) { random.nextFloat() * 2f - 1f }
                val c = FloatArray(size) { random.nextFloat() * 2f - 1f }
                // Threads change along their length in short runs, so the
                // weave looks broken like cloth rather than a checked grid.
                val runs = 8
                val along = FloatArray(size * (size / runs)) { 0.35f + random.nextFloat() * 0.9f }
                val across = FloatArray(size * (size / runs)) { 0.35f + random.nextFloat() * 0.9f }
                for (y in 0 until size) for (x in 0 until size) {
                    val row = r[y] * along[y * (size / runs) + x / runs]
                    val column = c[x] * across[x * (size / runs) + y / runs]
                    // Over and under: one thread shows more than the other in turn.
                    val over = if ((x + y) % 2 == 0) 0.65f else 0.35f
                    shade[y * size + x] = 1.1f * (row * over + column * (1f - over)) + 0.35f * (random.nextFloat() - 0.5f)
                }
            }
            Texture.Paper -> {
                // Grain softened twice, with a few long fibres.
                for (i in shade.indices) shade[i] = random.nextFloat() - 0.5f
                repeat(2) { blur(shade, size) }
                repeat(26) {
                    var x = random.nextFloat() * size
                    var y = random.nextFloat() * size
                    val angle = random.nextFloat() * Math.PI.toFloat()
                    val dx = kotlin.math.cos(angle)
                    val dy = kotlin.math.sin(angle)
                    val strength = (random.nextFloat() - 0.5f) * 0.5f
                    repeat(10 + random.nextInt(20)) {
                        val at = ((y.toInt() % size + size) % size) * size + ((x.toInt() % size + size) % size)
                        shade[at] += strength
                        x += dx
                        y += dy
                    }
                }
                for (i in shade.indices) shade[i] *= 2.2f
            }
            Texture.None -> {}
        }
        // Dark pages get a stronger weave than light ones, as on cloth and paper.
        val base = Color(paper)
        val dark = base.luminanceValue() < 0.5f
        val amount = if (dark) 9f else 6f
        val pixels = IntArray(size * size) { i ->
            val d = (shade[i] * amount).toInt()
            android.graphics.Color.rgb(
                (android.graphics.Color.red(paper) + d).coerceIn(0, 255),
                (android.graphics.Color.green(paper) + d).coerceIn(0, 255),
                (android.graphics.Color.blue(paper) + d).coerceIn(0, 255),
            )
        }
        return Bitmap.createBitmap(pixels, size, size, Bitmap.Config.ARGB_8888)
    }

    private fun blur(values: FloatArray, size: Int) {
        val copy = values.copyOf()
        for (y in 0 until size) for (x in 0 until size) {
            var sum = 0f
            for (dy in -1..1) for (dx in -1..1) {
                sum += copy[((y + dy + size) % size) * size + (x + dx + size) % size]
            }
            values[y * size + x] = sum / 9f * 2.4f
        }
    }
}

/** Fonts of the text: the families of the system and the files the reader added. */
object Fonts {
    /** Those that are always there: key and name. */
    val builtIn: List<Pair<String, String>> get() = listOf(
        SPECTRAL to "Spectral",
        "serif" to t("ui.serif"),
        "sans-serif" to t("ui.sans"),
        "sans-serif-light" to t("app.reader.font.thin"),
        "sans-serif-condensed" to t("app.reader.font.narrow"),
        "serif-monospace" to t("app.reader.font.typewriter"),
        "monospace" to t("app.reader.font.mono"),
        "casual" to t("app.reader.font.hand"),
    )

    private val cache = ConcurrentHashMap<String, Typeface>()

    /** The font that comes with the app lies in its resources: fetched once at the start, then it is a font like the others. */
    fun prepare(context: Context) {
        dev.orbit.reader.look.Faces.page(context)?.let { cache[SPECTRAL] = it }
        dev.orbit.reader.look.Faces.italic(context)?.let { cache[SPECTRAL + ITALIC] = it }
    }
    private const val SPECTRAL = "spectral"
    private const val ITALIC = "/italic"

    /** The italics of a font that has them in a file of their own; null for one that Android knows how to slant. */
    fun italic(key: String): Typeface? = cache[key + ITALIC]

    fun typeface(key: String): Typeface = cache.getOrPut(key) {
        if (key.startsWith("file:")) {
            runCatching { Typeface.createFromFile(key.removePrefix("file:")) }.getOrNull() ?: Typeface.SERIF
        } else {
            Typeface.create(key, Typeface.NORMAL) ?: Typeface.SERIF
        }
    }

    private fun folder(context: Context) = File(context.filesDir, "fonts").apply { mkdirs() }

    /** Fonts added from files: key and name. */
    fun added(context: Context): List<Pair<String, String>> =
        (folder(context).listFiles() ?: emptyArray())
            .filter { it.isFile }
            .sortedBy { it.name.lowercase() }
            .map { "file:${it.absolutePath}" to it.nameWithoutExtension }

    /** Copies a TTF or OTF file into the app; returns its key, or null when it is no font. */
    fun add(context: Context, uri: Uri): String? {
        val name = context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val column = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            if (column >= 0 && cursor.moveToFirst()) cursor.getString(column) else null
        } ?: "font.ttf"
        val safe = name.replace(Regex("[^\\p{L}\\p{N}._ -]"), "_").let {
            if (it.lowercase().endsWith(".ttf") || it.lowercase().endsWith(".otf")) it else "$it.ttf"
        }
        val target = File(folder(context), safe)
        return try {
            context.contentResolver.openInputStream(uri)?.use { input ->
                target.outputStream().use { input.copyTo(it) }
            } ?: return null
            // A file Android cannot read as a font is not kept.
            val face = Typeface.createFromFile(target)
            if (face == null || face == Typeface.DEFAULT && target.length() < 1000) {
                target.delete()
                null
            } else {
                val key = "file:${target.absolutePath}"
                cache.remove(key)
                key
            }
        } catch (_: Exception) {
            target.delete()
            null
        }
    }

    fun remove(key: String) {
        if (!key.startsWith("file:")) return
        File(key.removePrefix("file:")).delete()
        cache.remove(key)
    }

    /** The font that is meant by a key, with its name. The file of one that was added may be gone: then it is the one with serifs, as in [typeface]. */
    fun find(context: Context, key: String): Pair<String, String> =
        builtIn.firstOrNull { it.first == key }
            ?: added(context).firstOrNull { it.first == key }
            ?: builtIn.first { it.first == "serif" }
}
