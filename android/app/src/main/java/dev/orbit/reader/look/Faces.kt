package dev.orbit.reader.look

import android.content.Context
import android.graphics.Typeface
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.core.content.res.ResourcesCompat
import dev.orbit.reader.R

/** The fonts that come with the app (SIL Open Font License 1.1, see res/raw/ofl.txt); only the weights that are used. */
internal object Faces {
    /** Spectral: names of books and chapters. */
    val serif = FontFamily(
        Font(R.font.spectral_light, FontWeight.Light), Font(R.font.spectral_regular, FontWeight.Normal), Font(R.font.spectral_medium, FontWeight.Medium),
    )
    /** Sofia Sans: all small words. */
    val sans = FontFamily(
        Font(R.font.sofia_sans_medium, FontWeight.Medium), Font(R.font.sofia_sans_semibold, FontWeight.SemiBold), Font(R.font.sofia_sans_bold, FontWeight.Bold),
        Font(R.font.sofia_sans_extrabold, FontWeight.ExtraBold),
    )
    /** Sofia Sans Extra Condensed: figures and headings of a few words, narrow and strong. */
    val narrow = FontFamily(Font(R.font.sofia_sans_narrow_black, FontWeight.Black))

    /** Spectral for the page of a book, which is not drawn by Compose. */
    fun page(context: Context): Typeface? = runCatching { ResourcesCompat.getFont(context, R.font.spectral_regular) }.getOrNull()

    /** And its italics: Android would only slant the letters. */
    fun italic(context: Context): Typeface? = runCatching { ResourcesCompat.getFont(context, R.font.spectral_italic) }.getOrNull()
}
