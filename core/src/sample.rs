//! An invented library with a year of reading: for the button "show me an
//! example" where nothing is counted yet, and for the prototypes of the desktop
//! app. Nothing of it is ever stored or sent.
//!
//! The diary is written backwards, from today into the past: so the book read
//! now is in the last days, the days in a row end today, and the reading goes
//! back just as far as the words of the books need.
use crate::history::{date_of, day_number, tenths, weekday, History, Hour};

#[derive(Clone, Debug)]
pub struct Chapter {
    /// Without its number, which is its place in the book.
    pub title: String,
    pub words: usize,
    /// Bookmarks in it.
    pub marks: usize,
}

#[derive(Clone, Debug)]
pub struct Book {
    pub id: &'static str,
    pub title: &'static str,
    pub author: &'static str,
    /// Empty for a book that belongs to no series, like its number.
    pub series: &'static str,
    pub number: &'static str,
    /// Name of the drawn cover, without folder and extension.
    pub cover: &'static str,
    /// Share of the book that is read, from 0 to 1 like `Progress::percent`.
    pub percent: f32,
    pub chapters: Vec<Chapter>,
}

impl Book {
    pub fn words(&self) -> usize {
        self.chapters.iter().map(|chapter| chapter.words).sum()
    }

    /// Words before the place of the reader.
    pub fn words_read(&self) -> usize {
        words_read(self.words(), self.percent)
    }

    /// The chapter the reader is in, and the share of it that is read.
    pub fn place(&self) -> (usize, f32) {
        let mut before = self.words_read();
        for (index, chapter) in self.chapters.iter().enumerate() {
            // The end of a chapter is the beginning of the next one, if there is one.
            if before < chapter.words || index + 1 == self.chapters.len() {
                return (index, (before as f32 / chapter.words.max(1) as f32).min(1.));
            }
            before -= chapter.words;
        }
        (0, 0.)
    }

    pub fn plan(&self) -> Plan<'_> {
        Plan { id: self.id, words: self.words(), percent: self.percent }
    }
}

/// What the shelf below says about a book; `chapters` are the titles, one after
/// another with a bar between them.
struct Outline {
    id: &'static str,
    title: &'static str,
    author: &'static str,
    series: &'static str,
    number: &'static str,
    percent: f32,
    words: usize,
    /// Numbers of the chapters with a bookmark.
    marks: &'static [usize],
    chapters: &'static str,
}

