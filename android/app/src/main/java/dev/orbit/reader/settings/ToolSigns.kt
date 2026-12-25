package dev.orbit.reader.settings

import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.look.Signs
import dev.orbit.reader.say.t

// The buttons under a page as signs with one word each, the same in the settings and in the editor of the bar.

/** Letters, large and small: how the text looks. */
private const val LETTERS = "M3 18.5L8.2 5.5L13.4 18.5M4.8 14.2H11.6M21 11V18.5M21 14.8A2.7 3.7 0 1 0 15.6 14.8A2.7 3.7 0 1 0 21 14.8"

fun signOf(button: ToolButton): String = when (button) {
    ToolButton.DayNight -> Signs.MOON
    ToolButton.Chapters -> Signs.LIST
    ToolButton.Bookmarks -> Signs.FLAG
    ToolButton.Search -> Signs.SEARCH
    ToolButton.Pictures -> Signs.PICTURE
    ToolButton.Auto -> Signs.PLAY
    ToolButton.Look -> LETTERS
    ToolButton.Themes -> Signs.COLOURS
    ToolButton.Control -> Signs.TOUCH
    ToolButton.Filter -> Signs.WARM
    ToolButton.Eink -> Signs.PAPER
    ToolButton.Scroll -> Signs.SCROLL
    ToolButton.Rotation -> Signs.SCREEN
    ToolButton.Sync -> Signs.CLOUD
}

/** Its name in a list. */
fun nameOf(button: ToolButton): String = button.label

/** The word under it in the bar. */
fun shortOf(button: ToolButton): String = when (button) {
    ToolButton.DayNight -> t("app.settings.tool.night.short")
    ToolButton.Auto -> t("app.settings.tool.auto.short")
    ToolButton.Look -> t("app.settings.tool.text.short")
    ToolButton.Filter -> t("app.settings.tool.warm.short")
    ToolButton.Sync -> t("app.reader.tool.exchange")
    else -> button.label
}
