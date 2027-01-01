<p align="center">
  <img src="docs/hero.png" alt="Orbit Reader, an EPUB and FB2 reader for Windows, tablet and phone" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=release"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=downloads"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-084CCF?style=flat-square">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <b>English</b> · <a href="README.es.md">Español</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">Download</a></b> ·
  <a href="#-what-it-can-do">Features</a> ·
  <a href="#-sync">Sync</a> ·
  <a href="#-building-from-source">Building</a>
</p>

---

**Orbit Reader** is an e-book reader for Android and Windows. Start a chapter on
the tablet, go on at the computer, and the book opens at the very same paragraph.
Your place, bookmarks and statistics travel through your own Dropbox, through Google
Drive or through both at once. With **Moon+ Reader** the place is synced through
Dropbox, both ways.

Both versions run on one core written in Rust, so a book is taken apart in the same
way on every device and the place matches to the paragraph. The interface comes in
seven languages: Russian, English, German, Spanish, French, Brazilian Portuguese and
Simplified Chinese. Russian and English are complete. Some screens in other languages,
especially on Android, still use English.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="The main page on a tablet: the open book hangs in its orbit, the others stand on the shelf" width="100%">
</p>

## ✨ Highlights

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Books</h3>
      EPUB, FB2, PDF, CBZ, HTML, TXT and Markdown, also in a ZIP. Covers, series, authors,
      tags, ratings and filters. "Open with" from any file manager.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 One place</h3>
      Dropbox, Google Drive or both at once keep your place, bookmarks and
      statistics from all devices. Orbit reads and writes the place of Moon+ Reader
      too (through Dropbox), so you can use both apps.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 The light of your book</h3>
      The colours come from the cover of the open book. Or choose one of five fixed
      lights, day or night, a black ground, and on Android the e-ink mode.
    </td>
  </tr>
</table>

## 📥 Download

Ready builds are on the [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest) page.

| Platform | File | Needs |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<version>.apk` | Android 8.0+, phones and tablets, no Google services |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<version>.exe` | Windows 10/11 (64-bit), no installation, put it into any folder |

**Android:** copy the APK to the device and open it (allow installing from this
source once). Updates go over the old version, the library and the settings stay.
From 0.6.0 on the app tells you about a new version itself, downloads it and opens
the installer.

**Windows:** run the file, nothing else is needed. The program has no publisher's
certificate, so Windows may stop it the first time: press "More info", then "Run
anyway". Books, places, bookmarks and reading hours from the earlier version move over
by themselves, the old folder stays as it was. The `-windows.zip` archive holds the same
program with a short guide and the licences.

## 🖼 What it looks like

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader.png" alt="The menu while reading: an arc of chapters under the page"></td>
    <td width="50%"><img src="docs/screenshots/android-statistics.png" alt="Statistics: the year as a ring of days"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: reading, the arc of chapters and your own set of buttons</sub></td>
    <td align="center"><sub>Android: statistics, the year as a ring of days in the colours of the books</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-settings.png" alt="Settings with a living example"></td>
    <td width="50%"><img src="docs/screenshots/android-day.png" alt="The main page in the light theme"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: settings, you see each of them at once</sub></td>
    <td align="center"><sub>Android: the same library by day</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="Reading on Windows: a spread, and below it the whole book as a strip of chapters"></td>
    <td width="50%"><img src="docs/screenshots/windows-statistics.png" alt="Statistics on Windows: the days of a month and the ring of the year"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: reading, the whole book lies along the horizon</sub></td>
    <td align="center"><sub>Windows: statistics, a month in the colours of the books and the year as a ring</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-end.png" alt="A finished book: the ring has closed"></td>
    <td width="50%"><img src="docs/screenshots/windows-day.png" alt="The library on Windows in the light theme"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: a finished book, and on the horizon every evening spent with it</sub></td>
    <td align="center"><sub>Windows: the library by day</sub></td>
  </tr>
</table>

<sub>The screenshots show demo books written for them.</sub>

## 🧭 What it can do

<details open>
<summary><b>Android</b></summary>

- **Library:** the open book hangs in its orbit, the ring shows how far you have
  read, and a finger on it leads to any chapter. On the horizon lies the present
  day: when you read and which book. The other books stand on the shelf; press a
  spine or lift the book with your finger, and it flies up into the orbit. There is
  a grid of covers too.
