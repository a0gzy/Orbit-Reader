package dev.orbit.reader.library

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import dev.orbit.reader.core.BookCard

/** A cover scaled for the shelf: from its file, or "sample:<name>", a drawn one of the example, which comes with the app. It is at least so `wide`, if the file is. */
internal fun thumbnail(path: String, wide: Int = 360): Bitmap? {
    if (path.startsWith("sample:")) {
        val drawn = "sample/${path.substringAfter(':')}.webp"
        return BookCard::class.java.classLoader?.getResourceAsStream(drawn)?.use(BitmapFactory::decodeStream)
    }
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path, bounds)
    if (bounds.outWidth <= 0) return null
    var sample = 1
    while (bounds.outWidth / (sample * 2) >= wide) sample *= 2
    return try {
        BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
    } catch (_: OutOfMemoryError) {
        null
    }
}
