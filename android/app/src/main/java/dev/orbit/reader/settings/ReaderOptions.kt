package dev.orbit.reader.settings

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import dev.orbit.reader.core.OrbitLibrary
import dev.orbit.reader.data.Cloud
import dev.orbit.reader.data.Settings
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.LocalLook
import dev.orbit.reader.look.answering
import dev.orbit.reader.say.t

/** Parts of the settings that can be reached from an open book, as the tabs of the drawer. */
enum class OptionsTab {
    Text, Theme, Control, Other;

    val label: String
        get() = when (this) {
            Text -> ToolButton.Look.label
            Theme -> t("app.reader.options.theme.short")
            Control -> ToolButton.Control.label
            Other -> t("app.reader.options.other.short")
        }
}

/**
 * What lies in the drawer over an open book: the page beside or above it is the living picture. `library` gives the small pictures the text and the
 * cover of the book; without it they show a sample of their own.
 */
@Composable
fun ReaderOptionsTabs(settings: Settings, initial: OptionsTab, cloud: Cloud? = null, library: OrbitLibrary? = null) {
    var tab by remember(initial) { mutableStateOf(initial) }
    val screen = LocalConfiguration.current.let { DpSize(it.screenWidthDp.dp, it.screenHeightDp.dp) }
    val opened = rememberOpened(library)
    // Written when the tab or the drawer closes, or when the settings are saved from here.
    val names = rememberNames(settings, atOnce = false)
    val narrow = screen.width < 700.dp
    // On a phone the drawer covers the page: letters and colours have to leave enough of it in sight.
    val most = if (!narrow) screen.height else screen.height * if (tab == OptionsTab.Text || tab == OptionsTab.Theme) 0.42f else 0.74f
    Column(Modifier.fillMaxWidth().then(if (narrow && !LocalLook.current.still) Modifier.animateContentSize(answering()) else Modifier)) {
        Tabs(OptionsTab.entries.map { it to it.label }, tab, Modifier.padding(horizontal = SIDE)) { tab = it }
        key(tab) {
            Column(Modifier.fillMaxWidth().heightIn(max = most).verticalScroll(rememberScrollState()).padding(horizontal = SIDE).padding(top = 14.dp, bottom = 26.dp)) {
                when (tab) {
                    OptionsTab.Text -> {
                        TextControls(settings, SIDE)
                        Spacer(Modifier.height(26.dp))
                        Group(t("app.reader.options.margins")) { MarginControls(settings, screen) }
                    }
                    OptionsTab.Theme -> {
                        PaperControls(settings)
                        Spacer(Modifier.height(18.dp))
                        LightControls(settings, inBook = true)
                        Spacer(Modifier.height(26.dp))
                        Group(t("app.reader.options.program")) { LookPart(settings, opened, shelf = false) }
                    }
                    OptionsTab.Control -> {
                        TouchControls(settings, opened.sample, screen)
                        Spacer(Modifier.height(24.dp))
                        BarControls(settings)
                        Spacer(Modifier.height(28.dp))
                        Group(ToolButton.Auto.label) { AutoControls(settings, opened.pace ?: DEFAULT_AUTO_SPEED, false) }
                    }
                    OptionsTab.Other -> {
                        ScreenControls(settings, false)
                        Spacer(Modifier.height(26.dp))
                        Group(t("app.reader.menu.names")) { NamesControls(names) }
                        if (cloud != null) {
                            Spacer(Modifier.height(26.dp))
                            Group(t("app.reader.options.transfer")) { SettingsTransfer(settings, cloud, before = names::keep) }
                        }
                    }
                }
            }
        }
    }
}

private val SIDE = 24.dp
