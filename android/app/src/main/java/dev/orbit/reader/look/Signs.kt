package dev.orbit.reader.look

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** All signs of the program, drawn with one line of 2 on a grid of 24, round at its ends. */
object Signs {
    const val SEARCH = "M10.5 17A6.5 6.5 0 1 0 10.5 4A6.5 6.5 0 0 0 10.5 17M15.4 15.4L20 20"
    const val PLUS = "M12 5V19M5 12H19"
    const val MINUS = "M5 12H19"
    const val CROSS = "M6.5 6.5L17.5 17.5M17.5 6.5L6.5 17.5"
    const val CHECK = "M5 12.5L10 17.5L19.5 7"
    const val STAR = "M12 3.6L14.6 9L20.4 9.8L16.2 13.9L17.2 19.8L12 17L6.8 19.8L7.8 13.9L3.6 9.8L9.4 9Z"
    const val HEART = "M12 19.5C7 15.6 4 12.7 4 9.2A4.2 4.2 0 0 1 12 7.2A4.2 4.2 0 0 1 20 9.2C20 12.7 17 15.6 12 19.5Z"
    const val ARROW = "M4.5 12H19M13 6L19 12L13 18"
    const val BACK = "M19.5 12H5M11 6L5 12L11 18"
    const val BEFORE = "M14.5 6L8.5 12L14.5 18"
    const val AFTER = "M9.5 6L15.5 12L9.5 18"
    const val DOWN = "M7 10L12 15L17 10"
    const val UP = "M7 14.5L12 9.5L17 14.5"
    /** Out of Dropbox onto this device, and the other way. */
    const val FETCH = "M12 4.5V15.5M7 11L12 16L17 11M5 20H19"
    const val SEND = "M12 16V5M7 9.5L12 4.5L17 9.5M5 20H19"
    const val CLOUD = "M7 18.5H17.5A4 4 0 0 0 18 10.6A6 6 0 0 0 6.6 9.8A4.4 4.4 0 0 0 7 18.5Z"
    /** Everything is the same here and in Dropbox; something is wrong there. */
    const val SYNCED = "$CLOUD" + "M9.2 13.6L11.4 15.6L15 11.6"
    const val CLOUD_WRONG = "$CLOUD" + "M12.1 10.5V13M12.1 15.7V15.71"
    /** A device that may turn, and one that is held as it stands. */
    const val SCREEN = "M9.6 5.2L5.2 9.6A1.7 1.7 0 0 0 5.2 12L12 18.8A1.7 1.7 0 0 0 14.4 18.8L18.8 14.4A1.7 1.7 0 0 0 18.8 12L12 5.2A1.7 1.7 0 0 0 9.6 5.2Z" +
        "M15.6 3.2A9.2 9.2 0 0 1 20.8 8.4M8.4 20.8A9.2 9.2 0 0 1 3.2 15.6"
    const val HELD = "M8 10.6V8A4 4 0 0 1 16 8V10.6M6 10.6H18V19.6H6ZM12 14V16"
    const val TURN = "M19 12A7 7 0 1 1 16.5 6.6M16.8 3.4V7H13.2"
    const val MORE = "M12 5.6V5.61M12 12V12.01M12 18.4V18.41"
    const val TUNE = "M4 8H12.6M17.4 8H20M4 16H6.6M11.4 16H20M15 10.4A2.4 2.4 0 1 0 15 5.6A2.4 2.4 0 0 0 15 10.4M9 18.4A2.4 2.4 0 1 0 9 13.6A2.4 2.4 0 0 0 9 18.4"
    const val STATS = "M5.5 19V13M12 19V5M18.5 19V9.5"
    const val GRID = "M5 4.5H10V11H5ZM14 4.5H19V11H14ZM5 14H10V20.5H5ZM14 14H19V20.5H14Z"
    const val SHELF = "M5 5H8.6V18H5ZM8.6 7.5H12.2V18H8.6ZM14 6.4L17.2 5.5L20 17.3L16.8 18.2ZM3.5 20.8H20.5"
    const val LIST = "M4.5 6.5H5.5M4.5 12H5.5M4.5 17.5H5.5M9.5 6.5H19.5M9.5 12H19.5M9.5 17.5H16"
    const val FLAG = "M7 4H17V20L12 16.2L7 20Z"
    const val RETURN = "M9 6L4.5 10.5L9 15M4.5 10.5H15A4.5 4.5 0 0 1 15 19.5H11"
    const val PLAY = "M8 5.5L18.5 12L8 18.5Z"
    const val STOP = "M7 7H17V17H7Z"
    const val MOON = "M19.5 14.2A8 8 0 1 1 9.8 4.5A6.4 6.4 0 0 0 19.5 14.2Z"
    const val SUN = "M12 16A4 4 0 1 0 12 8A4 4 0 0 0 12 16M12 2.8V4.6M12 19.4V21.2M2.8 12H4.6M19.4 12H21.2M5.5 5.5L6.8 6.8M17.2 17.2L18.5 18.5M5.5 18.5L6.8 17.2M17.2 6.8L18.5 5.5"
    /** A low sun: warm light. */
    const val WARM = "M6.5 15A5.5 5.5 0 0 1 17.5 15M3 18.5H21M12 4.5V6.3M4.8 8L6 9.2M19.2 8L18 9.2"
    const val PAPER = "M6 3.8H18V20.2H6ZM9.2 8.5H14.8M9.2 12H14.8M9.2 15.5H12.5"
    const val BOOK = "M12 6.6C10 5.1 7.5 4.6 4.3 4.6V18C7.5 18 10 18.6 12 20.1C14 18.6 16.5 18 19.7 18V4.6C16.5 4.6 14 5.1 12 6.6ZM12 6.6V20"
    const val SCROLL = "M12 4V20M8 8L12 4L16 8M8 16L12 20L16 16"
    const val PICTURE = "M4 5.5H20V18.5H4ZM4.6 17.4L9.8 11.8L13.4 15.4L15.8 13L19.6 16.6M15.4 9.2V9.21"
    const val PEN = "M4.8 19.2L6 14.9L15.6 5.3A2.2 2.2 0 0 1 18.7 8.4L9.1 18Z"
    const val TRASH = "M5 7H19M9.5 7V4.5H14.5V7M7 7L8 19.8H16L17 7"
    const val ABOUT = "M12 20.5A8.5 8.5 0 1 0 12 3.5A8.5 8.5 0 0 0 12 20.5M12 11.2V16.2M12 7.8V7.81"
    const val FOLDER = "M4 6H9.8L11.8 8.4H20V18.6H4Z"
    const val SWAP = "M4 8.5H19M15.5 5L19 8.5L15.5 12M20 15.5H5M8.5 12L5 15.5L8.5 19"
    const val GOAL = "M12 20.5A8.5 8.5 0 1 0 12 3.5A8.5 8.5 0 0 0 12 20.5M12 16A4 4 0 1 0 12 8A4 4 0 0 0 12 16"
    /** A finger on the page. */
    const val TOUCH = "M9 12.5V6.8A1.8 1.8 0 0 1 12.6 6.8V11.5L17 12.4A2.4 2.4 0 0 1 18.8 15.2L17.8 20.2H10.6L6 14.6A1.7 1.7 0 0 1 8.4 12.2L9 12.8"
    const val COLOURS = "M12 3.8A8.2 8.2 0 1 0 12 20.2C13.8 20.2 14 18.7 13.3 17.6C12.5 16.3 13.4 15 14.8 15H16.8A3.5 3.5 0 0 0 20.2 11.4C19.9 7.1 16.4 3.8 12 3.8M8 12.3V12.31M9.6 8.2V8.21M14.2 7.7V7.71"
    /** The languages: the earth with its equator and one meridian. */
    const val GLOBE = "M12 20.5A8.5 8.5 0 1 0 12 3.5A8.5 8.5 0 0 0 12 20.5M3.5 12H20.5M12 3.5A3.9 8.5 0 0 1 12 20.5A3.9 8.5 0 0 1 12 3.5"
    const val COPY = "M9 9H19.5V19.5H9ZM15 9V4.5H4.5V15H9"
}