const SHELF: [Outline; 9] = [
    Outline {
        id: "chas",
        title: "Часовщик",
        author: "Глеб Тихонов",
        series: "",
        number: "",
        percent: 1.,
        words: 244_000,
        marks: &[7, 24, 35],
        chapters: "Лавка на Песочной|Третий ключ|Маятник|Заказ без имени|Пружина|Человек в сером пальто|Восемь минут|\
            Башня ратуши|Чужой инструмент|Ученик|Кукушка молчит|Письмо из Берна|Запасное колесо|Без четверти пять|\
            Старый долг|Масло и пыль|Стрелки назад|Воскресная ярмарка|Дом напротив|Двойное дно|Опись имущества|\
            Медный футляр|Ночной бой|Лупа|Ошибка мастера|Два циферблата|Тихий ход|Гирьки|Слепой настройщик|\
            Завод до утра|Остановка|Имя на крышке|Хромой посетитель|Сорок камней|Чертёж на обоях|Пожар на складе|\
            Секундная стрелка|Сестра|Точное время|Пустая витрина|Последняя деталь|Ключ возвращается|Полдень",
    },
    Outline {
        id: "pis",
        title: "Письма с орбиты",
        author: "Нина Волкова",
        series: "Дальняя связь",
        number: "1",
        percent: 1.,
        words: 298_000,
        marks: &[3, 20, 21, 40, 51],
        chapters: "Стыковка|Окно на восток|Сто шестой виток|Запах озона|Земля за стеклом|Ночная смена|Почта по средам|\
            Сеанс связи|Тишина в эфире|Левый борт|Хлеб в тюбике|Фотография на панели|Голос диспетчера|\
            Тринадцатый модуль|Вода по расписанию|Север слева|Помехи|Запасной скафандр|Выход|Сорок минут света|\
            Письмо без ответа|Утечка|Три гайки|Дежурный по станции|Чужой позывной|Антенна|Снег над Уралом|\
            День рождения|Красная лампа|Журнал поломок|Невесомость|Гости на борту|Смена экипажа|\
            Двадцать седьмой день|Лук на подоконнике|Точка встречи|Ошибка в расчётах|Лишний груз|Солнечный ветер|\
            Разговор с дочерью|Тёмный отсек|Пыльная буря|Аварийный запас|Короткая ночь|Второе письмо|Карта облаков|\
            Незнакомый голос|Обратный отсчёт|Последний виток|Спуск|Степь|Тяжесть|Почтовый ящик|Ответ",
    },
    Outline {
        id: "sad",
        title: "Сад на крыше",
        author: "Вера Ланская",
        series: "",
        number: "",
        percent: 1.,
        words: 280_000,
        marks: &[11, 26],
        chapters: "Ключ от чердака|Первый мешок земли|Соседка снизу|Рассада|Лестница без лампочки|Помидоры|Жалоба|\
            Дождевая бочка|Кот по имени Дворник|Вид на трубы|Семена из конверта|Тётя Зоя|Ветер с реки|Горшки|\
            Собрание жильцов|Лейка|Яблоня в ведре|Голуби|Снег в июне|Черновик заявления|Чужая скамейка|Мята|Гроза|\
            Новый управдом|Пчёлы|Ужин на крыше|Фонарь|Дверь без ручки|Долгое лето|Подвязка|Старые письма|Астры|\
            Комиссия|Ночь без света|Укроп и звёзды|Сорняки|Лифт|Шаги наверху|Первые заморозки|Урожай|Банки на окне|\
            Опись растений|Кирпич|Переезд|Пустые ящики|Зимовка|Снегопад|Луковицы|Весна на шестом этаже|Снова дождь",
    },
    Outline {
        id: "kom",
        title: "Бумажный компас",
        author: "Олег Рябинин",
        series: "",
        number: "",
        percent: 1.,
        words: 160_000,
        marks: &[16],
        chapters: "Карта из тетради|Север на глаз|Лодка без весла|Привал|Следы у ручья|Сгиб|Чужой костёр|Брод|Тайник|\
            Ошибка на два пальца|Просека|Вторые сутки дождя|Старая вышка|Совет лесника|Полосатый столб|Компас врёт|\
            Гать|Письмо в бутылке|Медвежий угол|Короткий путь|Обрыв|Подвесной мост|Соль и спички|Голоса за рекой|\
            Сухая тропа|Потерянный день|Последний лист|Огни посёлка|Дорога домой",
    },
    Outline {
        id: "tram",
        title: "Последний трамвай",
        author: "Илья Седов",
        series: "",
        number: "",
        percent: 1.,
        words: 299_000,
        marks: &[4, 15, 34, 54],
        chapters: "Депо|Нулевой рейс|Вагон сорок семь|Кондуктор|Пассажир без билета|Снег на рельсах|Звонок|\
            Забытый зонт|Улица Мельничная|Стрелка|Ночной диспетчер|Перегон|Тёплое стекло|Кольцо|\
            Двое на задней площадке|Расписание|Искра|Старый маршрут|Контролёр|Мост закрыт|Билет на обмен|Гололёд|\
            Чужая остановка|Песочница|Сосед по сиденью|Обрыв провода|Пешком|Аптека на углу|Вагоновожатая|\
            Без четверти час|Второй вагон|Проводы|Чемодан|Разговор через стекло|Тупик|Ремонтная бригада|\
            Тридцать лет на линии|Метель|Фотография у кабины|Красный свет|Запасной путь|Незнакомый район|Город спит|\
            Счастливый билет|Повестка|Разобранные рельсы|Площадь Труда|Молчаливый пассажир|Угол Садовой|Проездной|\
            Дождь в фонарях|Вагон идёт в парк|Последний поворот|Конечная|Рассвет в депо|Первый трамвай",
    },
    Outline {
        id: "toch",
        title: "Точка тишины",
        author: "Нина Волкова",
        series: "Дальняя связь",
        number: "2",
        percent: 0.48,
        words: 281_000,
        marks: &[5, 14, 22],
        chapters: "После помех|Пустой канал|Новый связист|Частота|Шесть секунд|Протокол|Голос из шума|Вахта|\
            Тёмная сторона|Запись номер девять|Второй сигнал|Наушники|Эхо|Не отвечать|Карантин|Словарь|Кто говорит|\
            Дрейф|Решётка антенн|Ночь без звёзд|Сбой|Линия горизонта|Стук|Перевод|Молчать до утра|Ответ|\
            Обратная волна|Спор|Старая плёнка|Белый шум|Затмение|Две минуты|Проверка связи|Чужая пауза|Кабель|\
            Холодный отсек|Совещание|Тень станции|Расшифровка|Двойник|Письмо командира|Короткое замыкание|\
            Третья вахта|Закрытый люк|Помощь не нужна|Сигнал с Земли|Последняя частота|Позывной|Отбой|\
            Встречный курс|Имя|Свет в иллюминаторе|Тишина|Земля на связи",
    },
    // Many short chapters, as in books that came out piece by piece: a star for each,
    // in the order in which the seasons bring them, and the house at the lake between.
    Outline {
        id: "zve",
        title: "Тысяча звёзд над озером",
        author: "Марта Линд",
        series: "",
        number: "",
        percent: 0.71,
        words: 295_000,
        marks: &[12, 47, 58, 90, 133, 160],
        chapters: "Дом у воды|Вега|Денеб|Альтаир|Мостки|Шелиак|Сулафат|Аладфар|Лодочный сарай|Садр|Альбирео|Джиена|Рух|\
            Черника|Таразед|Альшаин|Окаб|Старая обсерватория|Суалокин|Ротанев|Кофе на веранде|Рас-Альгети|\
            Корнефорос|Марсик|Куям|Масим|Дождь по крыше|Рас-Альхаг|Сабик|Йед|Кебальрай|Гость с того берега|Унук|\
            Алья|Рыжая собака|Антарес|Акраб|Джубба|Альният|Ключ под камнем|Нунки|Аскелла|Сети|Тубан|Этамин|\
            Растабан|Фонарь на лодке|Альдиб|Эдасич|Грумиум|Кума|Арракис|Август|Даби|Нашира|Альгеди|\
            Падающая звезда|Альдерамин|Альфирк|Эрраи|Гранатовая|Туман|Садальмелик|Садальсууд|Скат|Садахбия|\
            Альбали|Письма Юхана|Маркаб|Шеат|Альгениб|Эниф|Остров|Хомам|Матар|Бихам|Садальбари|Сальм|Китальфа|\
            Чужое имя|Альферац|Мирах|Аламак|Адхиль|Титавин|Лебеди|Шедар|Каф|Нави|Рукбах|Сегин|Ахирд|Перелёт|\
            Фомальгаут|Альриша|Альферг|Разговор в темноте|Дифда|Менкар|Мира|Батен|Каффальджидма|\
            Сорок восьмая тетрадь|Хамаль|Шератан|Месартим|Ботейн|Первый иней|Мирфак|Алголь|Атик|Менкиб|Мисам|Печь|\
            Карта неба|Альциона|Электра|Майя|Меропа|Тайгета|Келено|Плейона|Атлас|Первый лёд|Альдебаран|Аин|Эльнат|\
            Молчание Агнес|Капелла|Менкалинан|Альмааз|Хассалех|Снегопад|Бетельгейзе|Ригель|Беллатрикс|Следы на льду|\
            Минтака|Альнилам|Альнитак|Саиф|Меисса|Табит|Рождество|Кастор|Поллукс|Альхена|Короткий день|Васат|\
            Мебсута|Теят|Пропус|Мекбуда|Прорубь|Сириус|Мирцам|Адара|Везен|Алудра|Фуруд|Телеграмма|Процион|Гомейза|\
            Дорога через лес|Арнеб|Нихал|Курса|Заурак|Рана|Азха|Кейд|Тётя Агнес|Акубенс|Тарф|Тегмин|Альфард|\
            Альсциаукат|Тихая комната|Регул|Денебола|Альгиеба|Зосма|Оттепель|Расалас|Шертан|Субра|Альтерф|Алькес|\
            Половодье|Краз|Альгораб|Минкар|Спика|Поррима|Открытое окно|Виндемиатрикс|Завийява|Заниах|Хезе|Сирма|\
            Вода прибывает|Зубен Эльгенуби|Зубен Эльшемали|Арктур|Ицар|Муфрид|Возвращение гостя|Неккар|Сегинус|\
            Алькалуроп|Мерга|Гемма|Нусакан|Лодка на воде|Сердце Карла|Чара|Дубхе|Мерак|Фекда|Мегрец|Белая ночь|\
            Алиот|Мицар|Алькор|Бенетнаш|Талита|Алула|Мускида|Таня|Рассвет|Кохаб|Феркад|Полярная|Тысяча первая",
    },
    Outline {
        id: "mayak",
        title: "Северный маяк",
        author: "Лев Островский",
        series: "Хроники побережья",
        number: "1",
        percent: 0.34,
        words: 150_000,
        marks: &[3, 7, 10, 12],
        chapters: "Смотритель|Катер по вторникам|Медные перила|Чужой почерк|Соль на стекле|Отлив|Керосин и хлеб|\
            Ключ от башни|Ветер с залива|Письмо без марки|Журнал погоды|Сто двенадцать ступеней|Жестяная коробка|\
            Последний паром|Лёд у причала|Чужая лампа|Весть с материка|Туман на трое суток|Штормовое предупреждение|\
            Следы на снегу|Номер сорок семь|Старый бакен|Тонина тетрадь|Лампа не гаснет|Короткие дни|Ледоход|\
            Лодка с материка|Первые чайки|Шиповник|Вторая пластина|Карта отца|Открытая вода|\
            Сто тринадцатая ступень|Северный свет",
    },
    Outline {
        id: "sol",
        title: "Соляной тракт",
        author: "Лев Островский",
        series: "Хроники побережья",
        number: "2",
        percent: 0.,
        words: 257_000,
        marks: &[],
        chapters: "Обоз|Белая пыль|Постоялый двор|Мера соли|Возчик Прохор|Застава|Дорога вдоль моря|Пустой колодец|\
            Старый договор|Жара|Погонщики|Весы|Чужая подвода|Ночёвка в степи|Мёртвое озеро|Три мешка|Проводник|\
            Волчья балка|Суховей|Торг|Долговая книга|Печать|Переправа|Соляные столбы|Побег|Горькая вода|Развилка|\
            Последняя верста|Сторож солеварни|Пожар|Следы колёс|Мост у мельницы|Базарный день|Налог|Брат|\
            Гроза над трактом|Рассол|Сделка|Возвращение Прохора|Каменный крест|Порт|Белый парус|Щепоть|\
            Дым на горизонте|Чужие поля|Ночной обоз|Расписка|Дом у дороги|Огонь на мысу",
    },
];

