package dev.orbit.reader.reader

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.text.Layout
import android.text.SpannableString
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextPaint
import android.text.style.RelativeSizeSpan
import android.text.style.ReplacementSpan
import android.util.LruCache
import dev.orbit.reader.core.ChapterContent
import dev.orbit.reader.core.ImageRef
import java.util.Locale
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
    /** Height of the empty line between paragraphs, in lines (1 = a whole line). */
    val paragraphSpacing: Float = 1f,
    /** Indent of the first line of a paragraph in widths of "м". */
    val indent: Float = 0f,
)

/** Gives the empty line between two paragraphs its own height. */
private class GapSpan(private val factor: Float) : android.text.style.LineHeightSpan {
    override fun chooseHeight(
        text: CharSequence, start: Int, end: Int, spanstartv: Int, lineHeight: Int, fm: Paint.FontMetricsInt
    ) {
        val height = fm.descent - fm.ascent
        val wanted = (height * factor).roundToInt()
        // The line keeps its top; only its depth changes.
        fm.descent = fm.ascent + wanted
        fm.bottom = fm.descent
        fm.top = fm.ascent
    }
}

/** Openings of chapter headings that are not in the table of contents. */
private val HEADING = Regex(
    "^(глава|часть|книга|том|пролог|эпилог|интерлюдия|послесловие|предисловие|chapter|part|prologue|epilogue|interlude)\\b.*",
    RegexOption.IGNORE_CASE
)

