<p align="center">
  <img src="docs/banner.svg" alt="Orbit Reader — читалка EPUB и FB2 для Android и Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Последний релиз" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=%D1%80%D0%B5%D0%BB%D0%B8%D0%B7"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Скачивания" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D1%8F"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">Скачать</a></b> ·
  <a href="#-что-умеет">Возможности</a> ·
  <a href="#-синхронизация">Синхронизация</a> ·
  <a href="#-сборка-из-исходников">Сборка</a>
</p>

---

**Orbit Reader** — читалка электронных книг для Android и Windows. Начните главу на
планшете, продолжите на компьютере — книга откроется на том же абзаце. Позиция,
закладки и статистика ходят через ваш Dropbox, а с **Moon+ Reader** позиция
синхронизируется в обе стороны.

Обе версии работают на одном ядре на Rust, поэтому текст на всех устройствах
разбирается одинаково и позиция совпадает до абзаца.

<p align="center">
  <img src="docs/screenshots/android-shelf.png" alt="Полка на планшете" width="49%">
  <img src="docs/screenshots/android-reader-light.png" alt="Чтение разворотом, тема «День»" width="49%">
</p>

## ✨ Главное

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Книги</h3>
      EPUB и FB2 на Android, ещё TXT и Markdown на Windows. Обложки, серии, авторы,
      теги, рейтинг и фильтры. «Открыть с помощью» из любого файлового менеджера.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Одна позиция</h3>
      Dropbox хранит позицию, закладки и статистику со всех устройств. Позицию
      Moon+ Reader Orbit читает и пишет сам — можно пользоваться обеими.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 Под себя</h3>
      15 готовых тем страницы и своя, свои шрифты, поля, интервалы, переносы.
      Тёплый свет, яркость пальцем, режим для e-ink.
    </td>
  </tr>
</table>

## 📥 Скачать

Готовые сборки — на странице [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).

| Платформа | Файл | Требования |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<версия>.apk` | Android 8.0+, телефоны и планшеты, сервисы Google не нужны |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<версия>.exe` | Windows 10/11, без установки — положите в любую папку |

**Android:** скопируйте APK на устройство и откройте его (один раз разрешите
установку из этого источника). Обновления ставятся поверх, библиотека и
настройки сохраняются. О новой версии приложение скажет само при запуске.

## 🖼 Как выглядит

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader-dark.png" alt="Разворот в тёмной теме"></td>
    <td width="50%"><img src="docs/screenshots/android-themes.png" alt="Выбор темы страницы"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: разворот на планшете, строка состояния с временем до конца главы</sub></td>
    <td align="center"><sub>Android: темы страницы, тёплый свет, режим e-ink</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-library.png" alt="Библиотека на Windows"></td>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="Чтение на Windows"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: библиотека и «Продолжить чтение»</sub></td>
    <td align="center"><sub>Windows: чтение разворотом</sub></td>
  </tr>
</table>

<sub>На скриншотах — демо-книги, написанные специально для них.</sub>

## 🧭 Что умеет

<details open>
<summary><b>Android</b></summary>

- **Полка:** обложки, серии, авторы, теги, избранное, рейтинг, сортировка и
  фильтры; «Открыть с помощью» для EPUB и FB2.
- **Чтение** страницами (одна или две на планшете) или прокруткой; листание
  изгибом страницы, сдвигом, проявлением или сразу; касания по краям, свайпы,
  кнопки громкости, автолистание по вашей скорости чтения.
- **Оформление:** готовые темы (бумага, ткань, белая, бежевая, сланец, графит,
  AMOLED…) и своя тема с цветами фона и текста; шрифты системные и свои
  (TTF/OTF); размер, межстрочный интервал, интервал между абзацами, отступ
  первой строки; поля по бокам, в центре разворота и сверху-снизу; жирные
  заголовки глав; переносы слов для русского текста.
- **Свет:** яркость пальцем у левого края (ниже нуля — дополнительное
  затемнение), тёплый свет (фильтр синего), режим электронной книги для e-ink.
- **Меню чтения** с кнопками, которые выбираете вы, и меню ⋮ со всем остальным;
  главы, закладки, картинки книги, поиск по тексту, замена имён в тексте.
- **Строка состояния:** часы, батарея, время до конца главы и книги, проценты.
- **Статистика чтения** по книгам и со всех устройств.
- **Перенос настроек** в файл и из файла, в Dropbox и из Dropbox.
- **Обновления:** проверка новой версии на GitHub при запуске (отключается).

</details>

<details>
<summary><b>Windows</b></summary>

- Библиотека, чтение страницами или разворотом, те же эффекты листания.
- Оглавление, закладки, поиск по книге, статистика.
- EPUB, FB2, TXT и Markdown.
- Dropbox: скачивание книг из облака и загрузка своих, общая позиция с Android
  и Moon+.