/// The chapters of the book the sketches of the desktop app show, so that they
/// agree: 34 % lie in the twelfth one.
const LIGHTHOUSE: [usize; 34] = [
    3900, 4700, 4200, 5100, 3600, 5300, 4400, 4900, 4070, 3800, 5300, 5600, 4515, 3440, 5160, 4085, 5015, 3900, 4600, 3500,
    5200, 4300, 4700, 3300, 5400, 4000, 4800, 3700, 4500, 5100, 3900, 4400, 3615, 4000,
];

/// The invented books, in the order they were read.
pub fn library() -> Vec<Book> {
    SHELF
        .iter()
        .map(|book| {
            let titles: Vec<&str> = book.chapters.split('|').collect();
            let words = if book.id == "mayak" { LIGHTHOUSE.to_vec() } else { lengths(book, titles.len()) };
            let chapters = titles
                .into_iter()
                .zip(words)
                .enumerate()
                .map(|(index, (title, words))| Chapter {
                    title: title.to_owned(),
                    words,
                    marks: book.marks.iter().filter(|number| **number == index + 1).count(),
                })
                .collect();
            Book {
                id: book.id,
                title: book.title,
                author: book.author,
                series: book.series,
                number: book.number,
                cover: book.id,
                percent: book.percent,
                chapters,
            }
        })
        .collect()
}

/// Uneven chapters that together have the words of the book.
fn lengths(book: &Outline, count: usize) -> Vec<usize> {
    let mut dice = Dice::new(hash(book.id.bytes()), 0, 0);
    let ends: Vec<f64> = (0..count)
        .scan(0., |end, _| {
            *end += if dice.chance(0.08) { dice.between(0.45, 0.6) } else { dice.between(0.72, 1.12) };
            Some(*end)
        })
        .collect();
    let whole = ends.last().copied().unwrap_or(1.);
    let mut before = 0;
    ends.into_iter()
        .map(|end| {
            let end = (end / whole * book.words as f64).round() as usize;
            end - std::mem::replace(&mut before, end)
        })
        .collect()
}

fn words_read(words: usize, percent: f32) -> usize {
    // A share that is no number reads nothing; the cast makes it zero.
    (words as f64 * f64::from(percent.clamp(0., 1.))).round() as usize
}

// ------------------------------------------------------------------- dice

/// The answers to one question about one day. Not from a crate: the example has
/// to be the same on every device and after every update.
struct Dice(u64);

impl Dice {
    fn new(seed: u64, day: i64, question: u64) -> Self {
        let mut dice = Self(seed ^ (day as u64).wrapping_shl(8) ^ question);
        // Seeds that differ by one must not give the same numbers, only shifted.
        dice.0 = dice.draw();
        dice
    }

