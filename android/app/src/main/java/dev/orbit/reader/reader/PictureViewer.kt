package dev.orbit.reader.reader

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.transformable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookImage
import dev.orbit.reader.look.Layer
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.LocalPresence
import dev.orbit.reader.look.Night
import dev.orbit.reader.look.PlainButton
import dev.orbit.reader.look.Sign
import dev.orbit.reader.look.Signs
import dev.orbit.reader.look.Words
import dev.orbit.reader.look.figureLetters
import dev.orbit.reader.look.sayLetters
import dev.orbit.reader.say.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The pictures of the book on the whole screen, in reading order: swipe to
 * the next one, pinch or double tap to zoom, "К месту в книге" to read on
 * from where the picture is. It lies above everything, also above the drawer it was opened from.
 */
@Composable
fun PictureViewer(
    images: List<BookImage>,
    start: Int,
    close: () -> Unit,
    goTo: (BookImage) -> Unit,
) = Layer {
    BackHandler(onBack = close)
    val there = LocalPresence.current
    val pager = rememberPagerState(initialPage = start.coerceIn(0, (images.size - 1).coerceAtLeast(0))) { images.size }
    // Around a picture it is dark in every look: its own colours count here. The words stand on that ground and not on the one of the light.
    val light: Night.() -> Color = { if (dark) text else Color.White }
    Box(Modifier.fillMaxSize().graphicsLayer { alpha = there() }.background(Color.Black)) {
        HorizontalPager(pager, Modifier.fillMaxSize(), key = { images[it].path }) { page -> ZoomableImage(images[page]) }
        Row(
            Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.72f), Color.Transparent)))
                .safeDrawingPadding()
                .padding(start = 6.dp, end = 10.dp, top = 6.dp, bottom = 26.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            SignButton(Signs.CROSS, t("app.reader.picture.close.spoken"), action = close, colour = light)
            Words(t("app.reader.number.of.all", "n" to pager.currentPage + 1, "all" to images.size), figureLetters(19f), Modifier.weight(1f), TextAlign.Center, maxLines = 1, colour = light)
            PlainButton(t("app.reader.picture.place.button"), sign = Signs.BOOK, colour = light) { images.getOrNull(pager.currentPage)?.let(goTo) }
        }
    }
}

@Composable
private fun ZoomableImage(image: BookImage) {
    // First whether it has been tried: a file that cannot be read must not look as if it were still on its way.
    val (tried, bitmap) = produceState<Pair<Boolean, Bitmap?>>(false to null, image.path) {
        value = true to withContext(Dispatchers.IO) {
            if (Pictures.isPdf(image.path)) return@withContext Pictures.load(image.path, 2048, 2048)
            // Full resolution, within reason for the memory of a phone.
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(image.path, bounds)
            var sample = 1
            while (bounds.outWidth / sample > 4096 || bounds.outHeight / sample > 4096) sample *= 2
            try {
                BitmapFactory.decodeFile(image.path, BitmapFactory.Options().apply { inSampleSize = sample })
            } catch (_: OutOfMemoryError) {
                null
            }
        }
    }.value
    var scale by remember { mutableFloatStateOf(1f) }
    var shift by remember { mutableStateOf(Offset.Zero) }
    val zoomState = rememberTransformableState { zoom, pan, _ ->
        scale = (scale * zoom).coerceIn(1f, 6f)
        shift = if (scale == 1f) Offset.Zero else shift + pan
    }
    Box(
        Modifier
            .fillMaxSize()
            .pointerInput(image.path) {
                detectTapGestures(onDoubleTap = {
                    if (scale > 1f) {
                        scale = 1f
                        shift = Offset.Zero
                    } else {
                        scale = 2.5f
                    }
                })
            }
            // Moving with one finger only while zoomed in, so a plain swipe
            // still turns to the next picture.
            .transformable(zoomState, canPan = { scale > 1f }),
        contentAlignment = Alignment.Center
    ) {
        if (tried && bitmap == null) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Sign(Signs.PICTURE, size = 46.dp, line = 1.3f) { Color.White.copy(alpha = 0.7f) }
                Words(t("app.reader.picture.broken"), sayLetters(15f, FontWeight.Medium), Modifier.padding(top = 12.dp)) { Color.White.copy(alpha = 0.8f) }
            }
        } else if (bitmap == null) {
            Waiting(Modifier, Color.White.copy(alpha = 0.7f), LocalLook.current.goal.let { if (it.dark) it.lamp else Color.White })
        } else {
            Image(
                bitmap.asImageBitmap(), image.alt,
                Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        translationX = shift.x
                        translationY = shift.y
                    },
                contentScale = ContentScale.Fit
            )
        }
    }
}
