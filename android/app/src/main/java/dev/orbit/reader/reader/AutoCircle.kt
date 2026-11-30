package dev.orbit.reader.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * The circle of automatic page turns at the right edge: the ring fills up
 * until the page turns, the number is the seconds left. A tap pauses and
 * opens a small panel with the seconds, the time per screen, "Продолжить",
 * faster, slower and stop.
 */
@Composable
fun AutoCircle(
    progress: Float,
    secondsLeft: Int,
    secondsPerScreen: Int,
    paused: Boolean,
    color: Color,
    modifier: Modifier,
    toggle: () -> Unit,
    faster: () -> Unit,
    slower: () -> Unit,
    stop: () -> Unit,
) {
    if (!paused) {
        Box(
            modifier
                .size(36.dp)
                .clip(CircleShape)
                .background(color.copy(alpha = 0.08f))
                .clickable(onClick = toggle),
            contentAlignment = Alignment.Center
        ) {
            Ring(progress, color)
            Text(secondsLeft.toString(), color = color.copy(alpha = 0.75f), fontSize = 10.sp)
        }
        return
    }
    Surface(
        modifier,
        shape = RoundedCornerShape(16.dp),
        tonalElevation = 6.dp,
        shadowElevation = 8.dp
    ) {
        Column(
            Modifier.padding(12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text("Автолистание · пауза", style = MaterialTheme.typography.labelMedium)
            Box(Modifier.size(52.dp), contentAlignment = Alignment.Center) {
                Ring(progress, MaterialTheme.colorScheme.onSurface)
                Text("$secondsLeft с", style = MaterialTheme.typography.titleSmall)
            }
            Text(
                "на экран ≈ $secondsPerScreen с",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Small("−", "быстрее", faster)
                Small("+", "медленнее", slower)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Small("▶", "дальше", toggle)
                Small("✕", "выкл.", stop)
            }
        }
    }
}

@Composable
private fun Ring(progress: Float, color: Color) {
    Canvas(Modifier.size(32.dp)) {
        val stroke = 3.dp.toPx()
        val inset = stroke / 2
        val box = Size(size.width - stroke, size.height - stroke)
        drawArc(color.copy(alpha = 0.18f), 0f, 360f, false, Offset(inset, inset), box, style = Stroke(stroke))
        drawArc(
            color.copy(alpha = 0.6f), -90f, 360f * progress.coerceIn(0f, 1f), false, Offset(inset, inset), box,
            style = Stroke(stroke, cap = StrokeCap.Round)
        )
    }
}

@Composable
private fun Small(label: String, hint: String, onClick: () -> Unit) {
    Column(
        Modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 2.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            Modifier
                .size(36.dp)
                .clip(CircleShape)
                .background(MaterialTheme.colorScheme.primaryContainer),
            contentAlignment = Alignment.Center
        ) { Text(label, color = MaterialTheme.colorScheme.onPrimaryContainer, fontSize = 16.sp) }
        Text(hint, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
