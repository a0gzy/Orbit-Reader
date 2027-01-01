package dev.orbit.reader.reader

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.text.Layout
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextPaint
import android.text.style.CharacterStyle
import android.text.style.MetricAffectingSpan
import android.text.style.RelativeSizeSpan
import android.text.style.ReplacementSpan
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.util.LruCache
import dev.orbit.reader.core.ChapterContent
import dev.orbit.reader.core.ImageRef
import dev.orbit.reader.core.PdfPages
import dev.orbit.reader.core.TextLink
import dev.orbit.reader.say.t
import java.util.Locale
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt

/** Everything that changes where lines and pages break. */
data class PageStyle(
    val pageWidth: Int,
    val pageHeight: Int,
    val textSize: Float,
    val lineSpacing: Float,
    val justify: Boolean,
    val density: Float,
    /** Names shown differently ("Санни" as "Sunny"); positions stay those of the core. */
    val names: List<Pair<String, String>> = emptyList(),
    /** Font key of [Fonts]. */
    val font: String = "serif",
    /** Space between paragraphs in units of the body line height. */
    val paragraphSpacing: Float = 1f,
    /** Indent of the first line of a paragraph in widths of "м". */
    val indent: Float = 0f,
)

/** Android's global spacing multiplier would also multiply a picture's entire height. */
internal class LineSpacing(private val map: TextMap, private val style: PageStyle, private val bodyHeight: Int) {
    private val advance = bodyHeight * style.lineSpacing
    val body = advance.roundToInt()
    private val gap = (advance * style.paragraphSpacing).roundToInt()

    private fun gapAfter(end: Int) = if (map.paragraphEndsAt(end)) gap else 0

    fun pictureLimit(at: Int): Int {
        // Keep one preceding line with a tall illustration when this costs at most
        // a quarter of the page. Covers and consecutive plates get the whole page.
        val text = map.display
        if (at < 2 || text[at - 1] != '\n' || text[at - 2] == '\uFFFC') return style.pageHeight
        return style.pageHeight - (kotlin.math.ceil(advance).toInt() + gapAfter(at)).coerceAtMost(style.pageHeight / 4)
    }

    // Distribute subpixel advances instead of rounding away small changes to the slider.
    fun rowHeight(end: Int, row: Int, picture: Int? = null, heading: Int? = null): Int {
        val height = when {
            picture != null -> picture
            end == map.display.length -> heading ?: bodyHeight
            heading != null -> (heading * style.lineSpacing).roundToInt()
            else -> ((row + 1) * advance).roundToInt() - (row * advance).roundToInt()
        }
        return height + gapAfter(end)
    }

    fun span(paint: TextPaint, titles: List<IntRange>): android.text.style.LineHeightSpan {
        // StaticLayout can feed the previous line's modified descent back into the next
        // call within a run. Always start from the original font metrics instead.
        val normal = paint.fontMetricsInt
        val large = TextPaint(paint).apply {
            RelativeSizeSpan(TITLE_SCALE).updateMeasureState(this)
            StyleSpan(Typeface.BOLD).updateMeasureState(this)
        }.fontMetricsInt
        var row = 0
        return android.text.style.LineHeightSpan { text, start, end, _, _, fm ->
            if (start >= end) return@LineHeightSpan
            val picture = if (text[start] == '\uFFFC' && (end == start + 1 || text[start + 1] == '\n')) {
                (text as Spanned).getSpans(start, start + 1, PictureSpan::class.java).firstOrNull()?.height
            } else null
            val heading = if (titles.any { start in it }) large.descent - large.ascent else null
            fm.ascent = when {
                picture != null -> -picture
                heading != null -> large.ascent
                else -> normal.ascent
            }
            fm.top = fm.ascent
            fm.descent = fm.ascent + rowHeight(end, row, picture, heading)
            fm.bottom = fm.descent
            if (picture == null && heading == null) row++
        }
    }

    /** The gap is only needed if the following paragraph is on the same page. */
    fun bottom(layout: Layout, line: Int) = layout.getLineBottom(line) - gapAfter(layout.getLineEnd(line))
}

private const val TITLE_SCALE = 1.5f

/**
 * Letters of `scale` of the size around them, so far over the line in parts of that size: signs of footnotes, powers, small capitals. They never reach
 * higher or lower than the large ones, so the lines stand no further apart for them.
 */
private class SmallSpan(private val scale: Float, private val over: Float = 0f) : MetricAffectingSpan() {
    override fun updateDrawState(paint: TextPaint) = updateMeasureState(paint)
    override fun updateMeasureState(paint: TextPaint) {
        val room = (if (over > 0) -paint.ascent() else paint.descent()) * (1 - scale)
        val lift = min(paint.textSize * abs(over), room)
        paint.baselineShift -= (if (over > 0) lift else -lift).roundToInt()
        paint.textSize *= scale
    }

    companion object {
        /** The measures of the PC. */
        fun raised() = SmallSpan(0.66f, 0.34f)
        fun lowered() = SmallSpan(0.66f, -0.13f)
        fun capitals() = SmallSpan(0.8f)
    }
}