- **Order on the shelf:** series (the number of a volume is found in the title as
  well), authors, tags, favourites, rating, format, sorting, filters and search;
  "Open with" for EPUB, FB2, PDF, CBZ and HTML. Books that lie only in the cloud stand there too, with
  a dashed outline, and come with one press.
- **Reading** in pages (one, or two on a tablet) or by scrolling; pages curl, slide,
  move aside or up to reveal the next page, fade or turn at once. Turn pages with
  taps at the sides, swipes or volume keys. Italics and bold look
  as they do in the book; tap the sign of a footnote and the note appears beside it.
- **Automatic reading:** scrolls or turns pages at a speed in words per minute, the
  one measured from you or one you set; while scrolling it waits at the end of a
  chapter until you have finished the screen (or as many seconds as you like).
- **Screen orientation** can be locked with a button in the menu of the book and on
  the shelf (on a phone in the ⋮ menu).
- **Light of the app:** the colours come from the cover of the open book, another
  book changes everything. Or one light for good: sea, forest, dusk, lilac, embers.
  Night, day or as the system, and a black ground for OLED.
- **Page:** ready colours (paper, linen, white, beige, slate, graphite, AMOLED…) and
  your own; the Spectral font comes with the app, fonts of the system and your own
  files work too (TTF/OTF); letter size, spacing of lines and paragraphs, first line
  indent; margins at the sides, in the middle of a spread, above and below; bold
  chapter titles; hyphenation for Russian. A living page beside the settings shows
  every change.
- **Screen light:** brightness with a finger at the left edge (below zero it darkens
  further), warm light (a blue light filter), a mode for e-ink devices.
- **The menu while reading** comes with a tap in the middle of the page: an arc of
  chapters under your finger and the buttons you have chosen, the rest under ⋮.
  Chapters, bookmarks, pictures of the book, search in the text, replacing names in
  the text; "Back" returns to where you were before a jump.
- **Status line:** clock, battery, time to the end of the chapter and of the book,
  percent.
- **Reading statistics** from all devices: today, week, month, year and all time, in
  hours or in words. The dial of the day, the columns of days, the ring of the year
  and the pile of finished books wear the colours of the covers; any day, month and
  book can be opened, and the ring of the year stands beside the week and the month
  too. A goal for the day, streaks, records, speed, hours and days of the week.
- **The page of a book:** a map of its chapters, from any of which you can start to
  read (and come back), days and hours with this book, and a forecast of when you
  will finish it, which you can pull with your finger. While you have few days of
  your own, an example shows what the statistics will look like.
- **Language of the app:** Russian, English, German, Spanish, French, Portuguese
  (Brazil), Chinese (Simplified) or the language of the system.
- **Moving the settings** to a file and back, to the cloud and back.
- **Updates:** at the start the app tells you about a new version on GitHub,
  downloads it and opens the installer (the check can be switched off).

</details>

<details open>
<summary><b>Windows</b></summary>

- **Library:** the open book hangs in the sky with its chapters as a ring around it, and
  the ring takes you to any of them. Below the horizon is the shelf: the longer the book,
  the thicker its spine. Lift another book into the sky with the mouse, and the whole
  window changes its colours. There is a grid of covers too.
- **Order on the shelf:** series, authors, tags, favourites, ratings, filters and search.
  Books that lie only in the cloud or in your books folder stand there with a dashed
  outline and come with one press. Drop a file on the window or use "Open with".
- **Reading** in single pages or spreads, with the mouse, the wheel or the keys, and you
  can drag the page too. Italics, footnotes right beside the word, pictures, hyphenation,
  bookmarks, search, copying. The whole book lies along the horizon chapter by chapter,
  with the time left to the end of the chapter and of the book.
- **Automatic reading:** words are highlighted at your chosen pace and pages turn
  automatically. You can switch back to highlighting whole lines in Reading settings.
- **Only the page:** click the centre to hide the menu and both arcs. The footer shows
  page numbers within the chapter, time left in the chapter and book, and overall progress.
  The dot marks your place on the bar, with the current chapter highlighted. You can hide
  the bar and time estimates separately. PDF and CBZ show original page numbers without a time estimate.