    /// Splitmix64.
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// From 0 up to 1.
    fn roll(&mut self) -> f64 {
        (self.draw() >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.roll()
    }

    fn chance(&mut self, share: f64) -> bool {
        self.roll() < share
    }

    /// One of a list, None when it is empty.
    fn one_of<T: Copy>(&mut self, list: &[T]) -> Option<T> {
        list.get((self.roll() * list.len() as f64) as usize).copied()
    }

    fn days(&mut self, least: i32, most: i32) -> i32 {
        least + (self.roll() * f64::from(most - least + 1)) as i32
    }
}

/// FNV-1a.
fn hash(bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// What is asked about a day, so that one answer does not depend on another.
const CALENDAR: u64 = 1;
const MOOD: u64 = 2;
const AMOUNT: u64 = 3;
const SITTINGS: u64 = 4;
const SPEED: u64 = 5;
const OVERLAP: u64 = 6;

// --------------------------------------------------------------- calendar

/// Days the reading goes back at most, today included.
const REACH: i32 = 340;
/// Minutes of a day with reading, on average.
const USUAL_MINUTES: f64 = 36.;
/// Days with reading among all days.
const READ_DAYS: f64 = 0.75;
/// The minutes of a day with reading, except the one with the most.
const SHORT_DAY: f64 = 5.;
const LONG_DAY: f64 = 155.;

/// Weekends, and the first week of the year, which is free as well.
fn free_day(day: i32) -> bool {
    weekday(day) >= 5 || date_of(day) % 10_000 <= 108
}

/// Some weeks have more reading than others, without jumps between them.
fn mood(seed: u64, day: i32) -> f64 {
    let week = i64::from((day - weekday(day)) / 7);
    let roll = |week: i64| Dice::new(seed, week, MOOD).roll();
    0.76 + 0.48 * (roll(week - 1) + 2. * roll(week) + roll(week + 1)) / 4.
}

/// Which days have reading, by days back from today. The reading is expected to
/// go back `span` days; none of the `row` days before today is without it.
fn read_days(seed: u64, today: i32, span: i32, row: i32) -> Vec<bool> {
    let mut dice = Dice::new(seed, 0, CALENDAR);
    // What must not be left to chance comes first: the present row, a quiet week in
    // summer and the longest row; a row lies between two days without reading.
    let mut fixed: Vec<Option<bool>> = vec![None; REACH as usize];
    let fix = |fixed: &mut [Option<bool>], from: i32, length: i32, read: bool| {
        fixed[from as usize..(from + length) as usize].fill(Some(read));
    };
    let is_open = |fixed: &[Option<bool>], from: i32, length: i32| {
        from > row + 1 && from + length < span && fixed[from as usize..(from + length) as usize].iter().all(Option::is_none)
    };
    fix(&mut fixed, 0, row + 1, true);
    fix(&mut fixed, row + 1, 1, false);
    let year = date_of(today) / 10_000;
    for summer in [year, year - 1].map(|year| day_number(year * 10_000 + 708).map_or(0, |first| today - first)) {
        let length = dice.days(7, 9);
        let places: Vec<i32> = (summer - 48..summer - length).filter(|&from| is_open(&fixed, from, length)).collect();
        if let Some(from) = dice.one_of(&places) {
            fix(&mut fixed, from, length, false);
        }
    }
    if span >= 90 {
        let most = dice.days(25, 40).min(span * 35 / 100);
        // Shorter ones where the quiet week leaves no room for more.
        let found = (25..=most).rev().find_map(|length| {
            let places: Vec<i32> = (row + 4..span - length - 4).filter(|&from| is_open(&fixed, from - 1, length + 2)).collect();
            dice.one_of(&places).map(|from| (from, length))
        });
        if let Some((from, length)) = found {
            fix(&mut fixed, from - 1, length + 2, false);
            fix(&mut fixed, from, length, true);
        }
    }

    // The other days without reading are spread over the weeks.
    let expected = &fixed[..span as usize];
    let resting = expected.iter().filter(|day| **day == Some(false)).count() as f64;
    let open = expected.iter().filter(|day| day.is_none()).count().max(1) as f64;
    let share = ((f64::from(span) * (1. - READ_DAYS) - resting) / open).clamp(0.05, 0.45);
    let mut read: Vec<bool> = fixed.iter().map(|day| *day != Some(false)).collect();
    let (mut owed, mut back) = (0., 0);
    while back < REACH {
        let monday = (back + weekday(today - back)).min(REACH - 1);
        let mut days: Vec<i32> = (back..=monday).filter(|&day| fixed[day as usize].is_none()).collect();
        owed += share * days.len() as f64;
        let count = (owed + dice.between(-0.7, 0.7)).round().max(0.);
        owed -= count;
        for _ in 0..count as usize {
            // Friday evenings belong to friends, Sundays to books.
            let weight = |&day: &i32| [1., 1., 1.1, 1., 1.8, 0.8, 0.5][weekday(today - day) as usize];
            let mut at = dice.between(0., days.iter().map(weight).sum());
            let chosen = days.iter().position(|day| {
                at -= weight(day);
                at < 0.
            });
            let Some(chosen) = chosen else { break };
            read[days.remove(chosen) as usize] = false;
        }
        back = monday + 1;
    }
    // Weeks without a pause must not add up to a row like the longest one.
    let mut run = 0;
    for (day, fixed) in read.iter_mut().zip(&fixed) {
        run = if *day { run + 1 } else { 0 };
        if run > 20 && fixed.is_none() {
            (*day, run) = (false, 0);
        }
    }
    read
}

/// Minutes of reading by days back from today, 0 where nothing is read; in about
/// the expected time they add up to the minutes needed.
fn minutes_by_day(seed: u64, today: i32, need: f64) -> Vec<f64> {
    let mut dice = Dice::new(seed, 1, CALENDAR);
    // With little to read the row is shorter, not every day of it nearly empty.
    let row = dice.days(9, 13).min((need / 12.).ceil() as i32);
    let span = ((need / USUAL_MINUTES / READ_DAYS).ceil() as i32).clamp(row + 1, REACH - 6);
    let read = read_days(seed, today, span, row);
    let mut minutes: Vec<f64> = (today - REACH + 1..=today)
        .rev()
        .zip(read)
        .map(|(day, read)| {
            let mut dice = Dice::new(seed, i64::from(day), AMOUNT);
            let (usual, least) = if free_day(day) {
                // Now and then a rainy day off.
                (if dice.chance(0.18) { 97. } else { 57. }, 0.3)
            } else if weekday(day) == 4 {
                (31., 0.4)
            } else {
                (40., 0.4)
            };
            let some = least + (1. - least) * (dice.roll() + dice.roll());
            if read { usual * some * mood(seed, day) } else { 0. }
        })
        .collect();
    // Two days are known: today, and one of about three hours.
    let now = if free_day(today) { dice.between(80., 100.) } else { dice.between(48., 62.) };
    minutes[0] = now.min(need * 0.12).max(SHORT_DAY);
    let days_off: Vec<usize> = (row as usize + 1..span as usize * 9 / 10)
        .filter(|&back| minutes[back] > 0. && free_day(today - back as i32))
        .collect();
    let most = dice.between(168., 186.).min(need * 0.15);
    let best = dice.one_of(&days_off);
    let known = |back: usize| back == 0 || Some(back) == best;
    let others: f64 = (0..span as usize).filter(|&back| !known(back)).map(|back| minutes[back]).sum();
    let left = need - minutes[0] - best.map_or(0., |_| most);
    for (back, day) in minutes.iter_mut().enumerate() {
        if *day > 0. && !known(back) {
            *day = (*day * left / others.max(1.)).clamp(SHORT_DAY, LONG_DAY);
        }
    }
    if let Some(best) = best {
        minutes[best] = most.max(SHORT_DAY);
    }
    minutes
}

// --------------------------------------------------------------- sittings

const PHONE: usize = 0;
const TABLET: usize = 1;
const COMPUTER: usize = 2;

/// Reading in one go on one device, in minutes since the midnight its day began
/// with; an evening may last beyond the next one.
struct Sitting {
    from: f64,
    to: f64,
    device: usize,
    /// How much of the time counts: a reader looks up now and then.
    counted: f64,
}

/// The time of day in minutes.
fn clock(hour: i32, minute: i32) -> f64 {
    f64::from(hour * 60 + minute)
}

/// The full hour when it is near: a minute or two in another hour would only be a
/// crumb in the charts.
fn whole_hour(minute: f64) -> f64 {
    let over = (minute + 5.).rem_euclid(60.);
    if over < 10. { minute + 5. - over } else { minute }
}

/// Divides the reading of a day into sittings, in the order of the clock. `late`:
/// the evening may go on after midnight.
fn sittings(dice: &mut Dice, minutes: f64, free: bool, today: bool, late: bool) -> Vec<Sitting> {
    let mut found: Vec<Sitting> = Vec::new();
    let mut sit = |dice: &mut Dice, from: f64, minutes: f64, last: f64, device: usize| {
        let counted = dice.between(0.88, 0.95);
        let length = minutes / counted;
        let after = found.last().map_or(0., |sitting| sitting.to + 5.);
        let from = whole_hour(from.min(last - length)).max(after);
        let to = whole_hour(from + length);
        found.push(Sitting { from: whole_hour(to - length).max(after), to, device, counted });
    };
    let mut rest = minutes;

    // The way to work with the phone, or a slow morning in bed.
    if rest > 0. && (today || dice.chance(if free { 0.28 } else { 0.38 })) {
        let some = dice.between(9., 21.) * if free { 1.7 } else { 1. };
        let some = if rest < 18. && !today { rest } else { some.min(rest * 0.5) };
        let from = if free { dice.between(clock(9, 5), clock(10, 30)) } else { dice.between(clock(7, 6), clock(8, 15)) };
        let device = if free && dice.chance(0.6) { TABLET } else { PHONE };
        sit(dice, from, some, clock(12, 0), device);
        rest -= some;
    }
    // Lunch with the phone.
    if !free && rest > 24. && dice.chance(0.13) {
        let some = dice.between(8., 18.);
        let from = dice.between(clock(12, 35), clock(13, 25));
        sit(dice, from, some, clock(14, 30), PHONE);
        rest -= some;
    }
    // The afternoon of a day off.
    if free && rest > 30. && (today || dice.chance(0.74)) {
        let some = rest * dice.between(0.38, 0.62);
        let from = dice.between(clock(13, 45), clock(16, 20));
        let device = if dice.chance(0.88) { TABLET } else { PHONE };
        sit(dice, from, some, clock(19, 0), device);
        rest -= some;
    }
    // The evening: at the desk, later in bed, or both.
    let (both, desk) = (today || (rest > 32. && dice.chance(0.4)), dice.chance(0.5));
    if rest > 0. && (both || desk) {
        let some = if both { rest * dice.between(0.4, 0.6) } else { rest };
        // Early enough for the rest of a long evening.
        let latest = if both { clock(20, 45).min(clock(23, 40) - rest / 0.88) } else { clock(21, 50) };
        // Today ends early enough to be seen in the evening.
        let from = if today { clock(19, 52) } else { dice.between(clock(19, 40), latest) };
        sit(dice, from, some, clock(23, 0), if free { TABLET } else { COMPUTER });
        rest -= some;
    }
    if rest > 0. {
        let night = late && rest > 26. && dice.chance(0.12);
        let end = if night {
            clock(24, 0) + (rest * dice.between(0.3, 0.6)).min(50.)
        } else {
            dice.between(clock(21, 55), clock(23, 50))
        };
        let from = if today { clock(21, 3) } else { end - rest / 0.92 };
        let device = if dice.chance(0.64) { TABLET } else { PHONE };
        sit(dice, from, rest, if night { clock(25, 0) } else { clock(23, 58) }, device);
    }
    found
}

// ------------------------------------------------------------------ books

/// A book that is to be read: in the order of reading, the one read now last.
pub struct Plan<'a> {
    pub id: &'a str,
    pub words: usize,
    /// From 0 to 1.
    pub percent: f32,
}

/// The part of a book that has to be found in the diary.
struct Task {
    words: usize,
    seconds: f64,
    /// Seconds that have no hour yet.
    left: f64,
    finished: bool,
    /// How much of this book is read before the last page of the one before it.
    overlap: f64,
    /// Hour, device and seconds, the latest first.
    read: Vec<(Hour, usize, f64)>,
}

/// Each book has its own speed, always the same, and neighbours are not alike.
fn words_per_minute(books: u64, place: usize) -> f64 {
    210. + 40. * (Dice::new(books, 0, SPEED).roll() + place as f64 * 0.618).fract()
}

fn tasks(plans: &[&Plan], books: u64, seed: u64) -> Vec<Task> {
    // An hour a day over the whole time is as much as this reader can do: what does
    // not fit was read before the days were counted.
    let mut room = f64::from(REACH - 6) * READ_DAYS * USUAL_MINUTES * 1.35 * 60.;
    let mut tasks: Vec<Task> = Vec::with_capacity(plans.len());
    for (place, plan) in plans.iter().enumerate().rev() {
        let speed = words_per_minute(books, place) / 60.;
        // Less than an hour of a book would only be a crumb.
        let most = if room > 3600. { (room * speed) as usize } else { 0 };
        let words = words_read(plan.words, plan.percent).min(most);
        let seconds = tenths(words as f64 / speed);
        room -= seconds;
        tasks.push(Task {
            words,
            seconds,
            left: seconds,
            finished: plan.percent >= 0.995,
            overlap: Dice::new(seed, place as i64, OVERLAP).between(0.17, 0.36),
            read: Vec::new(),
        });
    }
    tasks.reverse();
    tasks
}

/// The books in work. Going back in time a book comes here with its last page and
/// goes with its first.
struct Desk {
    tasks: Vec<Task>,
    /// One or two books, the main one first.
    open: Vec<usize>,
    /// The books before this one have not come yet.
    before: usize,
}

impl Desk {
    /// Brings the book before when it is time for it. False when nothing is left.
    fn fill(&mut self) -> bool {
        while self.open.len() < 2 && self.before > 0 {
            let next = self.before - 1;
            let due = self.open.first().is_none_or(|&now| {
                let (last, now) = (now + 1 == self.tasks.len(), &self.tasks[now]);
                // Books that are not finished are read side by side, and one of them
                // still lies beside the book read now.
                let unfinished = !self.tasks[next].finished;
                let overlap = now.overlap + if unfinished { 0.25 } else { 0. };
                let beside = last && unfinished && !now.read.is_empty();
                beside || now.left <= (overlap * now.seconds).max(5400.)
            });
            if !due {
                break;
            }
            self.before = next;
            if self.tasks[next].left > 0. {
                // On its last days a book that was finished was the main one.
                let place = if self.tasks[next].finished { 0 } else { self.open.len() };
                self.open.insert(place, next);
            }
        }
        !self.open.is_empty()
    }

