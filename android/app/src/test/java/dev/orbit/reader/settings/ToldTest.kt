package dev.orbit.reader.settings

import dev.orbit.reader.data.Fetched
import dev.orbit.reader.data.ReaderTheme
import dev.orbit.reader.data.ThemeMode
import dev.orbit.reader.data.ToolButton
import dev.orbit.reader.data.TurnStyle
import dev.orbit.reader.look.LightChoice
import dev.orbit.reader.look.Theme
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ToldTest {
    private fun plain(text: String) = text.replace('\u00A0', ' ')

    @Test
    fun theLookIsToldInOneLine() {
        fun told(mode: ThemeMode, light: LightChoice, black: Boolean = false, eink: Boolean = false) = plain(lookTold(Theme(mode, light, black, eink)))
        assertEquals("Тёмная, свет книги", told(ThemeMode.Dark, LightChoice.Book))
        assertEquals("Тёмная, море, чёрный фон", told(ThemeMode.Dark, LightChoice.Sea, black = true))
        assertEquals("Как в системе, угли, чёрный фон", told(ThemeMode.System, LightChoice.Ember, black = true))
        // There is no black ground by day, and no colour on e-ink.
        assertEquals("Светлая, лес", told(ThemeMode.Light, LightChoice.Forest, black = true))
        assertEquals("E-ink, белым по чёрному", told(ThemeMode.Dark, LightChoice.Sea, eink = true))
        assertEquals("E-ink", told(ThemeMode.System, LightChoice.Sea, eink = true))
    }

    @Test
    fun theOtherPartsAreToldToo() {
        assertEquals("Spectral 19, поля обычные", plain(pageTold("Spectral", 19f, 1f)))
        assertEquals("С засечками 24, поля узкие", plain(pageTold("С засечками", 24.4f, 0.3f)))
        assertEquals("Узкий 13, поля широкие", plain(pageTold("Узкий", 13f, 2.5f)))
        assertEquals("Страницы, изгиб", controlTold(false, TurnStyle.Curl))
        assertEquals("Прокрутка", controlTold(true, TurnStyle.Curl))
        assertEquals("Страницы, растворение", controlTold(false, TurnStyle.Fade))
        assertEquals("В вашем темпе", plain(autoTold(true, 220)))
        assertEquals(listOf("221 слово в минуту", "222 слова в минуту", "220 слов в минуту"), listOf(221, 222, 220).map { plain(autoTold(false, it)) })
        assertEquals(listOf("Без цели", "30 мин в день", "1 ч в день", "1 ч 30 мин в день"), listOf(0, 30, 60, 90).map { plain(goalTold(it)) })
        assertEquals("Не подключён", cloudTold(false, true, true, "x"))
        assertEquals("Просит войти заново", cloudTold(true, true, true, "x"))
        assertEquals("Синхронизировано в 12:40", cloudTold(true, false, false, "Синхронизировано в 12:40"))
        assertEquals("Подключён", cloudTold(true, false, false, null))
        assertEquals("Есть версия 0.7.0", moveTold("0.7.0", false))
        assertEquals("Обновления проверяются сами" to "Обновления не проверяются", plain(moveTold(null, true)) to plain(moveTold(null, false)))
    }

    @Test
    fun aRoundThatFailedIsNoGoodOne() {
        assertTrue(!exchangeWrong(false, "Синхронизировано в 12:40") && !exchangeWrong(false, "Синхронизировано в 12:40, 21.12.2026") && !exchangeWrong(false, null))
        assertTrue(exchangeWrong(true, "Синхронизировано в 12:40"))
        // A quiet round, or one before the program was started, says so only in its status.
        for (status in listOf("Нет связи с Dropbox (12:40)", "Отправлено не всё (12:40), повторим позже, 21.12.2026", "Войдите в Dropbox заново")) assertTrue(status, exchangeWrong(false, status))
        assertEquals("12:40" to "Нет связи", journalLine("12:40 · Нет связи"))
        assertEquals("" to "без времени", journalLine("без времени"))
        // The sign of the percent never stands alone at the beginning of a line.
        assertEquals("9:12" to "Позиция отправлена: Маяк, 34\u00A0%", journalLine("9:12 · Позиция отправлена: Маяк, 34 %"))
    }

    @Test
    fun aNewerVersionIsNamedOnce() {
        assertEquals("Версия 0.6.0" to null, versionTold("0.6.0", null, null))
        assertEquals("Версия 0.6.0" to "Установлена последняя версия (12:40)", versionTold("0.6.0", null, "Установлена последняя версия (12:40)"))
        assertEquals("Есть версия 0.7.0" to "Сейчас установлена 0.6.0", versionTold("0.6.0", "0.7.0", "Доступна версия 0.7.0 (12:40)"))
        // Looked for once more, and the net was gone: that is worth more than the old number.
        assertEquals("Есть версия 0.7.0" to "Не удалось проверить: нет связи (12:41)", versionTold("0.6.0", "0.7.0", "Не удалось проверить: нет связи (12:41)"))
    }

    @Test
    fun itIsToldHowFarANewVersionIs() {
        fun told(file: Fetched) = versionTold("0.6.0", "0.7.0", "Доступна версия 0.7.0 (12:40)", file).let { plain(it.first) to plain(it.second!!) }
        assertEquals("Версия 0.7.0 скачивается" to "Связываемся с GitHub…", told(Fetched.Coming(0, 0)))
        assertEquals("Версия 0.7.0 скачивается" to "5,2 из 21,8 МБ", told(Fetched.Coming(5_200_000, 21_800_000)))
        assertEquals("Версия 0.7.0 скачана" to "Осталось её установить", told(Fetched.Ready(File("x.apk"))))
        assertEquals("Версия 0.7.0 не скачалась" to "Нет связи с GitHub", told(Fetched.Failed("Нет связи с GitHub")))
    }

    @Test
    fun itIsToldWhereTheLightComesFrom() {
        assertTrue("«Маяк»" in lightTold(LightChoice.Book, "Маяк", others = true) && "нажмите" in lightTold(LightChoice.Book, "Маяк", others = true))
        assertTrue("нажмите" !in lightTold(LightChoice.Book, "Маяк", others = false) && "«" !in lightTold(LightChoice.Book, null, others = true))
        assertTrue("«Маяк. Том\u00A05»" in lightTold(LightChoice.Book, "Маяк. Том 5", others = true))
        assertEquals(lightTold(LightChoice.Sea, "Маяк", true), lightTold(LightChoice.Ember, null, false))
        // On e-ink nobody speaks of light that shines.
        assertTrue(aboutTold(SettingsPart.Look, eink = true) != SettingsPart.Look.about)
        assertEquals(SettingsPart.Goal.about, aboutTold(SettingsPart.Goal, eink = true))
        assertTrue(SettingsPart.entries.all { it.about.length <= 52 && !it.about.endsWith(".") })
    }

    @Test
    fun numbersKeepTheirDigits() {
        assertEquals(listOf("1,45", "2,00", "0,10"), listOf(1.45f, 2f, 0.1f).map { decimalTold(it) })
        assertEquals("1,5", decimalTold(1.5f, 1))
        assertEquals(listOf("50 %", "0 %", "−35 %"), listOf(0.5f, 0f, -0.35f).map { plain(brightnessText(it)) })
        assertEquals("145 %", plain(percentTold(1.45f)))
    }

    @Test
    fun everyPaperStandsInItsRowOnce() {
        val shown = LIGHT_PAPERS + DARK_PAPERS + ReaderTheme.App + ReaderTheme.Custom
        assertEquals(ReaderTheme.entries.toSet(), shown.toSet())
        assertEquals(ReaderTheme.entries.size, shown.size)
        assertTrue(LIGHT_PAPERS.none { it.dark } && DARK_PAPERS.all { it.dark })
        // One word each, short enough for a fifth of a narrow phone.
        assertTrue(shown.all { paperTold(it).length <= 7 && ' ' !in paperTold(it) })
        assertEquals(shown.size, shown.map { paperTold(it) }.distinct().size)
        assertEquals("Книга" to "Свет", paperTold(ReaderTheme.App) to paperTold(ReaderTheme.App, book = false))
    }

    @Test
    fun wordsToChooseComeCloserWhereThereIsLittleRoom() {
        // Three words of 200 dp in all with two signs.
        assertEquals(true to 14, pickRoom(200f, 50f, 3, 400f))
        assertEquals(true to 11, pickRoom(200f, 50f, 3, 320f))
        assertEquals(false to 12, pickRoom(200f, 50f, 3, 300f))
        assertEquals(false to 8, pickRoom(200f, 50f, 3, 250f))
        // No room at all: on two lines they have their air again.
        assertEquals(false to 12, pickRoom(200f, 50f, 3, 180f))
        for (most in 180..420) pickRoom(200f, 50f, 3, most.toFloat()).let { (signs, air) ->
            assertTrue(most < 248 || 200f + (if (signs) 50f else 0f) + air * 6 <= most)
        }
    }

    @Test
    fun everyButtonUnderThePageHasASignAndAWordOfItsOwn() {
        val signs = ToolButton.entries.map(::signOf)
        assertEquals(signs.size, signs.distinct().size)
        assertEquals(ToolButton.entries.size, ToolButton.entries.map(::shortOf).distinct().size)
        assertTrue(ToolButton.entries.all { shortOf(it).length <= 10 })
        // The light of the program is called "Вид": no button may be called so, too.
        assertTrue(ToolButton.entries.none { nameOf(it) == SettingsPart.Look.label || shortOf(it) == SettingsPart.Look.label })
        assertEquals(ToolButton.entries.size, ToolButton.entries.map(::nameOf).distinct().size)
        assertEquals(SettingsPart.entries.size, SettingsPart.entries.map { it.sign }.distinct().size)
    }

    @Test
    fun aSliderGoesFromStepToStep() {
        val lines = Steps(1.1f, 2.2f, 0.05f, usual = 1.45f)
        assertEquals(1.1f, lines.at(0f), 0f)
        assertEquals(2.2f, lines.at(1f), 0f)
        assertEquals(1.45f, lines.at(lines.share(1.45f) + 0.01f), 0f)
        assertEquals(1.5f, lines.next(1.45f, up = true), 0f)
        assertEquals(1.4f, lines.next(1.45f, up = false), 0f)
        // A value of an older version may stand between two steps: the button goes to the nearest one on its side.
        assertEquals(1.5f, lines.next(1.47f, up = true), 0f)
        assertEquals(1.45f, lines.next(1.47f, up = false), 0f)
        assertEquals(2.2f, lines.next(2.2f, up = true), 0f)
        assertEquals(1.1f, lines.next(1.1f, up = false), 0f)
        for (at in 0..1000) {
            val value = lines.at(at / 1000f)
            assertTrue("$value is on no step", kotlin.math.abs(value / 0.05f - Math.round(value / 0.05f)) < 0.001f)
        }
        val light = Steps(-0.6f, 1f, 0.05f)
        assertEquals(0f, light.at(light.share(0f)), 0f)
        assertEquals(-0.05f, light.next(0f, up = false), 0f)
        // Ten steps up and ten down lead back, whatever floats do.
        var value = 1f
        val margins = Steps(0.3f, 2.5f, 0.05f, usual = 1f)
        repeat(10) { value = margins.next(value, true) }
        assertEquals(1.5f, value, 0f)
        repeat(10) { value = margins.next(value, false) }
        assertEquals(1f, value, 0f)
    }
}