- **Contents → Pictures:** open a thumbnail, browse with the arrow keys or press Esc to return
  to the grid. Choose “Go to place in book” to open the page with the illustration.
- **Full screen:** maximising the window or pressing F11 scales the spread as a whole,
  keeping the same line breaks and page numbers.
- **A page to your taste:** fonts that come with the program and those of your Windows,
  letter size, margins, column gap, hyphenation, page turning, five kinds of paper. In the
  Text menu, adjust line spacing in steps of 0.01 and paragraph spacing in steps of 0.05.
  First-line indentation is independent. Page settings have sliders and a live preview.
- **The end of a book:** the ring closes, every evening you spent with the book rises on
  the horizon, and the next volume waits beside it.
- **Statistics** from all devices: today, week, month, year and all time. Days, hours of
  the day, the ring of the year, the pile of what you have read (in centimetres), a
  forecast of when you will finish the book, a daily goal, streaks and records.
- **Light of the program:** from the cover of the open book, or one light for good: sea,
  forest, dusk, lilac, embers. A dark theme, a light one or the same as in Windows, and a
  black ground.
- **Language of the program:** any of the same seven or the language of Windows; it
  changes at once.
- **Moving your data:** places, bookmarks and reading hours in one file.
- **Updates from 0.9.0:** enable automatic downloads from GitHub in Settings → About.
  Once the file is verified, choose “Install and restart”. The app needs write access
  to its folder. You can turn off update checks.

</details>

### Updating a book

Choose **Update file…** in the book details on Windows or the book menu on Android.
Select the new file in the same format, then review the title, size and text changes.
If the original is in a connected Dropbox, you can replace that copy too. If you have
already replaced it in Dropbox, choose **Check Dropbox**. Orbit keeps the old copy
until you confirm. Check your bookmarks if the text changed.

Use 0.7.2 or newer on each device. Dropbox stores edition links in
`orbit-editions-v1.json`. Google Drive copies and files outside the library stay
unchanged. Existing duplicates are not merged.

On Windows, version 0.9.0 groups Dropbox book updates in one dialog. Choose the
books to replace and click **Update selected**. Files download one at a time.
The arrow and count next to the cloud icon reopen the list, including deferred
updates. For a single book, you can review text changes before replacing it.

## 🔄 Sync

```mermaid
flowchart LR
    D[("☁️ Dropbox<br/>/Apps/Books")] <--> A["📱 Orbit on Android"] <--> G[("☁️ Google Drive<br/>Orbit Reader folder")]
    D <--> W["💻 Orbit on Windows"] <--> G
    D <--> M["🌙 Moon+ Reader"]
```

- **One cloud is enough, but you can use both.** Place, bookmarks and statistics are then
  the same in both; books are not copied from one cloud to the other automatically.
- **Place, bookmarks, statistics, series and tags** are kept beside your books: in Dropbox
  in the file `orbit-progress-v1.json` (the folder is `/Apps/Books` by default); in Google
  Drive in the folder "Orbit Reader", with one such file for each device.
- **The place of Moon+ Reader** goes through its `.po` files in the folder of your books
  in Dropbox, to the paragraph and both ways. It does not go through Google Drive.
- **Statistics are added up, never overwritten:** every device keeps its own reading
  hours, and they are summed. What you read offline arrives with the next sync, in
  whatever order the devices come online.
- **Bookmarks are added up too:** those set offline on different devices are not
  lost, and a removed one goes away everywhere. Of two places the one read last
  wins.
- On Android every page is saved on the device at once; the exchange with the cloud
  runs when you start the app or come back to it, open or close a book, open the
  statistics, leave the app or switch the screen off, and the app tells you about it.

### Connecting a cloud

In the app: **Settings → Cloud**. You sign in only once, the app renews the access itself.
Should the cloud ask for it again, the settings offer "Sign in again". The builds from
Releases already carry all the keys, so you do not have to enter them.

- **Dropbox:** allow access on the page that opens, copy the code and paste it into the
  app. Books you put into `/Apps/Books` appear on the shelf by themselves.
- **Google Drive:** choose your account on the page that opens and allow access. On
  Android the app first shows a short code: enter it at google.com/device, on the same
  device or on another one. Google Play services are not needed for this.