    /// The main book, or the other one if there are two.
    fn choose(&self, other: bool) -> Option<usize> {
        let (&later, &earlier) = (self.open.iter().max()?, self.open.iter().min()?);
        let task = &self.tasks[earlier];
        // A book is not begun after the last page of the one before it, and not
        // before that one was begun.
        if task.read.is_empty() {
            Some(earlier)
        } else if task.left < 0.25 * task.seconds {
            Some(later)
        } else if other {
            self.open.last().copied()
        } else {
            self.open.first().copied()
        }
    }

    /// Reads from one minute of a day back to another, hour by hour, and tells how far
    /// back it came: the first pages of a book may take a little more.
    fn read(&mut self, day: i32, sitting: &Sitting, from: f64, mut to: f64, other: bool) -> f64 {
        // Half a minute is too little to begin an hour with.
        while to > from + 0.5 && self.fill() {
            let Some(book) = self.choose(other) else { break };
            let hour = ((to - 0.5) / 60.).floor();
            let task = &mut self.tasks[book];
            let counted = |from: f64| tenths((to - from) * 60. * sitting.counted);
            let mut seconds = counted(from.max(hour * 60.));
            // The first pages are read in one go with the rest, as far as the hour has
            // room; for one more minute it always has.
            if task.left < (seconds + 240.).min(counted(hour * 60.)).max(seconds + 70.) {
                seconds = task.left;
            }
            task.left = tenths(task.left - seconds);
            let hour = hour as i32;
            task.read.push((date_of(day + hour / 24) * 100 + hour as u32 % 24, sitting.device, seconds));
            to -= seconds / 60. / sitting.counted;
            if task.left <= 0. {
                self.open.retain(|open| *open != book);
            }
        }
        to
    }
}

/// Invented reading of these books up to this hour of today (0 to 23), always the
/// same for the same books and day. `devices`: phone, tablet, computer.
pub fn reading(plans: &[Plan], devices: [&str; 3], today: u32, hour: u32) -> History {
    let Some(today) = day_number(today) else { return History::new() };
    let plans: Vec<&Plan> = plans.iter().filter(|plan| words_read(plan.words, plan.percent) > 0).collect();
    let books = hash(plans.iter().flat_map(|plan| plan.id.bytes().chain([0])));
    let seed = Dice::new(books, i64::from(today), 0).draw();
    let tasks = tasks(&plans, books, seed);
    let minutes = minutes_by_day(seed, today, tasks.iter().map(|task| task.seconds).sum::<f64>() / 60.);
    let most = minutes.iter().copied().fold(0., f64::max);

    let mut desk = Desk { before: tasks.len(), tasks, open: Vec::new() };
    let mut last = true;
    for (back, &much) in (0..REACH).zip(&minutes) {
        let day = today - back;
        // After midnight it is the next day: not one without reading, nor a long one.
        let next = if back > 0 { minutes[back as usize - 1] } else { 0. };
        let late = much < most && next > 0. && next < 120.;
        // The running hour is still empty: nobody knows here how much of it has passed.
        let now = f64::from(back * 24 + hour.min(24) as i32) * 60.;
        let mut dice = Dice::new(seed, i64::from(day), SITTINGS);
        let of_day = sittings(&mut dice, much, free_day(day), back == 0, late);
        let (both, other, alone) = (dice.chance(0.8), dice.chance(0.18), of_day.len() == 1);
        for (place, sitting) in of_day.into_iter().enumerate().rev() {
            if !desk.fill() {
                return diary(&plans, devices, seed, desk.tasks);
            }
            let (from, to) = (sitting.from, sitting.to.min(now));
            if both && alone && to - from > 26. {
                // Both books in one evening, one after the other.
                let turn = whole_hour(from + (to - from) * dice.between(0.35, 0.65));
                let turn = desk.read(day, &sitting, turn, to, false);
                desk.read(day, &sitting, from, turn, true);
            } else {
                // The day begins with the other book; the one read now misses no day.
                let current = desk.open[0] + 1 == desk.tasks.len();
                desk.read(day, &sitting, from, to, !last && if both && !alone { place == 0 } else { other && !current });
            }
            last &= to <= from;
        }
    }
    diary(&plans, devices, seed, desk.tasks)
}

/// Gives every hour its words: together those of the plan, so that the pages of a
/// book agree with each other, and on the phone a few less in the same time.
fn diary(plans: &[&Plan], devices: [&str; 3], seed: u64, tasks: Vec<Task>) -> History {
    let mut history = History::new();
    for (plan, task) in plans.iter().zip(tasks).filter(|(_, task)| !task.read.is_empty()) {
        let weights: Vec<f64> = task
            .read
            .iter()
            .map(|&(hour, device, seconds)| {
                let slower = if device == PHONE { 0.95 } else { 1. };
                seconds * slower * Dice::new(seed, i64::from(hour), SPEED).between(0.97, 1.03)
            })
            .collect();
        let whole: f64 = weights.iter().sum();
        let (mut part, mut given) = (0., 0);
        let book = history.entry(plan.id.to_owned()).or_default();
        for ((hour, device, seconds), weight) in task.read.into_iter().zip(weights) {
            part += weight;
            let words = (part / whole * task.words as f64).round() as usize;
            let slot = book.entry(devices[device].to_owned()).or_default().entry(hour).or_default();
            slot.0 = tenths(slot.0 + seconds);
            slot.1 += words - std::mem::replace(&mut given, words);
        }
    }
    history
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        history::{report, streak, Query, Slot, Span},
        statistics::ByBook,
    };
    use std::collections::{BTreeMap, BTreeSet};

