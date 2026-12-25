package dev.orbit.reader.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test

class CheckedTest {
    @get:Rule val russian = RussianClock()

    @Test
    fun whatWasFoundIsToldWithItsTime() {
        assertEquals("Установлена последняя версия (12:40)", checkedTold(Checked.Latest(russian.at(12, 40))))
        assertEquals("Вышла версия 0.7.0 (12:40)", checkedTold(Checked.Newer("0.7.0", russian.at(12, 40))))
        assertEquals("Не удалось проверить: нет связи (12:41)", checkedTold(Checked.Failed("нет связи", russian.at(12, 41))))
    }

    @Test
    fun itComesBackAsItWasKept() {
        assertEquals("Latest|1766560800000", Checked.Latest(1766560800000).kept())
        assertEquals("Newer|1766560800000|0.7.1", Checked.Newer("0.7.1", 1766560800000).kept())
        val found = listOf(
            Checked.Latest(1766560800000), Checked.Newer("0.7.1", 1766560800000), Checked.Failed("Нет связи с GitHub", 1766560800000),
            // A failure may say anything, also with the sign that stands between the parts and with a second line.
            Checked.Failed("Нет связи с GitHub: a | b\nc|", 1766560800000),
        )
        for (one in found) assertEquals(one, Checked.read(one.kept()))
    }

    @Test
    fun whatNobodyCanReadWasNeverChecked() {
        val broken = listOf(
            null, "", "|", "Latest", "Latest|", "Latest|today", "Latest|0", "Latest|1766560800000|0.7.1", "Newer|1766560800000", "Newer|1766560800000|", "Failed|1766560800000|",
            "Coming|1766560800000|0.7.1", "0.7.1|1766560800000", "Установлена последняя версия (12:40)",
        )
        for (kept in broken) assertNull("$kept", Checked.read(kept))
    }
}
