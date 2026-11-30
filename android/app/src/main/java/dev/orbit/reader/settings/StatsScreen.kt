package dev.orbit.reader.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.ReadingSummary
import dev.orbit.reader.ui.BackArrow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.Locale

/** How much was read: in total, the reading speed, and by book (all devices). */
@Composable
fun StatsScreen(library: OrbitLibrary, open: (String) -> Unit, close: () -> Unit) {
    BackHandler(onBack = close)
    val summary by produceState<ReadingSummary?>(null) {
        value = withContext(Dispatchers.IO) { library.readingSummary() }
    }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            Modifier
                .fillMaxSize()
                .safeDrawingPadding()
                .padding(horizontal = 20.dp, vertical = 12.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.clickable(onClick = close).padding(12.dp)) {
                    BackArrow(MaterialTheme.colorScheme.onBackground)
                }
                Text("Статистика чтения", style = MaterialTheme.typography.headlineMedium)
            }
            val data = summary ?: return@Column
            @OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
            androidx.compose.foundation.layout.FlowRow(
                Modifier
                    .widthIn(max = 900.dp)
                    .padding(vertical = 16.dp, horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(28.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Figure(duration(data.seconds), "всего чтения")
                Figure(String.format(Locale.forLanguageTag("ru"), "%,d", data.words.toLong()), "слов прочитано")
                Figure(
                    "${data.wordsPerMinute}",
                    if (data.measured) "слов в минуту" else "слов в минуту (пока оценка)"
                )
                Figure("${data.started}", "книг начато")
                Figure("${data.finished}", "книг дочитано")
            }
            Text(
                "Время и слова собраны со всех устройств: компьютера, планшета, телефона.",
                Modifier.padding(horizontal = 12.dp),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(8.dp))
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            LazyColumn(Modifier.fillMaxSize()) {
                items(data.books, key = { it.id }) { book ->
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .widthIn(max = 900.dp)
                            .clickable { open(book.id) }
                            .padding(horizontal = 12.dp, vertical = 12.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(
                                    book.title, style = MaterialTheme.typography.titleMedium,
                                    fontFamily = FontFamily.Serif, maxLines = 1, overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    book.author, style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1
                                )
                            }
                            Spacer(Modifier.width(16.dp))
                            Column(horizontalAlignment = Alignment.End) {
                                Text(duration(book.seconds), style = MaterialTheme.typography.titleSmall)
                                Text(
                                    String.format(Locale.forLanguageTag("ru"), "%,d слов", book.words.toLong()) +
                                        if (book.devices > 1u) " · ${book.devices} устр." else "",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                        Spacer(Modifier.height(6.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            LinearProgressIndicator(
                                progress = { book.percent.coerceIn(0f, 1f) },
                                modifier = Modifier
                                    .weight(1f)
                                    .height(4.dp)
                                    .clip(RoundedCornerShape(2.dp)),
                                drawStopIndicator = {},
                                gapSize = 0.dp,
                            )
                            Spacer(Modifier.width(10.dp))
                            Text(
                                "${(book.percent * 100).toInt()} %",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f))
                }
            }
        }
    }
}

@Composable
private fun Figure(value: String, label: String) {
    Column {
        Text(value, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.primary)
        Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** "12 ч 05 мин" or "7 мин". */
private fun duration(seconds: Double): String {
    val minutes = (seconds / 60).toLong()
    return if (minutes >= 60) "${minutes / 60} ч ${"%02d".format(minutes % 60)} мин" else "$minutes мин"
}