    const DEVICES: [&str; 3] = ["phone", "tablet", "computer"];

    /// One hour of one book on one device.
    struct Entry {
        day: i32,
        hour: u32,
        book: usize,
        device: usize,
        slot: Slot,
    }

    /// A diary with what the rules are about.
    struct Diary {
        name: String,
        today: i32,
        hour: u32,
        history: History,
        entries: Vec<Entry>,
        /// Minutes and books of every day with reading.
        days: BTreeMap<i32, (f64, BTreeSet<usize>)>,
        first: i32,
    }

    impl Diary {
        fn new(plans: &[Plan], date: u32, hour: u32) -> Self {
            let history = reading(plans, DEVICES, date, hour);
            let mut entries = Vec::new();
            let mut days: BTreeMap<i32, (f64, BTreeSet<usize>)> = BTreeMap::new();
            for (book, plan) in plans.iter().enumerate() {
                for (device, name) in DEVICES.iter().enumerate() {
                    let hours = history.get(plan.id).and_then(|devices| devices.get(*name));
                    for (&when, &slot) in hours.into_iter().flatten() {
                        let day = day_number(when / 100).unwrap();
                        let of_day = days.entry(day).or_default();
                        of_day.0 += slot.0 / 60.;
                        of_day.1.insert(book);
                        entries.push(Entry { day, hour: when % 100, book, device, slot });
                    }
                }
            }
            let first = *days.keys().next().unwrap();
            let name = format!("{} books, {date} at {hour}", plans.len());
            Self { name, today: day_number(date).unwrap(), hour, history, entries, days, first }
        }

        /// Days from the first one with reading to today.
        fn reach(&self) -> f64 {
            f64::from(self.today - self.first + 1)
        }

        fn minutes(&self) -> f64 {
            self.days.values().map(|day| day.0).sum()
        }

        /// The share of the reading that such hours have.
        fn share(&self, what: impl Fn(&Entry) -> bool) -> f64 {
            let some: f64 = self.entries.iter().filter(|entry| what(entry)).map(|entry| entry.slot.0).sum();
            some / 60. / self.minutes()
        }

        /// The most days one after another between two days, with reading or without.
        fn longest(&self, from: i32, to: i32, read: bool) -> i32 {
            let mut run = 0;
            (from..=to).fold(0, |most, day| {
                run = if self.days.contains_key(&day) == read { run + 1 } else { 0 };
                most.max(run)
            })
        }

        /// Seconds and words of a book.
        fn book(&self, book: usize, device: impl Fn(usize) -> bool) -> (f64, usize) {
            let own = self.entries.iter().filter(|entry| entry.book == book && device(entry.device));
            own.fold((0., 0), |sum, entry| (sum.0 + entry.slot.0, sum.1 + entry.slot.1))
        }

        fn ends(&self, book: usize) -> (i32, i32) {
            let days = || self.entries.iter().filter(|entry| entry.book == book).map(|entry| entry.day);
            (days().min().unwrap(), days().max().unwrap())
        }

        /// What holds for any shelf, also a small one.
        fn holds(&self, plans: &[Plan]) {
            let name = &self.name;
            let mut hours: BTreeMap<(i32, u32), f64> = BTreeMap::new();
            for entry in &self.entries {
                assert!((entry.day, entry.hour) < (self.today, self.hour), "{name}: later than now");
                assert!(entry.slot.0 > 0. && entry.slot.1 > 0, "{name}: an empty hour");
                *hours.entry((entry.day, entry.hour)).or_default() += entry.slot.0;
            }
            assert!(hours.values().all(|seconds| *seconds <= 3600.), "{name}: an hour is no longer than an hour");
            assert!(self.days.values().all(|day| day.0 >= 1.), "{name}: a day of seconds");
            assert!(self.reach() <= 340., "{name}: {} days", self.reach());
            let usual = self.minutes() / self.days.len() as f64;
            assert!(usual < 50., "{name}: {usual} minutes a day");

            let mut speeds = Vec::new();
            for (book, plan) in plans.iter().enumerate().filter(|(_, plan)| plan.percent > 0.) {
                let (seconds, words) = self.book(book, |_| true);
                let expected = plan.words as f64 * f64::from(plan.percent);
                assert!((words as f64 / expected - 1.).abs() < 0.01, "{name}: {words} words of {expected}");
                speeds.push(words as f64 / seconds * 60.);
                let (phone, other) = (self.book(book, |device| device == PHONE), self.book(book, |device| device != PHONE));
                if phone.0 > 3600. && other.0 > 3600. {
                    let slower = phone.1 as f64 / phone.0 / (other.1 as f64 / other.0);
                    assert!((0.9..0.99).contains(&slower), "{name}: the phone is {slower}");
                }
            }
            assert!(speeds.iter().all(|speed| (190. ..=270.).contains(speed)), "{name}: {speeds:?}");
            for (place, speed) in speeds.iter().enumerate() {
                assert!(speeds[..place].iter().all(|other| (speed - other).abs() > 1.), "{name}: {speeds:?}");
            }

            let read: Vec<(i32, i32)> = (0..plans.len()).filter(|&book| plans[book].percent > 0.).map(|book| self.ends(book)).collect();
            for pair in read.windows(2) {
                let ((begun, done), (next, later)) = (pair[0], pair[1]);
                assert!(begun <= next && next <= done && done <= later, "{name}: {pair:?}");
            }
            assert!(self.today - read.last().unwrap().1 <= 1, "{name}: the last book is the one read now");
            assert!(self.days.values().all(|day| day.1.len() <= 3), "{name}: too many books on a day");

            let row = streak(&self.history, date_of(self.today)).current;
            assert!((9..=14).contains(&row), "{name}: {row} days in a row");
            if self.reach() >= 105. {
                let row = self.longest(self.first, self.today, true);
                assert!((25..=40).contains(&row), "{name}: the longest row is {row}");
            }
        }
    }