</details>

## 🔄 Синхронизация

```mermaid
flowchart LR
    A["📱 Orbit на Android"] <--> D[("☁️ Dropbox<br/>/Apps/Books")]
    W["💻 Orbit на Windows"] <--> D
    M["🌙 Moon+ Reader"] <--> D
```

- **Позиция, закладки, статистика, серии и теги** лежат в файле
  `orbit-progress-v1.json` в папке книг (по умолчанию `/Apps/Books`).
- **Позиция Moon+ Reader** — через его файлы `.po` в той же папке, до абзаца и
  в обе стороны.
- На Android каждая страница сразу сохраняется на устройстве; в Dropbox позиция
  уходит при открытии и закрытии книги, при сворачивании приложения и
  выключении экрана — приложение об этом сообщает.

### Подключение Dropbox

В приложении: **Настройки → Войти в Dropbox**. Откроется страница Dropbox —
разрешите доступ, скопируйте код и вставьте его в приложение. В Android-сборках
из Releases ключ приложения Dropbox уже встроен; на Windows его вводят один раз
в настройках.

<details>
<summary>Свой ключ приложения Dropbox</summary>

Создайте приложение в [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), включите `files.metadata.read`,
`files.content.read`, `files.content.write` и укажите его App Key.

</details>

### Где хранятся данные на Windows

| Что | Где |
|---|---|
| Настройки, библиотека, прогресс | `Документы\Orbit Reader\Data` |
| Книги из Dropbox | `Документы\Orbit Reader\Books` (папку можно сменить) |
| Ключ доступа к Dropbox | Диспетчер учётных данных Windows |

## 🛠 Сборка из исходников

```
core/          ядро на Rust (orbit-core): разбор EPUB/FB2/TXT, позиции, статистика,
               Dropbox, библиотека на диске
src/           приложение для Windows (Rust, eframe/egui)
android/rust/  интерфейс ядра для Kotlin (orbit-ffi, UniFFI)
android/       приложение для Android (Kotlin, Jetpack Compose)
```

Позиция — это «глава + смещение в символах» в тексте, который извлекает ядро,
поэтому обе версии должны собираться с одним ядром. Тест
`books::golden::extracted_text_is_frozen` падает, если этот текст изменится.

<details>
<summary><b>Windows</b></summary>

```powershell
cargo build --release --locked
```

Результат — `target\release\orbit-reader.exe`. Локально проект собирается
GNU-тулчейном Rust с w64devkit в папке `tools\` (см. `.cargo/config.toml`);
в GitHub Actions — обычным MSVC.

</details>

<details>
<summary><b>Android</b></summary>

Нужны Android SDK и NDK, JDK 21 и `cargo-ndk`:

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` собирает отладочный APK в `dist\`, `-Install -Device host:port`
ставит его на устройство или эмулятор, `-Release` собирает подписанный релиз.
Ключ подписи и ключ Dropbox берутся из `android\local.properties` (не в git):

```properties
dropbox.appKey=...
signing.storeFile=C:/Users/.../orbit-release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> Ключ подписи постоянный: каждое обновление должно быть подписано им же, иначе
> Android не поставит новую версию поверх старой. Храните его копию отдельно.

Для проверок без настоящего Dropbox есть локальный заменитель:
`cargo run -p orbit-core --example mock_dropbox -- <папка> 8787` (в отладочной
Android-сборке адрес вводится в настройках Dropbox, код входа `mock-code`).

</details>

<details>
<summary><b>Выпуск версии</b></summary>

Версия одна на обе платформы — `version` в корневом `Cargo.toml`; Android берёт
её оттуда же (versionCode = мажор·10000 + минор·100 + патч).

1. Поднять `version` в `Cargo.toml`, закоммитить.
2. `git tag v0.4.0` и `git push origin main --tags`.

Workflow `.github/workflows/release.yml` соберёт APK и exe и создаст релиз с
ними. Для подписи APK в репозитории нужны секреты `ANDROID_KEYSTORE_BASE64`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` и `DROPBOX_APP_KEY`; их
выставляет `scripts\set-release-secrets.ps1` из `android\local.properties`
(нужен `gh`, вошедший в GitHub).

</details>

## ⚠️ Ограничения

- PDF, комиксы, озвучка, DRM и сложный CSS в EPUB не поддерживаются.
- Закладки и заметки Moon+ не переносятся — только позиция.
- Синхронизация идёт, пока приложение открыто или сворачивается; фоновой
  службы нет.

---

<p align="center"><sub>Сделано для себя и для тех, кто читает на нескольких экранах. Используемые библиотеки — в <a href="CREDITS.md">CREDITS.md</a>.</sub></p>