private val parsed = HashMap<String, Path>()
private fun pathOf(d: String): Path = parsed.getOrPut(d) { PathParser().parsePathString(d).toPath() }

/** A sign inside of a square with its middle at `at`. */
fun DrawScope.drawSign(d: String, colour: Color, at: Offset, size: Float, line: Float = 2f, filled: Boolean = false) {
    val scale = size / 24f
    withTransform({
        translate(at.x - size / 2, at.y - size / 2)
        scale(scale, scale, Offset.Zero)
    }) {
        if (filled) drawPath(pathOf(d), colour, style = Fill)
        drawPath(pathOf(d), colour, style = Stroke(line, cap = StrokeCap.Round, join = StrokeJoin.Round))
    }
}

/** A sign in a colour of the light. What it means has to be said by the button around it. */
@Composable
fun Sign(d: String, modifier: Modifier = Modifier, size: Dp = 22.dp, line: Float = 2f, filled: Boolean = false, colour: Night.() -> Color = { quiet }) {
    val look = LocalLook.current
    Spacer(modifier.size(size).drawBehind { drawSign(d, look.steps.colour(), Offset(this.size.width / 2, this.size.height / 2), this.size.width, line, filled) })
}

/** The sign of the program: a lamp in the middle, and a planet that went a part of its way round it. */
@Composable
fun OrbitSign(modifier: Modifier = Modifier, size: Dp = 26.dp) {
    val look = LocalLook.current
    Spacer(modifier.size(size).drawBehind {
        val c = look.now
        val r = this.size.width * 0.4f
        val line = this.size.width * 0.085f
        val corner = Offset(center.x - r, center.y - r)
        drawCircle(c.faint(0.75f), r, center, style = Stroke(line))
        if (!c.eink) drawArc(c.lamp, -90f, 130f, false, corner, Size(r * 2, r * 2), style = Stroke(line * 1.25f, cap = StrokeCap.Round))
        drawCircle(c.title, this.size.width * 0.13f, center)
    })
}