    /// Days of two years and every one around a new year, at different hours.
    fn moments() -> Vec<(u32, u32)> {
        let from = |date: u32| day_number(date).unwrap();
        let years = (from(20261201)..from(20281201)).step_by(7);
        let days = years.chain(from(20261226)..from(20270112));
        days.enumerate().map(|(place, day)| (date_of(day), (place as u32 * 5 + 22) % 24)).collect()
    }

    fn library_diaries() -> Vec<Diary> {
        let books = library();
        let plans: Vec<Plan> = books.iter().map(Book::plan).collect();
        moments().into_iter().map(|(date, hour)| Diary::new(&plans, date, hour)).collect()
    }

    fn mean(values: impl Iterator<Item = f64>) -> f64 {
        let (sum, count) = values.fold((0., 0.), |(sum, count), value| (sum + value, count + 1.));
        sum / count
    }

    #[test]
    fn the_library_has_books_that_could_be_real() {
        let books = library();
        let about: Vec<_> = books.iter().map(|b| (b.id, b.title, b.author, b.series, b.number, (b.percent * 100.).round())).collect();
        assert_eq!(
            about,
            [
                ("chas", "Часовщик", "Глеб Тихонов", "", "", 100.),
                ("pis", "Письма с орбиты", "Нина Волкова", "Дальняя связь", "1", 100.),
                ("sad", "Сад на крыше", "Вера Ланская", "", "", 100.),
                ("kom", "Бумажный компас", "Олег Рябинин", "", "", 100.),
                ("tram", "Последний трамвай", "Илья Седов", "", "", 100.),
                ("toch", "Точка тишины", "Нина Волкова", "Дальняя связь", "2", 48.),
                ("zve", "Тысяча звёзд над озером", "Марта Линд", "", "", 71.),
                ("mayak", "Северный маяк", "Лев Островский", "Хроники побережья", "1", 34.),
                ("sol", "Соляной тракт", "Лев Островский", "Хроники побережья", "2", 0.),
            ]
        );
        assert_eq!(books.iter().map(Book::words).sum::<usize>(), 2_264_000);
        for book in &books {
            assert!((60_000..=300_000).contains(&book.words()), "{}", book.title);
            let many = book.chapters.len() > 200;
            assert_eq!(many, book.id == "zve");
            let titles: BTreeSet<&str> = book.chapters.iter().map(|chapter| chapter.title.as_str()).collect();
            assert_eq!(titles.len(), book.chapters.len(), "{}: a title twice", book.title);
            let (now, _) = book.place();
            for (index, chapter) in book.chapters.iter().enumerate() {
                let length = chapter.title.chars().count();
                assert!((2..=26).contains(&length) && chapter.title.trim() == chapter.title, "{}", chapter.title);
                // Two hundred chapters of the usual length would be no book of this size.
                let usual = if many { 500..=2_000 } else { 2_000..=7_500 };
                assert!(usual.contains(&chapter.words), "{}: {} words", chapter.title, chapter.words);
                assert!(chapter.marks == 0 || index <= now, "{}: a bookmark in what was not read", chapter.title);
            }
            assert_eq!(book.chapters.iter().map(|chapter| chapter.marks).sum::<usize>(), SHELF.iter().find(|b| b.id == book.id).unwrap().marks.len());
        }
        let place = |id: &str| books.iter().find(|book| book.id == id).unwrap().place();
        let lighthouse = &books[7];
        assert_eq!((lighthouse.chapters.len(), lighthouse.chapters[11].title.as_str()), (34, "Сто двенадцать ступеней"));
        assert_eq!((lighthouse.words_read(), place("mayak").0), (51_000, 11));
        assert!((place("mayak").1 - 1_730. / 5_600.).abs() < 1e-4);
        assert_eq!((place("sol"), place("chas")), ((0, 0.), (42, 1.)));
    }

    #[test]
    fn the_diary_reaches_back_as_far_as_the_words_need() {
        let books = library();
        let plans: Vec<Plan> = books.iter().map(Book::plan).collect();
        for diary in library_diaries() {
            diary.holds(&plans);
            let usual = diary.minutes() / diary.days.len() as f64;
            assert!((34. ..38.).contains(&usual), "{}: {usual} minutes a day", diary.name);
            let share = diary.days.len() as f64 / diary.reach();
            assert!((0.71..0.8).contains(&share), "{}: {share} of the days", diary.name);
            assert!(diary.reach() > 250., "{}: {} days", diary.name, diary.reach());
        }
    }

    #[test]
    fn some_days_have_more_than_others() {
        let diaries = library_diaries();
        for diary in &diaries {
            let most = diary.days.values().map(|day| day.0).fold(0., f64::max);
            assert!((160. ..=200.).contains(&most), "{}: the best day has {most} minutes", diary.name);
            let usual = |free: bool| {
                let days = (diary.first..=diary.today).filter(|&day| (weekday(day) >= 5) == free);
                mean(days.map(|day| diary.days.get(&day).map_or(0., |day| day.0)))
            };
            assert!(usual(true) > 1.3 * usual(false), "{}: weekends", diary.name);
            // A quiet week in every summer that lies in the diary.
            for year in [2027, 2028] {
                let summer = [708, 831].map(|date| day_number(year * 10_000 + date).unwrap());
                if diary.first < summer[0] && summer[1] < diary.today - 15 {
                    assert!(diary.longest(summer[0], summer[1], false) >= 7, "{}: no quiet week", diary.name);
                }
            }
        }
        // The summers were not left out by accident.
        assert!(diaries.iter().filter(|diary| (930..1231).contains(&(date_of(diary.today) % 10_000))).count() > 10);
    }

