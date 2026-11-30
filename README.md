# Orbit Reader

Independent e-book reader: a Windows app (Rust / eframe) and an Android app
(Kotlin / Compose) on one shared Rust core. Original APK remains unchanged.

## Layout

```
core/            Rust library without an interface (crate orbit-core): book
                 parsing, Moon+ text model, statistics, Dropbox client,
                 progress snapshot and merge rule, on-disk library (shelf)
src/             Windows app, links the core
android/rust/    Kotlin interface of the core (crate orbit-ffi, UniFFI)
android/         Gradle project of the Android app
```

A reading position is "chapter + character offset" into the text the core
extracts, so both apps must use the same core; the test
`books::golden::extracted_text_is_frozen` fails if that text ever changes.
Status, decisions and next steps are in `ROADMAP.md`; the Android task brief is
`MOBILE_KICKOFF.md`.

## Android

`android\build.ps1 -Release` builds the app for the owner's devices:
`dist\OrbitReader.apk`, signed with the permanent key of the app. Without
`-Release` it builds `OrbitReader-debug.apk` (debug key, with a field for a
local test server instead of Dropbox); `-Install` also installs it on the
connected device or, with `-Device host:port`, on an emulator.

**The signing key.** `%USERPROFILE%\.orbit-reader\orbit-release.jks`; its
password and alias are in `android\local.properties` (not in git). Keep a copy
of both somewhere safe: every update of the app must be signed with this key,
otherwise Android refuses to install it over the old one and the app has to be
removed together with its library.

**Install on a tablet or phone:** copy `OrbitReader.apk` to the device and open
it (allow installing from this source once). Then "Настройки" → "Войти в
Dropbox": the Dropbox page opens, allow access, copy the code it shows and
paste it into the app. The App Key is filled in already.

Works today: library with covers, reading circle, grouping and sorting as in
Moon+ (series, author, tag, favourites, rating), book information with series
and tags, "remove from shelf" with or without deleting from the device; the
reader (pages, spread, taps, swipes, volume keys, status line with clock,
battery and time left, menus, chapters, bookmarks, pictures in book order and
full screen, search in the text, themes, hyphenation); Dropbox: books with
covers, download and upload, positions, bookmarks, statistics and book edits
shared with the Windows app, positions shared with Moon+ Reader through its
`.po` files; statistics screen; "open with" for EPUB and FB2. Not there yet:
Moon+ bookmarks and notes, sync while the app is closed. Verified on an
emulator with a local stand-in for Dropbox
(`cargo run -p orbit-core --example mock_dropbox -- <folder> 8787`).

The old web prototype (`app/`) was removed; it is in the git history.

## Desktop (Windows) — quick start

The ready build is `dist\Orbit Reader.exe` (portable, see `dist\README.txt`).
The Desktop and Start menu shortcuts start a copy of it at
`%LOCALAPPDATA%\Programs\Orbit Reader\Orbit Reader.exe`. Settings, library and
progress live in `Documents\Orbit Reader\Data`; books downloaded from Dropbox go
to a folder chosen at first start (default `Documents\Orbit Reader\Books`,
changeable in Settings) under their own file names. To publish a new build:
`cargo build --release --locked`, then copy `target\release\orbit-reader.exe`
to both places. Plans and open checks are in `ROADMAP.md`.

In the reader the page fills the window. Page edges, arrow keys, PageUp/PageDown,
Space and the mouse wheel turn pages; a click in the middle of the page or Esc
shows the menu bar (contents, bookmarks, view options, search). F11 is full
screen. The footer shows percent read and whether the page matches Moon+ Reader.
When the tablet position is picked up, the left arrow returns to the page this
computer was on. The older notes below describe the same reader in more detail;
where they mention a side panel, double-click or position dialogs, this section
is the current behaviour.

### Reading improvements

Two-page spread uses a continuous background with a gutter between the columns.
Switch to one page from the reader toolbar.
Pages fit the window and font size. Books open with the panels hidden. Use
**Панели**, Esc, F10 or a double-click to bring back the controls. F11 toggles
fullscreen. In quiet mode, tap the outer quarter of the page to turn it.
Drag the page horizontally while holding the left mouse button, or use the arrow
keys. The reader toolbar offers a page turn, slide, fade, and no animation.
Each page shows its number and the chapter's page count underneath. Remaining
time appears below, with the chapter on the left and the book on the right.

New EPUB/FB2 imports show embedded raster covers and inline illustrations, named
chapters, and EPUB navigation anchors. **О книге** shows metadata and source file;
**Удалить** offers shelf-only removal or separately confirmed source-file deletion.
For an old import, select the original file again using **Добавить книгу**.
This restores the cover and updates the existing copy when saved coordinates can
be kept. If the new layout affects the reading position or bookmarks, look for
**О книге → Прочитать исходный файл заново**. Confirming a reset archives the
previous progress. Files in evidence folders cannot
be deleted. Shelf removal does not erase remote progress or other-device books.

