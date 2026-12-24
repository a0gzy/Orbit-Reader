package dev.orbit.reader.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Names of real books in every place where a name stands: the system tears a word that is too wide, so none may be. */
class SkyNameTest {
    private val titles = listOf(
        "Мастер и Маргарита", "Преступление и наказание", "Братья Карамазовы", "Война и мир", "Анна Каренина", "Отцы и дети", "Мёртвые души", "Герой нашего времени", "Обыкновенная история", "Двенадцать стульев",
        "Поднятая целина", "Архипелаг ГУЛАГ", "Один день Ивана Денисовича", "Пикник на обочине", "Понедельник начинается в субботу", "Улитка на склоне", "Жук в муравейнике", "За миллиард лет до конца света",
        "Отель «У погибшего альпиниста»", "Сто лет одиночества", "Полковнику никто не пишет", "Хроника объявленной смерти", "Бесцветный Цкуру Тадзаки и годы его странствий", "Хоббит, или Туда и обратно", "Сильмариллион",
        "Гарри Поттер и философский камень", "Автостопом по галактике", "Ресторан «У конца Вселенной»", "На Западном фронте без перемен", "Время жить и время умирать", "Прощай, оружие!", "Праздник, который всегда с тобой",
        "Вино из одуванчиков", "451 градус по Фаренгейту", "Граф Монте-Кристо", "Собор Парижской Богоматери", "Двадцать тысяч льё под водой", "Приключения Шерлока Холмса", "Гордость и предубеждение", "Приключения Оливера Твиста",
        "Невыносимая лёгкость бытия", "Благоволительницы", "Девушка с татуировкой дракона", "Sapiens. Краткая история человечества", "Generation «П»", "Священная книга оборотня", "Петровы в гриппе и вокруг него",
        "The Hitchhiker’s Guide to the Galaxy", "Slaughterhouse-Five", "Футурологический конгресс", "Основание и Империя", "Академия на краю гибели", "Воспламеняющая взглядом", "Я", "Достопримечательности",
    )
    private val hyphen = "Электрофотополупроводниковая рапсодия"

    /** About as wide as the letters of Spectral are. */
    private fun width(text: String, size: Float): Float = size * text.sumOf { sign ->
        when (sign) {
            ' ', '\u00A0' -> 0.25
            '\u2060', '\u200B' -> 0.0
            in "мжшщюыфМЖШЩЮЫФДw" -> 0.78
            in "ил.,:!'’«»-Iilt" -> 0.4
            else -> if (sign.isUpperCase()) 0.66 else 0.52
        }
    }.toFloat()

    /** Rooms of names: in the sky, and beside a neighbour. */
    private val rooms: List<Pair<Float, List<Pair<Float, Int>>>> = buildList {
        for (letters in listOf(1f, 1.15f, 1.3f)) for ((w, h) in listOf(1280f to 752f, 1100f to 720f, 960f to 600f, 800f to 1232f, 411f to 905f, 360f to 640f, 905f to 411f, 740f to 360f)) {
            val frame = frameOf(w, h, Edges(top = 24f), letters)
            // Letters of the system are larger here, so everything has less room.
            add(frame.words.width / letters to generateSequence(60f) { it - 0.5f }.takeWhile { it >= 14f }.map { it to if (it > 40f) 1 else if (it > 24f) 2 else 4 }.toList())
            if (frame.scene == Scene.Wide) {
                val left = frame.placeOf(Under.After).right + 16f
                add((frame.width - frame.side - left) / letters to besideSizes(letters))
            }
        }
    }

    /** Without the signs nobody sees. */
    private fun seen(text: String) = text.replace("\u2060", "").replace("\u200B", "").replace('\u00A0', ' ')

    private fun linesOf(text: String, room: Float, size: Float): Int {
        var lines = 1
        var x = 0f
        for (clump in clumps(text.replace("\u200B", ""), whole = '\u2060' in text)) {
            val wide = width(clump.trimEnd(' '), size)
            assertTrue("«$clump» is torn at $size in $room", wide <= room)
            if (x > 0f && x + wide > room) {
                lines++
                x = 0f
            }
            x += width(clump, size)
        }
        return lines
    }

    @Test
    fun noWordIsTorn() {
        for ((room, sizes) in rooms) for (title in titles + hyphen) {
            val name = written(title, room, sizes, ::width)
            assertTrue("$title in $room", linesOf(name.text, room, name.size) <= name.lines || name.cut)
            if (!name.cut) assertEquals(title, seen(name.text))
            // Names of usual length stand there whole, and beside a neighbour not smaller than its number.
            // Only the longest words of the language may be cut there, in the smallest window with the largest letters.
            if (title.split(' ', '-').all { it.length <= 17 }) assertTrue("$title in $room: ${name.size}", !name.cut && name.size >= 10.5f)
        }
    }

    @Test
    fun smallWordsStayWithTheirNeighbour() {
        assertEquals("Гордость и\u00A0предубеждение", bound(" Гордость и предубеждение "))
        assertEquals("Хоббит, или Туда и\u00A0обратно", bound("Хоббит, или Туда и обратно"))
        assertEquals("Дозор\u00A0— это я", bound("Дозор — это я"))
        assertEquals(listOf("Граф ", "Монте-Кристо"), clumps("Граф Монте-Кристо", whole = true))
        assertEquals(listOf("Граф ", "Монте-", "Кристо"), clumps("Граф Монте-Кристо", whole = false))
        assertEquals(listOf("Том ", "10-11"), clumps("Том 10-11", whole = false))
    }

    /** A word with a hyphen stays whole as long as that does not make the name much smaller. */
    @Test
    fun aHyphenIsNotAPlaceToEndALine() {
        val sizes = generateSequence(70f) { it - 0.5f }.takeWhile { it >= 14f }.map { it to 2 }.toList()
        val count = written("Граф Монте-Кристо", 340f, sizes, ::width)
        assertEquals("Граф Монте-\u2060Кристо", count.text)
        val long = written("Научно-популярный сборник", 220f, sizes.map { it.first to 3 }, ::width)
        assertEquals("Научно-\u200Bпопулярный сборник", long.text)
        assertTrue(long.size > written("Научно+популярный сборник", 220f, sizes.map { it.first to 3 }, ::width).size)
    }

    @Test
    fun aMonsterIsCutAndNotTorn() {
        val name = written("Электрофотополупроводниковая рапсодия", 120f, listOf(16f to 2, 15f to 3), ::width)
        assertTrue(name.cut && "… рапсодия" in name.text && name.size == 15f)
        assertTrue(width(name.text.substringBefore(' '), 15f) <= 120f)
        // Too many words at the end of all sizes: that is for the dots of the system.
        val all = written(List(20) { "слово" }.joinToString(" "), 120f, listOf(16f to 2, 15f to 3), ::width)
        assertTrue(all.cut && all.size == 15f && all.text.length == 20 * 6 - 1)
    }

    @Test
    fun whereALineTearsAWord() {
        val text = "Граф Монте-Кристо’s"
        assertEquals(listOf(false, true, false, false, true, true), listOf(0, 2, 5, 11, 13, 17).map { tears(text, it) })
        assertFalse(tears(text, text.length))
    }
}