    #[test]
    fn every_device_has_its_hours() {
        let diaries = library_diaries();
        for diary in &diaries {
            let name = &diary.name;
            let evening = diary.share(|entry| entry.hour >= 20);
            assert!((0.55..0.8).contains(&evening), "{name}: evenings are {evening}");
            assert!(diary.share(|entry| (1..7).contains(&entry.hour)) == 0., "{name}: a reader sleeps at night");
            let nights = diary.entries.iter().filter(|entry| entry.hour == 0).map(|entry| entry.day).collect::<BTreeSet<_>>();
            assert!(nights.len() < diary.days.len() / 10, "{name}: {} nights", nights.len());
            for entry in &diary.entries {
                match (entry.hour, free_day(entry.day)) {
                    // On the way to work and at lunch.
                    (7..=8 | 12..=14, false) => assert_eq!(entry.device, PHONE, "{name}"),
                    (hour, free) => assert!(entry.device != COMPUTER || (hour >= 19 && !free), "{name}"),
                }
            }
            let afternoon = |entry: &Entry| free_day(entry.day) && (13..19).contains(&entry.hour);
            assert!(diary.share(|entry| afternoon(entry) && entry.device == TABLET) > 0.6 * diary.share(afternoon), "{name}");
            for (device, least) in [(PHONE, 0.12), (TABLET, 0.35), (COMPUTER, 0.1)] {
                let share = diary.share(|entry| entry.device == device);
                assert!(share > least, "{name}: {} has {share}", DEVICES[device]);
            }
        }
        let share = |what: fn(&Entry) -> bool| mean(diaries.iter().map(|diary| diary.share(what)));
        assert!((0.04..0.12).contains(&share(|entry| (7..9).contains(&entry.hour))), "some mornings");
        assert!((0.005..0.05).contains(&share(|entry| !free_day(entry.day) && (12..15).contains(&entry.hour))), "lunch now and then");
        assert!((0.001..0.02).contains(&share(|entry| entry.hour == 0)), "nights are rare");
    }

    #[test]
    fn books_follow_each_other_and_overlap_by_some_days() {
        let diaries = library_diaries();
        let days_with = |count: usize| {
            mean(diaries.iter().map(|diary| {
                diary.days.values().filter(|day| day.1.len() == count).count() as f64 / diary.days.len() as f64
            }))
        };
        assert!((0.4..0.6).contains(&days_with(2)), "often two books on one day: {}", days_with(2));
        assert!(days_with(3) < 0.02, "rarely three: {}", days_with(3));
        let together = mean(diaries.iter().flat_map(|diary| (0..7).map(|book| f64::from(diary.ends(book).1 - diary.ends(book + 1).0 + 1))));
        assert!((7. ..25.).contains(&together), "{together} days");
        for diary in &diaries {
            assert!(!diary.history.contains_key("sol"), "a book that was not begun");
        }
    }

    #[test]
    fn a_small_shelf_has_its_diary_too() {
        let one = |words, percent| vec![Plan { id: "one", words, percent }];
        let shelves = [
            one(100_000, 0.4),
            one(300_000, 1.),
            vec![Plan { id: "a", words: 180_000, percent: 1. }, Plan { id: "b", words: 300_000, percent: 0.5 }],
            vec![
                Plan { id: "a", words: 100_000, percent: 1. },
                Plan { id: "b", words: 300_000, percent: 1. },
                Plan { id: "c", words: 220_000, percent: 1. },
                Plan { id: "d", words: 298_000, percent: 0.35 },
            ],
        ];
        for plans in &shelves {
            for (date, hour) in moments() {
                let diary = Diary::new(plans, date, hour);
                diary.holds(plans);
                let share = diary.days.len() as f64 / diary.reach();
                assert!(share > 0.6, "{}: {share} of the days", diary.name);
            }
        }
    }

    #[test]
    fn a_shelf_that_is_too_large_keeps_its_last_books() {
        let names: Vec<String> = (0..30).map(|number| format!("book-{number}")).collect();
        let plans: Vec<Plan> = names.iter().map(|id| Plan { id, words: 250_000, percent: 1. }).collect();
        let diary = Diary::new(&plans, 20261223, 22);
        assert!((330. ..=340.).contains(&diary.reach()), "{}", diary.reach());
        assert!(!diary.history.contains_key("book-0") && diary.history.contains_key("book-29"));
        assert!(diary.minutes() / (diary.days.len() as f64) < 65.);
        // One endless book, of which only the last part was read since.
        let endless = Diary::new(&[Plan { id: "one", words: 50_000_000, percent: 1. }], 20261223, 22);
        assert!(endless.reach() <= 340. && endless.book(0, |_| true).1 > 2_000_000);
    }

    #[test]
    fn the_same_books_and_day_always_give_the_same_diary() {
        let ask = |id: &str, date, hour| reading(&[Plan { id, words: 200_000, percent: 0.9 }], DEVICES, date, hour);
        let known = ask("a", 20261223, 22);
        assert_eq!(known, ask("a", 20261223, 22));
        assert_ne!(known, ask("a", 20261224, 22));
        assert_ne!(known["a"], ask("b", 20261223, 22)["b"]);
        // What was read in all does not depend on the day.
        let sum = |history: &History| history["a"].values().flat_map(BTreeMap::values).fold((0., 0), |sum, slot| (sum.0 + slot.0, sum.1 + slot.1));
        let other = ask("a", 20270305, 9);
        assert!((sum(&known).0 - sum(&other).0).abs() < 1e-6 && sum(&known).1 == sum(&other).1);
        // The numbers themselves are part of the promise: another platform or a later
        // version of the compiler must find the same ones.
        assert_eq!(Dice::new(1, 2, 3).draw(), 5_863_055_181_141_869_865);
    }

    #[test]
    fn nothing_to_read_gives_an_empty_diary() {
        let ask = |words, percent, date| reading(&[Plan { id: "a", words, percent }], DEVICES, date, 22);
        for (words, percent, date) in [(0, 1., 20261223), (1000, 0., 20261223), (1000, f32::NAN, 20261223), (1000, -1., 20261223), (1000, 1., 0), (1000, 1., 20261301)] {
            assert!(ask(words, percent, date).is_empty(), "{words} {percent} {date}");
        }
        assert!(reading(&[], DEVICES, 20261223, 22).is_empty());
        // The first page of a book is reading already.
        let sum = |history: History| history["a"].values().flat_map(BTreeMap::values).map(|slot| slot.1).sum::<usize>();
        for words in [1, 40, 700, 5_000] {
            assert_eq!(sum(ask(words, 1., 20261223)), words);
        }
        // More than a whole book is a whole book, and no hour is later than the last one.
        assert_eq!(sum(ask(1000, 7., 20261223)), 1000);
        assert_eq!(sum(reading(&[Plan { id: "a", words: 1000, percent: 1. }], DEVICES, 20261223, 99)), 1000);
    }

    #[test]
    fn the_reports_find_every_word_of_the_example() {
        let books = library();
        let plans: Vec<Plan> = books.iter().map(Book::plan).collect();
        let read = reading(&plans, DEVICES, 20261223, 22);
        let all = report(&read, &ByBook::new(), Query { span: Span::All, date: 0, today: 20261223, book: None });
        assert_eq!(all.total.words, books.iter().map(Book::words_read).sum::<usize>());
        assert_eq!((all.books.len(), all.devices.len(), all.undated.words), (8, 3, 0));
        assert!(all.by_day.last().unwrap().read.seconds > 0., "today in the evening");
    }
}