/** Decoded illustrations, shared by all pages and limited by memory. */
object Pictures {
    private val cache = object : LruCache<String, Bitmap>(
        (Runtime.getRuntime().maxMemory() / 6).coerceAtMost(96L * 1024 * 1024).toInt()
    ) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.byteCount
    }

    /** Size of the image in its own pixels, or null when it cannot be read. */
    fun size(path: String): Pair<Int, Int>? {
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
        val key = "$path@$width"
        cache.get(key)?.let { return it }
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
    private val height: Int
    private val readable: Boolean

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
        val bitmap = if (readable) Pictures.load(image.path, width, height) else null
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
                image.alt.ifBlank { "Иллюстрация недоступна" },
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
    /** First line of every page, ascending; the first page starts at line 0. */
    private val breaks: IntArray,
    /**
     * Index of the page that must stay a left page of a two-page spread, or
     * -1 when the chapter is paged from its start.
     */
    val anchorPage: Int,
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

    // ---- Selection ----------------------------------------------------------

    /** Index in the displayed text under a point of a page, or null outside the text. */
    fun hit(page: Int, x: Float, y: Float): Int? {
        if (page !in 0 until pageCount) return null
        val first = breaks[page]
        val end = if (page + 1 < pageCount) breaks[page + 1] else layout.lineCount
        val top = layout.getLineTop(first)
        val line = layout.getLineForVertical((top + y).toInt())
        if (line < first || line >= end) return null
        return layout.getOffsetForHorizontal(line, x.coerceIn(0f, style.pageWidth.toFloat()))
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
    fun selectedText(start: Int, end: Int): String {
        val text = content.text
        val from = text.offsetByCodePoints(0, map.toChars(start).coerceIn(0, map.chars))
        val to = text.offsetByCodePoints(0, map.toChars(end).coerceIn(0, map.chars))
        return text.substring(minOf(from, to), maxOf(from, to)).replace('￼', ' ').trim()
    }

    /** Offset of a displayed index in characters of the core. */
    fun charsAt(display: Int): Int = map.toChars(display)

    /** Highlight of a selection on one page, in the coordinates of that page. */
    fun selectionPath(page: Int, start: Int, end: Int): android.graphics.Path? {
        if (page !in 0 until pageCount || start >= end) return null
        val first = breaks[page]
        val path = android.graphics.Path()
        layout.getSelectionPath(start, end, path)
        path.offset(0f, -layout.getLineTop(first).toFloat())
        return path
    }

    // ---- Continuous scrolling: the chapter as one tall column ---------------

    /** Height of the whole chapter in pixels. */
    val height: Int get() = layout.height

    /** Draws the part of the chapter from `top` to `bottom` (chapter pixels) at the canvas origin. */
    fun drawSpan(canvas: Canvas, top: Float, bottom: Float, color: Int) {
        layout.paint.color = color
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
        if (line + 1 < layout.lineCount && layout.getLineBottom(line) - at < at - layout.getLineTop(line)) line++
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
    val lineHeight: Int get() = if (layout.lineCount > 1) layout.getLineBottom(1) - layout.getLineTop(1) else layout.height

    /** Index in the displayed text under a point of the whole chapter. */
    fun hitAbsolute(x: Float, y: Float): Int {
        val line = layout.getLineForVertical(y.toInt().coerceIn(0, height))
        return layout.getOffsetForHorizontal(line, x.coerceIn(0f, style.pageWidth.toFloat()))
    }

    /** Highlight of a selection in chapter pixels. */
    fun selectionPathAbsolute(start: Int, end: Int): android.graphics.Path? {
        if (start >= end) return null
        return android.graphics.Path().also { layout.getSelectionPath(start, end, it) }
    }

    /** Words between two character offsets of the chapter. */
    fun wordsBetween(from: Int, to: Int): Int {
        val text = content.text
        val a = text.offsetByCodePoints(0, from.coerceIn(0, map.chars))
        val b = text.offsetByCodePoints(0, to.coerceIn(0, map.chars))
        return countWords(text, minOf(a, b), maxOf(a, b))
    }

    fun draw(canvas: Canvas, page: Int, color: Int) {
        if (page !in 0 until pageCount) return
        val first = breaks[page]
        var last = (if (page + 1 < pageCount) breaks[page + 1] else layout.lineCount) - 1
        while (last > first && blank(layout, last)) last--
        val top = layout.getLineTop(first)
        val bottom = layout.getLineBottom(last)
        layout.paint.color = color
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
            fun plain(range: IntRange) = shown.substring(range.first, range.last + 1)
                .replace("­", "").trim()
            fun same(a: String, b: String): Boolean {
                val x = a.lowercase().replace(Regex("\\s+"), " ")
                val y = b.lowercase().replace(Regex("\\s+"), " ")
                return x.isNotEmpty() && y.isNotEmpty() && (x == y || x.startsWith(y) || y.startsWith(x))
            }
            val found = ArrayList<IntRange>()
            paragraph(0)?.let { first ->
                val line = plain(first)
                val known = headingLength(content) > 0 || same(line, content.title.trim())
                if (first.first == 0 && line.isNotEmpty() && !line.contains('￼') &&
                    (known || (line.length <= 120 && HEADING.matches(line)))
                ) {
                    found += first
                }
            }
            for ((offset, title) in toc) {
                val range = paragraph(map.toDisplay(offset)) ?: continue
                if (range in found || plain(range).contains('￼')) continue
                if (same(plain(range), title.trim())) found += range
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
            for (range in titles) {
                text.setSpan(RelativeSizeSpan(1.5f), range.first, range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                text.setSpan(
                    android.text.style.StyleSpan(Typeface.BOLD), range.first, range.last + 1,
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
                )
            }
            // Space between paragraphs: the empty line between them gets its height.
            if (style.paragraphSpacing != 1f) {
                var at = shown.indexOf("\n\n")
                while (at >= 0) {
                    var blank = at + 1
                    while (blank < shown.length && shown[blank] == '\n') {
                        text.setSpan(GapSpan(style.paragraphSpacing), blank, blank + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        blank++
                    }
                    at = shown.indexOf("\n\n", blank)
                }
            }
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
            // A picture line must fit on one page together with its spacing.
            val pictureHeight = (style.pageHeight / style.lineSpacing).toInt() - 2
            for (image in content.images) {
                val at = map.toDisplay(image.offset.toInt())
                if (at < text.length && text[at] == '￼') {
                    text.setSpan(
                        PictureSpan(image, style.pageWidth, pictureHeight, style.density),
                        at, at + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
                    )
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
            val layout = StaticLayout.Builder
                .obtain(text, 0, text.length, paint, style.pageWidth)
                .setLineSpacing(0f, style.lineSpacing)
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

            val canonical = forward(layout, map, 0, style.pageHeight)
            if (anchor == null || anchor <= 0) {
                return ChapterPages(index, content, style, layout, map, canonical.toIntArray(), -1)
            }
            var line = layout.getLineForOffset(map.toDisplay(anchor))
            while (line < layout.lineCount - 1 && blank(layout, line)) line++
            val known = canonical.binarySearch(line)
            if (known >= 0) {
                // The anchor already is a page start of the natural paging.
                return ChapterPages(index, content, style, layout, map, canonical.toIntArray(), known)
            }
            val before = backward(layout, map, line, style.pageHeight)
            val breaks = before + forward(layout, map, line, style.pageHeight)
            return ChapterPages(index, content, style, layout, map, breaks.toIntArray(), before.size)
        }

        /** Page starts from `from` to the end of the chapter. */
        private fun forward(layout: Layout, map: TextMap, from: Int, height: Int): List<Int> {
            val starts = ArrayList<Int>()
            val count = layout.lineCount
            var line = from
            while (line < count) {
                starts.add(line)
                val top = layout.getLineTop(line)
                var end = line
                while (end + 1 < count && layout.getLineBottom(end + 1) - top <= height) end++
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
                // The empty line between paragraphs belongs to the page that
                // ends there, so no page starts with an empty row.
                while (line < count && blank(layout, line)) line++
            }
            if (starts.isEmpty()) starts.add(0)
            return starts
        }

        /** Page starts covering the lines before `before`, filled from the end. */
        private fun backward(layout: Layout, map: TextMap, before: Int, height: Int): List<Int> {
            val starts = ArrayList<Int>()
            var end = before - 1
            while (end >= 0 && blank(layout, end)) end--
            while (end >= 0) {
                val bottom = layout.getLineBottom(end)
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