/** Italics that lie in a file of their own; in a heading they are bold like the rest of it. */
private class ItalicSpan(private val face: Typeface) : MetricAffectingSpan() {
    override fun updateDrawState(paint: TextPaint) = updateMeasureState(paint)
    override fun updateMeasureState(paint: TextPaint) {
        val bold = paint.isFakeBoldText || paint.typeface?.isBold == true
        paint.typeface = if (bold) Typeface.create(face, Typeface.BOLD_ITALIC) else face
    }
}

/**
 * Signs that nobody shall see: they stay in the text, for places are counted in it. To Android they are letters like the others, so no line ends
 * beside them. They are not of no size at all: it divides by that when it sets a line to both margins.
 */
private class NothingSpan : MetricAffectingSpan() {
    override fun updateDrawState(paint: TextPaint) {
        updateMeasureState(paint)
        paint.color = 0
    }
    override fun updateMeasureState(paint: TextPaint) {
        paint.textSize = 0.1f
    }
}

/** The same with a blank in them, which would grow with the others of its line. */
private class HiddenSpan : ReplacementSpan() {
    override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?): Int {
        if (fm != null) paint.getFontMetricsInt(fm)
        return 0
    }

    override fun draw(canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {}
}

/** The colour of the signs of footnotes. The light of the page may change, and the text is not laid out anew for that. */
private class SignColour {
    var colour = 0
}

private class SignSpan(private val of: SignColour) : CharacterStyle() {
    override fun updateDrawState(paint: TextPaint) {
        if (of.colour != 0) paint.color = of.colour
    }
}

/** The sign of a footnote under a finger, and where it stands: in the pixels of its page, or of its chapter when that is scrolled. */
class Pressed(val chapter: Int, val link: TextLink, val place: RectF)

/** Decoded illustrations, shared by all pages and limited by memory. */
object Pictures {
    private var pages: PdfPages? = null

    @Synchronized private fun pdf(): PdfPages = pages ?: PdfPages().also { pages = it }

    @Synchronized fun releasePdf() {
        pages?.close()
        pages = null
    }

    fun isPdf(path: String) = path.substringAfterLast('/').startsWith("pdf-")
    private val cache = object : LruCache<String, Bitmap>(
        (Runtime.getRuntime().maxMemory() / 6).coerceAtMost(96L * 1024 * 1024).toInt()
    ) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.byteCount
    }

    /** Size of the image in its own pixels, or null when it cannot be read. */
    fun size(path: String): Pair<Int, Int>? {
        if (isPdf(path)) {
            val w = path.substringBeforeLast('-').substringAfterLast('-').toIntOrNull() ?: return null
            val h = path.substringAfterLast('-').toIntOrNull() ?: return null
            return w to h
        }
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, options)
        return if (options.outWidth > 0 && options.outHeight > 0) {
            options.outWidth to options.outHeight
        } else {
            null
        }
    }

    /** The image scaled down to about the size it is shown at. */
    fun load(path: String, width: Int, height: Int): Bitmap? {
        val key = "$path@${width}x$height"
        cache.get(key)?.let { return it }
        if (isPdf(path)) {
            val edge = maxOf(width, height).coerceIn(320, 2048)
            return try {
                val data = pdf().picture(path, edge.toUInt())
                BitmapFactory.decodeByteArray(data, 0, data.size)?.also { cache.put(key, it) }
            } catch (_: Exception) {
                null
            } catch (_: OutOfMemoryError) {
                null
            }
        }
        val (nativeWidth, nativeHeight) = size(path) ?: return null
        var sample = 1
        while (nativeWidth / (sample * 2) >= width && nativeHeight / (sample * 2) >= height) {
            sample *= 2
        }
        val options = BitmapFactory.Options().apply { inSampleSize = sample }
        val bitmap = try {
            BitmapFactory.decodeFile(path, options)
        } catch (_: OutOfMemoryError) {
            null
        } ?: return null
        cache.put(key, bitmap)
        return bitmap
    }
}

/**
 * An illustration inside the text. It replaces the U+FFFC character the core
 * puts at its place and makes its line as tall as the picture.
 */
