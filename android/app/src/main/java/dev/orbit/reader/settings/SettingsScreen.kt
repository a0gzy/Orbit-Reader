package dev.orbit.reader.settings

import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.orbit.reader.BuildConfig
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.core.dropboxBeginLogin
import dev.orbit.reader.core.dropboxFinishLogin
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.ui.BackArrow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

@Composable
fun SettingsScreen(library: OrbitLibrary, settings: Settings, cloud: Cloud, close: () -> Unit) {
    BackHandler(onBack = close)
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            Modifier
                .fillMaxSize()
                .safeDrawingPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.clickable(onClick = close).padding(12.dp)) {
                    BackArrow(MaterialTheme.colorScheme.onBackground)
                }
                Text("Настройки", style = MaterialTheme.typography.headlineMedium)
            }
            Column(
                Modifier
                    .widthIn(max = 760.dp)
                    .padding(horizontal = 12.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Section("Dropbox")
                DropboxSettings(cloud)
                Section("Чтение")
                ReadingSettings(settings)
                Section("О приложении")
                Text(
                    "Orbit Reader ${BuildConfig.VERSION_NAME} · устройство ${library.device()}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(24.dp))
            }
        }
    }
}

@Composable
private fun Section(title: String) {
    Column {
        Spacer(Modifier.height(10.dp))
        Text(title, style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.height(6.dp))
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
    }
}

@Composable
private fun DropboxSettings(cloud: Cloud) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var appKey by rememberSaveable { mutableStateOf(cloud.appKey) }
    var root by rememberSaveable { mutableStateOf(cloud.root) }
    var test by rememberSaveable { mutableStateOf(cloud.testServer) }
    var verifier by rememberSaveable { mutableStateOf<String?>(null) }
    var code by rememberSaveable { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    if (cloud.signedIn) {
        Text("Подключено · папка ${cloud.root}", style = MaterialTheme.typography.bodyLarge)
        cloud.status?.let {
            Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Button(onClick = { cloud.syncNow() }, enabled = !cloud.syncing) { Text("Синхронизировать сейчас") }
            if (cloud.syncing) CircularProgressIndicator(Modifier.width(24.dp).height(24.dp))
            OutlinedButton(onClick = { cloud.signOut() }) { Text("Выйти") }
        }
        Toggle(
            "Синхронизировать сами",
            "При открытии и закрытии книги, через полминуты после листания и когда приложение уходит с экрана",
            cloud.autoSync
        ) { cloud.setAuto(it) }
        Text(
            "Позиции, закладки и статистика идут через orbit-progress-v1.json — так же, как у Orbit на компьютере. " +
                "С Moon+ Reader позиция обменивается через его файлы .po: для этого книга должна лежать в папке ${cloud.root} " +
                "под тем же именем, что у Moon+.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        if (cloud.log.isNotEmpty()) {
            Text("Журнал", style = MaterialTheme.typography.titleSmall)
            for (line in cloud.log.take(12)) {
                Text("· $line", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        return
    }

    Text(
        "Книги из Dropbox, общая позиция с компьютером и с Moon+ Reader. Вход — один раз: " +
            "откроется страница Dropbox, разрешите доступ и вставьте сюда код со страницы.",
        style = MaterialTheme.typography.bodyMedium
    )
    OutlinedTextField(
        root, { root = it }, Modifier.fillMaxWidth(),
        label = { Text("Папка книг в Dropbox") }, singleLine = true
    )
    OutlinedTextField(
        appKey, { appKey = it }, Modifier.fillMaxWidth(),
        label = { Text("App Key") }, singleLine = true,
        supportingText = { Text("Ключ своего приложения Dropbox; уже подставлен тот же, что на компьютере") }
    )
    if (BuildConfig.DEBUG) {
        OutlinedTextField(
            test, { test = it }, Modifier.fillMaxWidth(),
            label = { Text("Тестовый сервер (только для проверки)") }, singleLine = true,
            supportingText = { Text("Пусто — настоящий Dropbox. Например http://127.0.0.1:8787") }
        )
    }
    val pending = verifier
    if (pending == null) {
        Button(
            onClick = {
                cloud.configure(appKey, root, test)
                error = null
                scope.launch {
                    val start = withContext(Dispatchers.IO) { runCatching { dropboxBeginLogin(cloud.config()) } }
                    start.onSuccess {
                        verifier = it.verifier
                        try {
                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(it.url)))
                        } catch (failure: Exception) {
                            error = "Не открылся браузер: ${failure.message}"
                        }
                    }.onFailure { error = it.message ?: it.toString() }
                }
            },
            enabled = appKey.isNotBlank()
        ) { Text("Войти в Dropbox") }
    } else {
        OutlinedTextField(
            code, { code = it }, Modifier.fillMaxWidth(),
            label = { Text("Код со страницы Dropbox") }, singleLine = true
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedButton(onClick = {
                val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clip.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()?.trim()?.let { code = it }
            }) { Text("Вставить") }
            Button(
                onClick = {
                    busy = true
                    error = null
                    scope.launch {
                        val result = withContext(Dispatchers.IO) {
                            runCatching { dropboxFinishLogin(cloud.config(), pending, code.trim()) }
                        }
                        busy = false
                        result.onSuccess { token ->
                            cloud.signedIn(token)
                            verifier = null
                            code = ""
                            cloud.syncNow()
                        }.onFailure { error = it.message ?: it.toString() }
                    }
                },
                enabled = code.isNotBlank() && !busy
            ) { Text("Готово") }
            TextButton(onClick = { verifier = null; code = "" }) { Text("Отмена") }
            if (busy) CircularProgressIndicator(Modifier.width(24.dp).height(24.dp))
        }
    }
    error?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium) }
}

@Composable
private fun ReadingSettings(settings: Settings) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("Размер текста", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        OutlinedButton(onClick = { settings.fontSize -= 1f }, enabled = settings.fontSize > Settings.MIN_FONT) { Text("А−") }
        Text("${settings.fontSize.roundToInt()}", Modifier.width(48.dp), style = MaterialTheme.typography.titleMedium)
        OutlinedButton(onClick = { settings.fontSize += 1f }, enabled = settings.fontSize < Settings.MAX_FONT) { Text("А+") }
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("Тема", style = MaterialTheme.typography.bodyLarge)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((mode, label) in listOf(
                ThemeMode.System to "Как в системе",
                ThemeMode.Light to "Светлая",
                ThemeMode.Dark to "Тёмная",
            )) {
                FilterChip(selected = settings.theme == mode, onClick = { settings.theme = mode }, label = { Text(label) })
            }
        }
    }
    Toggle("Две страницы", "На планшете в горизонтальном положении", settings.spread) { settings.spread = it }
    Toggle("Ровный правый край", "Выравнивание по ширине с переносами слов", settings.justify) { settings.justify = it }
}

@Composable
private fun Toggle(title: String, hint: String, checked: Boolean, change: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            Text(hint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.width(12.dp))
        Switch(checked = checked, onCheckedChange = change)
    }
}
