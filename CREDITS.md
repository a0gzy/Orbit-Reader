# Credits

Orbit Reader is an independent project. It is not affiliated with, endorsed by
or connected to Moon+ Reader or its developer; "Moon+ Reader" is a trademark of
its owner and is named here only to describe compatibility with its reading
position files.

The application ships no third-party book text, logos or artwork. Covers and
prose in the screenshots are demo material written for this project.

## Libraries

Windows app and shared core (Rust): eframe/egui, serde, reqwest, sha2, zip,
roxmltree, html2text, rfd, image, webbrowser, keyring, UniFFI.

Android app: Kotlin, Jetpack Compose, AndroidX, kotlinx.coroutines, JNA.

Each library is used under its own open-source license.

## Fonts

The Android app carries **Spectral** (Production Type) and **Sofia Sans** with
**Sofia Sans Extra Condensed** shapes in its narrow cut (Lettersoup), both under
the SIL Open Font License 1.1. The text of the license is in the app (settings,
"О программе") and in `android/app/src/main/res/raw/ofl.txt`.

Reading fonts on Windows are taken from the fonts installed in the system; none
are bundled there.
