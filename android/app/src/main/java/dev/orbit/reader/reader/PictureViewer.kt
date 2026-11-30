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
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.BookImage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The pictures of the book on the whole screen, in reading order: swipe to
 * the next one, pinch or double tap to zoom, "К месту в книге" to read on
 * from where the picture is.
 */
@Composable
fun PictureViewer(
    images: List<BookImage>,
    start: Int,
    close: () -> Unit,
    goTo: (BookImage) -> Unit,
) {
    BackHandler(onBack = close)
    val pager = rememberPagerState(initialPage = start.coerceIn(0, (images.size - 1).coerceAtLeast(0))) { images.size }
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black)
    ) {
        HorizontalPager(pager, Modifier.fillMaxSize(), key = { images[it].path }) { page ->
            ZoomableImage(images[page])
        }
        Row(
            Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .background(Color.Black.copy(alpha = 0.55f))
                .safeDrawingPadding()
                .padding(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            TextButton(onClick = close) { Text("✕  Закрыть", color = Color.White) }
            Spacer(Modifier.weight(1f))
            Text("${pager.currentPage + 1} из ${images.size}", color = Color.White.copy(alpha = 0.8f))
            Spacer(Modifier.weight(1f))
            TextButton(onClick = { images.getOrNull(pager.currentPage)?.let(goTo) }) {
                Text("К месту в книге", color = Color.White)
            }
        }
    }
}

@Composable
private fun ZoomableImage(image: BookImage) {
    val bitmap by produceState<Bitmap?>(null, image.path) {
        value = withContext(Dispatchers.IO) {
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
    }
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
        val shown = bitmap
        if (shown == null) {
            CircularProgressIndicator()
        } else {
            Image(
                shown.asImageBitmap(), image.alt,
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