The reader displays percent and approximate remaining chapter and book time.
Open **О книге** for minutes spent and words read. Speed uses this book's statistics after more than ten active
minutes, otherwise global local statistics after ten minutes, otherwise 220 words/min.
Speed and remaining minutes truncate as in the original; zero speed shows an em dash.
Word counting remains approximate. Idle time pauses after ten minutes without input.
Fast turning and rereading affect estimates.

No web-library server was specified, so server-side book deletion is not connected.
The Android app has its own section above.

Open `target\debug\orbit-reader.exe` from Explorer. To rebuild and launch from
PowerShell in the project directory, run `cargo run --locked`. Screenshot mode
is available with `target/debug/orbit-reader.exe --screenshot shots/now.png`.

The library is stored beside the executable in `reader-data/state.json` with a
backup. Recent positions and reading statistics are also in `reader-data/reading.json`.
Import DRM-free EPUB, UTF-8 FB2, TXT or Markdown. Reading position and bookmarks
persist immediately. Source files are not moved or modified.

### Dropbox

In the [Dropbox app console](https://www.dropbox.com/developers/apps), create a
scoped API app with **Full Dropbox** access for the existing `/Apps/Books` folder.
Enable `files.metadata.read`, `files.content.read`, and `files.content.write`.
In **Настройки → Dropbox**, enter the App Key, click **Войти через браузер**, and
paste the authorization code into Orbit Reader. The refresh token stays in Windows
Credential Manager. The default folder is `/Apps/Books`.

Use **Скачать из хранилища** in the library to choose Dropbox or a configured
shared folder, then select the books to download. To upload an original book, tick
**Сохранить копию книги в Dropbox** when adding it, or use that action from its
context menu. Files with the same name are checked by content before upload.

Orbit Reader shares Moon+ Reader's `<filename>.po` in `.Moon+/Cache` (also
recognizes the literal `.Moon%2B/Cache` directory). It checks this file when the
book opens, every 25 seconds, and after page turns, and writes its own page to
the same file against the Dropbox revision it last saw.

The file holds `device*chapter@part#offset:percent%`. `chapter` is the index in
Moon's table of contents; `offset` is the UTF-16 index of the first visible line
in the text Moon builds from the chapter HTML. Orbit rebuilds that text (see
`src/moon.rs`) and converts offsets in both directions, so the same paragraph
opens on both devices, not just the same chapter. No dialogs: a computer that
has not moved follows the tablet; when both moved, the device read most recently
wins and the other position goes to the local archive. The library context menu
forces the same exchange for a selected book.

Limits: EPUB only, with an NCX table of contents whose entries match the spine
and the same book file in the Dropbox folder. Chapters whose HTML exceeds 100 000
characters are split by Moon+ and sync by chapter start only. Paragraph spacing
depends on tablet settings and book CSS; Orbit detects the variant from the
positions the tablet writes. `orbit-reader.exe --moon-check report.txt --cloud`
writes a read-only report of how the current `.po` files map onto the library.

Books imported by an older version are re-read once at start (chapters with a
`<!DOCTYPE>` line used to lose their markup); positions and bookmarks are moved
to the same words of the new text.

Orbit Reader saves exact positions, bookmarks, and cumulative per-device reading
seconds and word counts to `orbit-progress-v1.json` in the books folder. This
file supplies additional metadata for Orbit Reader. Moon+ Reader reads its .po
file and keeps its own reading statistics in its Android database.

### Other sync channels

Configure channels in **Настройки**. Shared folder stores `orbit-progress-v1.json`.
Google needs YOUR Desktop OAuth client with Drive API enabled; refresh token and
API bearer token use Windows Credential Manager. Client settings stay local.
Sync retrieves all configured sources, keeps the most recently read position
of each book, then publishes.
Never configure an evidence folder as a synchronization destination.

## Custom API contract

POST the configured URL with `Content-Type: application/json` and optional
`Authorization: Bearer <token>`. HTTP must be HTTPS except loopback development.
Example body:

```json
{"version":1,"progress":[{"book_id":"sha256-of-source-bytes","title":"Book","chapter":0,"offset":123,"percent":0.2,"updated_at":1795590000,"device":"desktop-id","bookmarks":[[0,123]],"moon_raw":null}]}
```

Return 2xx only after durable persistence. Optional GET URL must return the same
envelope. Other reading apps need an adapter to this schema; percentages alone
are not a precise common location. Chapter and offset are specific to this
parser's extracted text. New progress also carries `text_revision`, a SHA-256 of
the extracted chapter texts and boundaries. Missing or different remote revisions
cannot be applied to a locally loaded book: the position is archived instead.
Adapters should preserve this field; older reader clients need updating.
The optional `statistics` field maps book ID to device ID to cumulative
`{"seconds":120,"words":550}` counters. Merge reports from the same device using
the highest value for each counter.
Do not put secrets in URLs. Redirects are intentionally refused.

## Limitations

PDF, comics, TTS, DRM, SVG rasterization and rich EPUB CSS are not part
of this version. Malformed non-XML EPUB HTML falls back to text only. EPUB uses spine order. Shared
snapshots don't provide distributed locking; simultaneous writers can race.
Live Google authorization and third-party server compatibility require testing
with your own account/server. No original runtime screenshot was available.