> [!NOTE]
> Google shows the program only what Orbit Reader itself has sent to Drive. A book you put
> there in the browser does not appear on the shelf: add it to Orbit Reader and send it to
> Drive from the program.

<details>
<summary>Your own Dropbox app key</summary>

Create an app in the [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), switch on `files.metadata.read`,
`files.content.read`, `files.content.write` and enter its App Key.

</details>

### Where the data is kept on Windows

| What | Where |
|---|---|
| Library, places, bookmarks, reading hours, settings | `Documents\Orbit Reader\Library` |
| Books from the cloud | `Documents\Orbit Reader\Books` (the folder can be changed) |
| Sign-in to Dropbox and Google | Windows Credential Manager |

## 🛠 Building from source

```
core/          the core in Rust (orbit-core): EPUB/FB2/TXT, places, statistics,
               Dropbox and Google Drive, the library on the device
text/          the words of both programs, a folder for each language
desktop/       the Windows app (Rust, GPUI)
android/rust/  the interface of the core for Kotlin (orbit-ffi, UniFFI)
android/       the Android app (Kotlin, Jetpack Compose)
```

A place is "chapter + offset in characters" in the text the core extracts, so both
versions must be built with the same core. The test
`books::golden::extracted_text_is_frozen` fails when that text changes.

<details>
<summary><b>Windows</b></summary>

```powershell
cd desktop
cargo build --release --locked
```

The result is `desktop\target\release\orbit-desktop.exe`. You need stable Rust (MSVC)
and the Windows SDK, which has the shader compiler `fxc.exe`. The key of the Dropbox app
is given to the build in the variable `DROPBOX_APP_KEY`; without it you enter the key in
the settings. The Google OAuth client (type "Desktop app") comes from the variables
`GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`; without them there is no Google Drive in
the program. How the program is put together is described in
[desktop/README.md](desktop/README.md) (in Russian).

</details>

<details>
<summary><b>Android</b></summary>

You need the Android SDK and NDK, JDK 21 and `cargo-ndk`:

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` builds a debug APK into `dist\`, `-Install -Device host:port`
installs it on a device or an emulator, `-Release` builds the signed release. The
signing key, the Dropbox key and the Google OAuth client come from
`android\local.properties` (not in git). The client must belong to the same Google Cloud
project as the one for Windows, but be of the type "TVs and Limited Input devices";
without it there is no Google Drive in the app:

```properties
dropbox.appKey=...
google.deviceClientId=...
google.deviceClientSecret=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> The signing key is for good: every update must be signed with it, or Android will
> not install the new version over the old one. Keep a copy of it in another place.

To try things without the real clouds there is a local stand-in for both:
`cargo run -p orbit-core --example mock_clouds -- <folder> 8787` (in a debug build
of the Android app its address is entered in the cloud settings, the sign-in code
for Dropbox is `mock-code`).

</details>

<details>
<summary><b>Releasing a version</b></summary>

Both platforms share one version, `version` in the root `Cargo.toml`; Android takes
it from there (versionCode = major·10000 + minor·100 + patch).

1. Raise `version` in `Cargo.toml` and commit.
2. `git tag v0.7.0` and `git push origin main --tags`.

The workflow `.github/workflows/release.yml` builds the APK and the Windows program and
makes a release with both. The repository needs the secrets `ANDROID_KEYSTORE_BASE64`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `DROPBOX_APP_KEY`, `GOOGLE_CLIENT_ID`,
`GOOGLE_CLIENT_SECRET`, `GOOGLE_DEVICE_CLIENT_ID` and `GOOGLE_DEVICE_CLIENT_SECRET`.
The helper `scripts\set-release-secrets.ps1` configures Android signing and Dropbox.
Set the four Google values separately in GitHub Actions.

</details>

## ⚠️ Limits

- Password-protected PDFs, reading aloud, DRM and complex CSS in EPUB are not supported.
- Bookmarks and notes of Moon+ are not taken over, only the place, and only through
  Dropbox.
- The exchange runs while the app is open or being left; there is no background
  service.

---

<p align="center"><sub>Made for myself and for everyone who reads on more than one screen. The libraries used are listed in <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Privacy policy</a></sub></p>