private class PictureSpan(
    private val image: ImageRef,
    private val pageWidth: Int,
    maxHeight: Int,
    density: Float,
) : ReplacementSpan() {
    private val width: Int
    val height: Int
    private val readable: Boolean
    // Layout runs off the main thread. Retain the rendered page while its span is visible.
    private val rendered: Bitmap?

    init {
        val native = Pictures.size(image.path)
        readable = native != null
        if (native == null) {
            width = pageWidth
            height = (56 * density).roundToInt().coerceAtMost(maxHeight)
        } else {
            // A real illustration fills the page; small ornaments keep their
            // natural size on a screen of this density.
            val fit = min(pageWidth.toFloat() / native.first, maxHeight.toFloat() / native.second)
            val large = native.first * density >= pageWidth * 0.4f
            val scale = if (large) fit else min(density, fit)
            width = (native.first * scale).roundToInt().coerceAtLeast(1)
            height = (native.second * scale).roundToInt().coerceAtLeast(1)
        }
        rendered = if (readable && Pictures.isPdf(image.path)) Pictures.load(image.path, width, height) else null
    }

    override fun getSize(
        paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?
    ): Int {
        if (fm != null) {
            fm.ascent = -height
            fm.top = -height
            fm.descent = 0
            fm.bottom = 0
        }
        return width
    }

    override fun draw(
        canvas: Canvas, text: CharSequence?, start: Int, end: Int,
        x: Float, top: Int, y: Int, bottom: Int, paint: Paint
    ) {
        // Pictures stand alone on their line in the extracted text: centre them.
        val left = if (x <= 1f) (pageWidth - width) / 2f else x
        val box = RectF(left, (y - height).toFloat(), left + width, y.toFloat())
        val bitmap = if (Pictures.isPdf(image.path)) rendered else if (readable) Pictures.load(image.path, width, height) else null
        if (bitmap != null) {
            val smooth = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
            canvas.drawBitmap(bitmap, null, box, smooth)
        } else {
            val note = Paint(paint).apply {
                textSize = paint.textSize * 0.7f
                textAlign = Paint.Align.CENTER
                alpha = 150
            }
            canvas.drawText(
                image.alt.ifBlank { t("app.reader.picture.missing") },
                box.centerX(), box.centerY() - (note.ascent() + note.descent()) / 2, note
            )
        }
    }
}

/**
 * One chapter laid out for a page size and cut into pages. A page is a run of
 * whole lines; its position is the offset of its first character, the same
 * unit the Windows app saves.
 */
