# Credits

Orbit Reader is an independent project. It is not affiliated with, endorsed by
or connected to Moon+ Reader or its developer; "Moon+ Reader" is a trademark of
its owner and is named here only to describe compatibility with its reading
position files.

The application ships no third-party book text, logos or artwork. The books and
covers of the example shelf and of the screenshots were made for this project.

## Libraries

Shared core (Rust): serde, reqwest, sha2, zip, roxmltree, html2text, encoding_rs,
UniFFI.

Windows app (Rust): GPUI and the crates it stands on, image, resvg, hypher,
unicode-segmentation, unicode-bidi. All of them with the full text of their
licenses: [desktop/LICENCES.txt](desktop/LICENCES.txt), which also lies in the
Windows archive of every release. tiny-skia, which resvg draws with, lies in
`desktop/vendor/tiny-skia`: version 0.12.0 with one line changed, so that a broken
drawing in a book cannot end the program.

Android app: Kotlin, Jetpack Compose, AndroidX, kotlinx.coroutines, JNA.

Each library is used under its own open-source license.

## Fonts

Both apps carry **Spectral** (Production Type) and **Sofia Sans** with **Sofia
Sans Extra Condensed** shapes in its narrow cut (Lettersoup). The Windows app
also carries **Literata** (TypeTogether), **Ysabeau Office** (Catharsis Fonts),
**Unbounded** (NaN) and **Yeseva One** (Jovanny Lemonad). All of them are under the
SIL Open Font License 1.1; its text is in both apps ("О программе"), in
`android/app/src/main/res/raw/ofl.txt` and in `desktop/LICENCES.txt`.