class ChapterPages private constructor(
    val index: Int,
    val content: ChapterContent,
    val style: PageStyle,
    private val layout: StaticLayout,
    private val map: TextMap,
    private val spacing: LineSpacing,
    private val signs: SignColour,
    /** First line of every page, ascending; the first page starts at line 0. */
    private val breaks: IntArray,
    /**
     * Index of the page that must stay a left page of a two-page spread, or
     * -1 when the chapter is paged from its start.
     */
    val anchorPage: Int,
    /** The text begins with a heading. */
    val headed: Boolean,
) {
    val pageCount: Int get() = breaks.size

    /** Offset of the first character of a page, in characters of the chapter. */
    fun pageStart(page: Int): Int =
        map.toChars(layout.getLineStart(breaks[page.coerceIn(0, pageCount - 1)]))

    /**
     * The position to save for a page. A page that had to start in the middle
     * of a hyphenated word is saved at the start of that word, so another
     * device never opens on half a word.
     */
    fun savedStart(page: Int): Int {
        var at = layout.getLineStart(breaks[page.coerceIn(0, pageCount - 1)])
        var steps = 0
        while (map.insideWord(at) && steps < 48) {
            at--
            steps++
        }
        return map.toChars(at)
    }

    /** Offset just past the last character of a page. */
    fun pageEnd(page: Int): Int =
        if (page + 1 < pageCount) pageStart(page + 1) else map.chars

    /** The page that shows the character at `offset`. */
    fun pageAt(offset: Int): Int {
        val line = layout.getLineForOffset(map.toDisplay(offset))
        var page = breaks.binarySearch(line)
        if (page < 0) page = -page - 2
        return page.coerceIn(0, pageCount - 1)
    }

    /** Words from a character offset to the end of the chapter. */
    fun wordsFrom(offset: Int): Int {
        val text = content.text
        return countWords(text, text.offsetByCodePoints(0, offset.coerceIn(0, map.chars)))
    }

    /** Words on the pages `first..last`. */
    fun words(first: Int, last: Int): Int {
        val text = content.text
        val from = text.offsetByCodePoints(0, pageStart(first).coerceIn(0, map.chars))
        val to = text.offsetByCodePoints(0, pageEnd(last).coerceIn(0, map.chars))
        return countWords(text, from, to)
    }

    // ---- Where letters stand --------------------------------------------------
    // Android widens the blanks of a line that is set to both margins only while it draws. Asked where a letter stands, or which one stands
    // somewhere, it answers as if nothing had been widened: here that is added.

    private fun grows(at: Int): Boolean {
        val c = layout.text[at]
        // One that nobody sees keeps its width.
        return (c == ' ' || c == NBSP && NBSP_GROWS) && (layout.text as Spanned).getSpans(at, at + 1, HiddenSpan::class.java).isEmpty()
    }

    /** So much wider every blank of a line is drawn, or narrower; 0 for a line that ends before the margin. */
    private fun wider(line: Int): Float {
        if (!style.justify || layout.getParagraphDirection(line) != Layout.DIR_LEFT_TO_RIGHT) return 0f
        val text = layout.text
        val whole = layout.getLineEnd(line)
        // The last line of a paragraph stays as it is.
        if (whole >= text.length || text[whole - 1] == '\n') return 0f
        val end = layout.getLineVisibleEnd(line)
        val blanks = (layout.getLineStart(line) until end).count { text[it] == ' ' && grows(it) }
        if (blanks == 0) return 0f
        val right = if (end < whole) layout.getPrimaryHorizontal(end) else {
            // Where a word is broken a hyphen is drawn that nobody has measured: by a sign for it in the text, or by Android itself.
            val hyphen = text[end - 1] == '­' || text[end - 1].isLetter() && text[end].isLetter()
            val last = if (text[end - 1] == '­') 0f else layout.paint.measureText(text, end - 1, end)
            layout.getPrimaryHorizontal(end - 1) + last + if (hyphen) layout.paint.measureText("-") else 0f
        }
        return (style.pageWidth - right) / blanks
    }

    /** Where the letter `at` of a line begins as it is drawn. */
    private fun xOf(line: Int, at: Int): Float {
        val plain = layout.getPrimaryHorizontal(at)
        val more = wider(line)
        return if (more == 0f) plain else plain + more * (layout.getLineStart(line) until at).count(::grows)
    }

    /** The letter that is drawn at `x` of a line. */
    private fun letterAt(line: Int, x: Float): Int {
        val more = wider(line)
        val end = layout.getLineEnd(line)
        var passed = 0
        if (more != 0f) for (at in layout.getLineStart(line) until end - 1) if (grows(at)) {
            val left = layout.getPrimaryHorizontal(at) + more * passed
            if (x < left) break
            passed++
            val right = layout.getPrimaryHorizontal(at + 1) + more * passed
            if (x < right) return if (x - left < right - x) at else at + 1
        }
        return layout.getOffsetForHorizontal(line, x - more * passed)
    }

    /** Bottom of the letters without line or paragraph spacing, in chapter pixels. */
    private fun inkBottom(line: Int): Float {
        val bottom = spacing.bottom(layout, line)
        val top = layout.getLineTop(line)
        if (line == layout.lineCount - 1 || map.display.getOrNull(layout.getLineStart(line)) == '\uFFFC') return bottom.toFloat()
        return top + (bottom - top) / style.lineSpacing
    }

    internal fun inkBottomAt(y: Int): Float = inkBottom(layout.getLineForVertical(y))

    /** What lies under the letters `start..end`, in the pixels of the chapter. */
    private fun under(start: Int, end: Int): Path {
        val path = Path()
        val first = layout.getLineForOffset(start)
        val last = layout.getLineForOffset(end - 1)
        val back = (first..last).any { layout.getParagraphDirection(it) != Layout.DIR_LEFT_TO_RIGHT } || (start until end).any(layout::isRtlCharAt)
        for (line in first..last) {
            val from = layout.getLineStart(line)
            val to = layout.getLineEnd(line)
            if (from >= to || map.display[from] == '\uFFFC' || map.display[from] == '\n') continue
            val top = layout.getLineTop(line).toFloat()
            val bottom = inkBottom(line)
            if (back) {
                path.addRect(0f, top, style.pageWidth.toFloat(), bottom, Path.Direction.CW)
                continue
            }
            val left = if (line == first) xOf(line, start) else layout.getLineLeft(line)
            val right = when {
                end < to -> xOf(line, end)
                map.display[to - 1] == '\n' -> xOf(line, to - 1)
                to == map.display.length -> xOf(line, to)
                else -> style.pageWidth.toFloat()
            }
            if (right > left) path.addRect(left, top, right, bottom, Path.Direction.CW)
        }
        if (back) {
            val native = Path()
            layout.getSelectionPath(start, end, native)
            path.op(native, Path.Op.INTERSECT)
        }
        return path
    }

    // ---- The lamp of automatic reading ----------------------------------------

    /** A line as the lamp sees it, heights counted from `top`; null for one without a word: an empty one, a picture. */
    private fun lampLine(line: Int, top: Int): LampLine? {
        val letters = (layout.getLineStart(line) until layout.getLineVisibleEnd(line)).count { layout.text[it].let { c -> !c.isWhitespace() && c != '\uFFFC' && c != '\u00AD' } }
        if (letters == 0) return null
        val right = if (wider(line) != 0f) style.pageWidth.toFloat() else layout.getLineRight(line)
        // Under the letters that reach below the line, and never in the next one.
        val foot = min(layout.getLineBaseline(line) + style.textSize * 0.34f, spacing.bottom(layout, line) - 1f)
        return LampLine(layout.getLineLeft(line), right, foot - top, letters)
    }

    /** The lines of a page for the lamp, in the pixels of the page. */
    fun lampLines(page: Int): List<LampLine> {
        if (page !in 0 until pageCount) return emptyList()
        val lines = breaks[page] until if (page + 1 < pageCount) breaks[page + 1] else layout.lineCount
        return lines.mapNotNull { lampLine(it, layout.getLineTop(lines.first)) }
    }

    /** Where the lamp is when the text is read to this height of the chapter; between two paragraphs it waits at the next one. */
    fun lampAt(y: Float): LampSpot? {
        val under = layout.getLineForVertical(y.toInt().coerceIn(0, height))
        val bottom = spacing.bottom(layout, under)
        if (y < bottom) lampLine(under, 0)?.let { return it.at((y - layout.getLineTop(under)) / (bottom - layout.getLineTop(under)).coerceAtLeast(1)) }
        return (under + 1 until min(under + 9, layout.lineCount)).firstNotNullOfOrNull { lampLine(it, 0) }?.at(0f)
    }

    // ---- Selection ----------------------------------------------------------

    /** Index in the displayed text under a point of a page, or null outside the text. */
    fun hit(page: Int, x: Float, y: Float): Int? {
        if (page !in 0 until pageCount) return null
        val first = breaks[page]
        val end = if (page + 1 < pageCount) breaks[page + 1] else layout.lineCount
        val top = layout.getLineTop(first)
        val line = layout.getLineForVertical((top + y).toInt())
        if (line < first || line >= end || y < 0 || top + y >= spacing.bottom(layout, line)) return null
        return letterAt(line, x.coerceIn(0f, style.pageWidth.toFloat()))
    }

    // ---- Footnotes -----------------------------------------------------------

    /**
     * The sign of a footnote under a point of a page, or beside it: it is smaller than a finger. Other links, as the lines of a printed table of
     * contents, are words like all others: nobody sees that they lead away, and a press on them turns the page.
     */
    fun signAt(page: Int, x: Float, y: Float): Pressed? {
        if (page !in 0 until pageCount || content.links.isEmpty()) return null
        val first = breaks[page]
        val top = layout.getLineTop(first)
        val lines = first until if (page + 1 < pageCount) breaks[page + 1] else layout.lineCount
        return signAmong(lines, x, y + top)?.apply { place.offset(0f, -top.toFloat()) }
    }

    /** The same for a point of the whole chapter. */
    fun signAtAbsolute(x: Float, y: Float): Pressed? =
        if (content.links.isEmpty() || y < 0 || y > height) null else signAmong(0 until layout.lineCount, x, y)

    private fun signAmong(lines: IntRange, x: Float, y: Float): Pressed? {
        val near = REACH * style.density
        // No sign further away than this can be meant.
        val from = layout.getLineForVertical((y - near).toInt()).coerceAtLeast(lines.first)
        val to = layout.getLineForVertical((y + near).toInt()).coerceAtMost(lines.last)
        if (from > to) return null
        val first = map.toChars(layout.getLineStart(from))
        val last = map.toChars(layout.getLineEnd(to))
        var best: Pressed? = null
        var least = Float.MAX_VALUE
        for (link in content.links) {
            // They are in the order of the text.
            if (link.from.toInt() >= last) break
            if (!link.note || link.to.toInt() <= first) continue
            val start = map.toDisplay(link.from.toInt())
            val end = map.toDisplay(link.to.toInt())
            if (end <= start) continue
            for (line in layout.getLineForOffset(start)..layout.getLineForOffset(end - 1)) {
                val place = letters(line, start, end)
                if (x < place.left - near || x > place.right + near || y < place.top - near / 2 || y > place.bottom + near / 2) continue
                val away = abs(x - place.centerX()) + abs(y - place.centerY())
                if (away < least) {
                    least = away
                    best = Pressed(index, link, place)
                }
            }
        }
        return best
    }

    /** Where the letters `from..to` stand on a line, in the pixels of the chapter. */
    private fun letters(line: Int, from: Int, to: Int): RectF {
        val left = if (layout.getLineStart(line) >= from) layout.getLineLeft(line) else xOf(line, from)
        val right = if (layout.getLineEnd(line) <= to) layout.getLineRight(line) else xOf(line, to)
        return RectF(min(left, right), layout.getLineTop(line).toFloat(), maxOf(left, right), inkBottom(line))
    }

    /** The picture at a displayed index, if the index is (next to) one. */
    fun pictureAt(display: Int): ImageRef? {
        val text = map.display
        for (at in listOf(display, display - 1)) {
            if (at in text.indices && text[at] == '￼') {
                val chars = map.toChars(at)
                return content.images.firstOrNull { it.offset.toInt() == chars }
            }
        }
        return null
    }

    /** Whether there is a word or a sign at a displayed index, and not only the air between two paragraphs. */
    fun hasWord(display: Int): Boolean = wordAt(display).let { (start, end) -> map.display.substring(start, end).isNotBlank() }

    /** The word around a displayed index: start and end, in the displayed text. */
    fun wordAt(display: Int): Pair<Int, Int> {
        val text = map.display
        fun part(c: Char) = c.isLetterOrDigit() || c == '­' || c == '-' || c == '\''
        var start = display.coerceIn(0, text.length)
        var end = start
        while (start > 0 && part(text[start - 1])) start--
        while (end < text.length && part(text[end])) end++
        if (start == end && end < text.length) end++
        return start to end
    }

    /** Text between two displayed indices as the core has it (no added hyphens or names). */
    fun selectedText(start: Int, end: Int): String = map.selectedText(start, end)

    /** Offset of a displayed index in characters of the core. */
    fun charsAt(display: Int): Int = map.toChars(display)

    /** Highlight of a selection on one page, in the coordinates of that page. */
    fun selectionPath(page: Int, start: Int, end: Int): Path? {
        if (page !in 0 until pageCount || start >= end) return null
        return under(start, end).apply { offset(0f, -layout.getLineTop(breaks[page]).toFloat()) }
    }

    // ---- Continuous scrolling: the chapter as one tall column ---------------

    /** Height of the whole chapter in pixels. */
    val height: Int get() = layout.height

    /** Draws the part of the chapter from `top` to `bottom` (chapter pixels) at the canvas origin. */
    fun drawSpan(canvas: Canvas, top: Float, bottom: Float, color: Int, sign: Int = color) {
        layout.paint.color = color
        signs.colour = sign
        canvas.save()
        canvas.clipRect(0f, 0f, style.pageWidth.toFloat(), bottom - top)
        canvas.translate(0f, -top)
        layout.draw(canvas)
        canvas.restore()
    }

    /** Offset (characters of the core) of the line at a height of the chapter. */
    fun offsetAtY(y: Float): Int {
        val line = layout.getLineForVertical(y.toInt().coerceIn(0, height))
        return map.toChars(layout.getLineStart(line))
    }

    /**
     * The place to keep for the height at the top of the screen: the line that is there, or
     * the next one once more than half of it has passed. A picture is a single line, as tall
     * as itself: what is read may be far below the start of it.
     */
    fun placeAtY(y: Float): Int {
        val at = y.toInt().coerceIn(0, height)
        var line = layout.getLineForVertical(at)
        if (line + 1 < layout.lineCount && spacing.bottom(layout, line) - at < at - layout.getLineTop(line)) line++
        // A page never starts with an empty line: a place on one would open past itself.
        while (line + 1 < layout.lineCount && blank(layout, line)) line++
        return map.toChars(layout.getLineStart(line))
    }

    /** Words between two heights of the chapter, in chapter pixels. */
    fun wordsBetweenY(top: Float, bottom: Float): Int = wordsBetween(
        offsetAtY(top), if (bottom >= height) map.chars else offsetAtY(bottom)
    )

    /** Top of the line that shows `offset`, in chapter pixels. */
    fun yOf(offset: Int): Int = layout.getLineTop(layout.getLineForOffset(map.toDisplay(offset)))

    /** Height of one line of text. */
    val lineHeight: Int get() = spacing.body

    /** Index in the displayed text under a point of the whole chapter. */
    fun hitAbsolute(x: Float, y: Float): Int? {
        val line = layout.getLineForVertical(y.toInt().coerceIn(0, height))
        if (y < 0 || y >= spacing.bottom(layout, line)) return null
        return letterAt(line, x.coerceIn(0f, style.pageWidth.toFloat()))
    }

    /** Highlight of a selection in chapter pixels. */
    fun selectionPathAbsolute(start: Int, end: Int): Path? = if (start >= end) null else under(start, end)

    /** Words between two character offsets of the chapter. */
    fun wordsBetween(from: Int, to: Int): Int {
        val text = content.text
        val a = text.offsetByCodePoints(0, from.coerceIn(0, map.chars))
        val b = text.offsetByCodePoints(0, to.coerceIn(0, map.chars))
        return countWords(text, minOf(a, b), maxOf(a, b))
    }

    internal fun pageBottom(page: Int): Int {
        var last = (if (page + 1 < pageCount) breaks[page + 1] else layout.lineCount) - 1
        while (last > breaks[page] && blank(layout, last)) last--
        return spacing.bottom(layout, last)
    }

    /** `sign`: the colour of the signs of footnotes. */
    fun draw(canvas: Canvas, page: Int, color: Int, sign: Int = color) {
        if (page !in 0 until pageCount) return
        val top = layout.getLineTop(breaks[page])
        val bottom = pageBottom(page)
        layout.paint.color = color
        signs.colour = sign
        canvas.save()
        canvas.clipRect(0f, 0f, style.pageWidth.toFloat(), (bottom - top).toFloat())
        canvas.translate(0f, -top.toFloat())
        layout.draw(canvas)
        canvas.restore()
    }

    companion object {
        private fun blank(layout: Layout, line: Int): Boolean =
            layout.text.subSequence(layout.getLineStart(line), layout.getLineEnd(line)).isBlank()

        /** Length of the chapter heading when the text opens with it. */
        private fun headingLength(content: ChapterContent): Int {
            val line = content.text.indexOf('\n').let { if (it < 0) content.text.length else it }
            val title = content.title.trim()
            return if (line in 1..200 && content.text.substring(0, line) == title) line else 0
        }

        /**
         * Lays the chapter out. With `anchor` (an offset in characters) the
         * page breaks are placed so that one page starts exactly at the line
         * holding that offset: a position from another device or a bookmark
         * then opens at the top of the screen, not in the middle of a page.
         */
        /**
         * Paragraphs that are headings, as ranges of the displayed text: the
         * opening line when it is the chapter title or looks like one ("Глава
         * 5…"), and the lines the table of contents points at.
         */
        private fun headings(
            content: ChapterContent, map: TextMap, toc: List<Pair<Int, String>>
        ): List<IntRange> {
            val shown = map.display
            fun paragraph(at: Int): IntRange? {
                var start = at.coerceIn(0, shown.length)
                while (start < shown.length && shown[start] == '\n') start++
                if (start >= shown.length) return null
                while (start > 0 && shown[start - 1] != '\n') start--
                val end = shown.indexOf('\n', start).let { if (it < 0) shown.length else it }
                return if (end - start in 1..240) start until end else null
            }
            // The # of Markdown says that it is one, and is not shown.
            fun bare(line: String) = line.trimStart('#', ' ').trim()
            fun plain(range: IntRange) = bare(shown.substring(range.first, range.last + 1).replace("­", ""))
            val found = ArrayList<IntRange>()
            paragraph(0)?.let { first ->
                val line = plain(first)
                // In a file that goes on with a chapter nobody has written that title: a paragraph that happens to begin with it is none.
                val known = headingLength(content) > 0 || content.opens && saysTitle(line, bare(content.title))
                if (first.first == 0 && line.isNotEmpty() && !line.contains('￼') &&
                    (known || saysChapter(line))
                ) {
                    found += first
                }
            }
            for ((offset, title) in toc) {
                // There the core has made the line for a file that the contents forgot.
                if (offset == 0 && !content.opens) continue
                val range = paragraph(map.toDisplay(offset)) ?: continue
                if (range in found || plain(range).contains('￼')) continue
                if (saysTitle(plain(range), bare(title))) found += range
            }
            return found
        }

        /**
         * Lays the chapter out. `toc` are the entries of the table of
         * contents inside this chapter (offset, title): their lines are shown
         * as headings.
         */
        fun build(
            index: Int, content: ChapterContent, style: PageStyle, anchor: Int?,
            toc: List<Pair<Int, String>> = emptyList(),
        ): ChapterPages {
            val map = TextMap(content.text, style.justify, style.names)
            // A builder keeps its spans in a tree: thousands of paragraphs stay fast.
            val text = android.text.SpannableStringBuilder(map.display)
            val shown = map.display
            val titles = headings(content, map, toc)
            val headed = titles.any { shown.substring(0, it.first).isBlank() }
            for (range in titles) {
                text.setSpan(RelativeSizeSpan(TITLE_SCALE), range.first, range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                text.setSpan(
                    android.text.style.StyleSpan(Typeface.BOLD), range.first, range.last + 1,
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
                )
            }
            // After the headings: what is small in one of them is small beside its large letters.
            val signs = SignColour()
            dress(text, content, map, style.font, signs)
            // Indent of the first line of every paragraph of text.
            if (style.indent > 0f) {
                val width = (style.textSize * 0.62f * style.indent).roundToInt()
                var start = 0
                while (start < shown.length) {
                    val end = shown.indexOf('\n', start).let { if (it < 0) shown.length else it }
                    val heading = titles.any { start in it }
                    if (end > start && !heading && shown[start] != '￼') {
                        text.setSpan(
                            android.text.style.LeadingMarginSpan.Standard(width, 0), start, end,
                            Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
                        )
                    }
                    start = end + 1
                }
            }
            val paint = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
                textSize = style.textSize
                typeface = Fonts.typeface(style.font)
                // Hyphenation rules follow the language of the text.
                textLocale = if (content.text.take(400).any { it in 'Ѐ'..'ӿ' }) {
                    Locale.forLanguageTag("ru")
                } else {
                    Locale.getDefault()
                }
            }
            val spacing = LineSpacing(map, style, paint.fontMetricsInt.let { it.descent - it.ascent })
            for (image in content.images) {
                val at = map.toDisplay(image.offset.toInt())
                if (at < text.length && text[at] == '\uFFFC') {
                    text.setSpan(
                        PictureSpan(image, style.pageWidth, spacing.pictureLimit(at), style.density),
                        at, at + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
                    )
                }
            }
            if (text.isNotEmpty()) text.setSpan(spacing.span(paint, titles), 0, text.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            val layout = StaticLayout.Builder
                .obtain(text, 0, text.length, paint, style.pageWidth)
                .setIncludePad(false)
                .setBreakStrategy(Layout.BREAK_STRATEGY_HIGH_QUALITY)
                .setHyphenationFrequency(
                    if (style.justify) Layout.HYPHENATION_FREQUENCY_NORMAL
                    else Layout.HYPHENATION_FREQUENCY_NONE
                )
                .setJustificationMode(
                    if (style.justify) Layout.JUSTIFICATION_MODE_INTER_WORD
                    else Layout.JUSTIFICATION_MODE_NONE
                )
                .build()

            val canonical = forward(layout, map, spacing, 0, style.pageHeight)
            if (anchor == null || anchor <= 0) {
                return ChapterPages(index, content, style, layout, map, spacing, signs, canonical.toIntArray(), -1, headed)
            }
            var line = layout.getLineForOffset(map.toDisplay(anchor))
            while (line < layout.lineCount - 1 && blank(layout, line)) line++
            val known = canonical.binarySearch(line)
            if (known >= 0) {
                // The anchor already is a page start of the natural paging.
                return ChapterPages(index, content, style, layout, map, spacing, signs, canonical.toIntArray(), known, headed)
            }
            val before = backward(layout, map, spacing, line, style.pageHeight)
            val breaks = before + forward(layout, map, spacing, line, style.pageHeight)
            return ChapterPages(index, content, style, layout, map, spacing, signs, breaks.toIntArray(), before.size, headed)
        }

        private const val NBSP = '\u00A0'

        /** Whether this Android widens blanks that hold two words together as well; when it does, it forgets them while it counts. */
        private val NBSP_GROWS: Boolean by lazy {
            if (android.os.Build.VERSION.SDK_INT < 29) return@lazy false
            val paint = TextPaint().apply { textSize = 40f }
            val plain = paint.measureText("\u00A0")
            paint.wordSpacing = 10f
            paint.measureText("\u00A0") > plain + 5f
        }

        /** So far beside a sign a finger still means it, in dp. */
        private const val REACH = 15f

        /** Italics, bold, small and struck letters, and the signs of footnotes. */
        private fun dress(text: android.text.SpannableStringBuilder, content: ChapterContent, map: TextMap, font: String, signs: SignColour) {
            fun over(from: Int, to: Int, vararg spans: Any) {
                if (to > from) for (span in spans) text.setSpan(span, from, to, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            for (run in content.runs) {
                val from = map.toDisplay(run.from.toInt())
                val to = map.toDisplay(run.to.toInt())
                if (run.hidden) {
                    over(from, to, if ((from until to).any { text[it].isWhitespace() }) HiddenSpan() else NothingSpan())
                    continue
                }
                if (run.capitals) capitals(text, from, to) { a, b -> over(a, b, SmallSpan.capitals()) }
                if (run.italic) over(from, to, Fonts.italic(font)?.let(::ItalicSpan) ?: StyleSpan(Typeface.ITALIC))
                if (run.bold) over(from, to, StyleSpan(Typeface.BOLD))
                if (run.struck) over(from, to, StrikethroughSpan())
                // More than that is no figure: somebody has raised a whole sentence.
                if (to - from <= FIGURE) {
                    if (run.raised) over(from, to, SmallSpan.raised()) else if (run.lowered) over(from, to, SmallSpan.lowered())
                }
            }
            for (link in content.links) if (link.note) {
                val from = map.toDisplay(link.from.toInt())
                val to = map.toDisplay(link.to.toInt())
                // A sign that is only typed in brackets, "[12]", stands above the line like all others.
                if (text.getSpans(from, to, SmallSpan::class.java).isEmpty()) over(from, to, SmallSpan.raised())
                over(from, to, SignSpan(signs))
            }
        }

        private const val FIGURE = 14

        /** Small letters that are to look like capitals become such, and each piece of them is smaller than the true ones. */
        private fun capitals(text: android.text.SpannableStringBuilder, from: Int, to: Int, piece: (Int, Int) -> Unit) {
            var begun = -1
            for (at in from until to) {
                val large = text[at].uppercaseChar()
                val small = large != text[at]
                if (small) text.replace(at, at + 1, large.toString())
                if (small && begun < 0) begun = at
                if (!small && begun >= 0) {
                    piece(begun, at)
                    begun = -1
                }
            }
            if (begun >= 0) piece(begun, to)
        }

        /** Page starts from `from` to the end of the chapter. */
        private fun forward(layout: Layout, map: TextMap, spacing: LineSpacing, from: Int, height: Int): List<Int> {
            val starts = ArrayList<Int>()
            val count = layout.lineCount
            var line = from
            while (line < count) {
                starts.add(line)
                val top = layout.getLineTop(line)
                var end = line
                while (end + 1 < count && spacing.bottom(layout, end + 1) - top <= height) end++
                // A word is not split between two pages when a line or two can
                // be moved to the next page instead.
                var moved = 0
                while (moved < 2 && end > line && end + 1 < count &&
                    map.insideWord(layout.getLineStart(end + 1))
                ) {
                    end--
                    moved++
                }
                line = end + 1
                // Skip any remaining whitespace at the edge of the source.
                while (line < count && blank(layout, line)) line++
            }
            if (starts.isEmpty()) starts.add(0)
            return starts
        }

        /** Page starts covering the lines before `before`, filled from the end. */
        private fun backward(layout: Layout, map: TextMap, spacing: LineSpacing, before: Int, height: Int): List<Int> {
            val starts = ArrayList<Int>()
            var end = before - 1
            while (end >= 0 && blank(layout, end)) end--
            while (end >= 0) {
                val bottom = spacing.bottom(layout, end)
                var start = end
                while (start > 0 && bottom - layout.getLineTop(start - 1) <= height) start--
                while (start < end && blank(layout, start)) start++
                var moved = 0
                while (moved < 2 && start < end && map.insideWord(layout.getLineStart(start))) {
                    start++
                    moved++
                }
                starts.add(start)
                end = start - 1
                while (end >= 0 && blank(layout, end)) end--
            }
            starts.reverse()
            if (starts.isNotEmpty()) starts[0] = 0
            return starts
        }
    }
}

/**
 * Words chosen with a long press on one page: the word pressed first
 * (`anchor…`) and the whole selection, as indices in the displayed text.
 */
data class TextSelection(
    val chapter: ChapterPages,
    val page: Int,
    val column: Int,
    val anchorStart: Int,
    val anchorEnd: Int,
    val start: Int,
    val end: Int,
)
