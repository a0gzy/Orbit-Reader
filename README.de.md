<p align="center">
  <img src="docs/hero.png" alt="Orbit Reader, ein EPUB- und FB2-Reader für Windows, Tablet und Smartphone" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Neueste Version" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=Version"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=Downloads"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-084CCF?style=flat-square">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.es.md">Español</a> · <b>Deutsch</b> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">Herunterladen</a></b> ·
  <a href="#-was-orbit-kann">Funktionen</a> ·
  <a href="#-synchronisation">Synchronisation</a> ·
  <a href="#-aus-dem-quellcode-bauen">Bauen</a>
</p>

---

**Orbit Reader** ist ein E-Book-Reader für Android und Windows. Fang ein Kapitel auf
dem Tablet an, lies am Computer weiter, und das Buch öffnet sich genau beim selben
Absatz. Leseposition, Lesezeichen und Statistik laufen über deine eigene Dropbox,
über Google Drive oder über beide zugleich. Mit **Moon+ Reader** wird die Position
über Dropbox abgeglichen, in beide Richtungen.

Beide Versionen nutzen denselben in Rust geschriebenen Kern. Ein Buch wird deshalb
auf jedem Gerät gleich zerlegt, und die Position stimmt auf den Absatz genau. Die
Oberfläche gibt es in sieben Sprachen: Russisch, Englisch, Deutsch, Spanisch,
Französisch, brasilianisches Portugiesisch und vereinfachtes Chinesisch. Die Bücher
können in jeder Sprache sein.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="Die Startseite auf einem Tablet: Das geöffnete Buch hängt in seiner Umlaufbahn, die anderen stehen im Regal" width="100%">
</p>

## ✨ Das Wichtigste

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Bücher</h3>
      EPUB, FB2, PDF, CBZ, HTML, TXT und Markdown, auch in einer ZIP-Datei. Cover, Reihen,
      Autoren, Tags, Bewertungen und Filter. „Öffnen mit“ aus jedem Dateimanager.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Eine Position</h3>
      Dropbox, Google Drive oder beide zugleich speichern Position, Lesezeichen und
      Statistik von allen Geräten. Orbit liest und schreibt auch die Position von
      Moon+ Reader (über Dropbox), du kannst also beide Apps nutzen.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 Das Licht deines Buchs</h3>
      Die Farben kommen vom Cover des geöffneten Buchs. Oder du wählst eine von fünf
      festen Lichtstimmungen, Tag oder Nacht, einen schwarzen Hintergrund und unter
      Android den E-Ink-Modus.
    </td>
  </tr>
</table>

## 📥 Herunterladen

Fertige Builds liegen auf der Seite
[**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).

| Plattform | Datei | Voraussetzungen |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<Version>.apk` | Android 8.0+, Smartphones und Tablets, keine Google-Dienste nötig |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<Version>.exe` | Windows 10/11 (64 Bit), keine Installation, in einen beliebigen Ordner legen |

**Android:** Kopiere die APK auf das Gerät und öffne sie (die Installation aus dieser
Quelle musst du einmal erlauben). Updates werden über die alte Version installiert,
Bibliothek und Einstellungen bleiben erhalten. Ab 0.6.0 meldet die App eine neue
Version selbst, lädt sie herunter und öffnet den Installationsdialog.

**Windows:** Starte die Datei, mehr brauchst du nicht. Das Programm hat kein
Herausgeberzertifikat, deshalb kann Windows es beim ersten Start blockieren: Klicke auf
„Weitere Informationen“, dann auf „Trotzdem ausführen“. Bücher, Positionen, Lesezeichen
und Lesestunden aus der früheren Version ziehen von selbst um, der alte Ordner bleibt,
wie er war. Im Archiv `-windows.zip` steckt dasselbe Programm mit einer kurzen Anleitung
und den Lizenzen.

## 🖼 So sieht es aus

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader.png" alt="Das Menü beim Lesen: ein Bogen aus Kapiteln unter der Seite"></td>
    <td width="50%"><img src="docs/screenshots/android-statistics.png" alt="Statistik: das Jahr als Ring aus Tagen"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: Lesen, der Kapitelbogen und deine eigene Auswahl an Schaltflächen</sub></td>
    <td align="center"><sub>Android: Statistik, das Jahr als Ring aus Tagen in den Farben der Bücher</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-settings.png" alt="Einstellungen mit Live-Beispiel"></td>
    <td width="50%"><img src="docs/screenshots/android-day.png" alt="Die Startseite im hellen Design"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: Einstellungen, jede Änderung ist sofort zu sehen</sub></td>
    <td align="center"><sub>Android: dieselbe Bibliothek bei Tag</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="Lesen unter Windows: eine Doppelseite, darunter das ganze Buch als Streifen aus Kapiteln"></td>
    <td width="50%"><img src="docs/screenshots/windows-statistics.png" alt="Statistik unter Windows: die Tage eines Monats und der Jahresring"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: Lesen, das ganze Buch liegt entlang des Horizonts</sub></td>
    <td align="center"><sub>Windows: Statistik, ein Monat in den Farben der Bücher und das Jahr als Ring</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-end.png" alt="Ein ausgelesenes Buch: Der Ring hat sich geschlossen"></td>
    <td width="50%"><img src="docs/screenshots/windows-day.png" alt="Die Bibliothek unter Windows im hellen Design"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: das Ende eines Buchs, am Horizont jeder Abend, den du damit verbracht hast</sub></td>
    <td align="center"><sub>Windows: die Bibliothek bei Tag</sub></td>
  </tr>
</table>

<sub>Die Screenshots zeigen Demobücher, die eigens dafür geschrieben wurden.</sub>

## 🧭 Was Orbit kann

<details open>
<summary><b>Android</b></summary>

- **Bibliothek:** Das geöffnete Buch hängt in seiner Umlaufbahn. Der Ring zeigt, wie
  weit du gelesen hast, und mit dem Finger darauf kommst du zu jedem Kapitel. Am
  Horizont liegt der heutige Tag: wann du gelesen hast und welches Buch. Die anderen
  Bücher stehen im Regal; tippe auf einen Buchrücken oder heb das Buch mit dem Finger
  an, und es fliegt hinauf in die Umlaufbahn. Ein Raster aus Covern gibt es auch.
- **Ordnung im Regal:** Reihen (die Bandnummer wird auch im Titel erkannt), Autoren,
  Tags, Favoriten, Bewertung, Format, Sortierung, Filter und Suche; „Öffnen mit“ für
  EPUB und FB2. Bücher, die nur in der Cloud liegen, stehen mit gestricheltem Umriss
  ebenfalls dort und werden durch Antippen geladen.
- **Lesen** in Seiten (eine, auf dem Tablet auch zwei) oder durch Scrollen; Seiten
  rollen sich, gleiten, blenden über oder wechseln sofort; Tippen an den Seiten,
  Wischen, Lautstärketasten. Kursiv- und Fettschrift sehen aus wie im Buch; tippe auf
  das Zeichen einer Fußnote, und die Anmerkung erscheint daneben.
- **Automatisches Lesen:** scrollt oder blättert mit einer Geschwindigkeit in Wörtern
  pro Minute, entweder deiner gemessenen oder einer selbst gewählten. Beim Scrollen
  wartet die App am Kapitelende, bis du den Bildschirm zu Ende gelesen hast (oder so
  viele Sekunden, wie du möchtest).
- **Die Bildschirmausrichtung** lässt sich mit einer Schaltfläche im Menü des Buchs
  und im Regal fixieren (auf dem Smartphone im Menü ⋮).
- **Licht der App:** Die Farben kommen vom Cover des geöffneten Buchs, ein anderes
  Buch ändert alles. Oder dauerhaft eine Lichtstimmung: Meer, Wald, Dämmerung,
  Flieder, Glut. Nacht, Tag oder wie im System, dazu ein schwarzer Hintergrund für
  OLED.
- **Seite:** fertige Farben (Papier, Leinen, Weiß, Beige, Schiefer, Graphit, AMOLED …)
  und eigene; die Schrift Spectral ist dabei, Systemschriften und eigene Dateien
  gehen auch (TTF/OTF); Schriftgröße, Zeilen- und Absatzabstand, Einzug der ersten
  Zeile; Ränder an den Seiten, in der Mitte der Doppelseite, oben und unten; fette
  Kapitelüberschriften; Silbentrennung für russische Texte. Eine Live-Vorschau neben
  den Einstellungen zeigt jede Änderung.
- **Bildschirmlicht:** Helligkeit mit dem Finger am linken Rand (unter null wird
  weiter abgedunkelt), warmes Licht (Blaulichtfilter), ein Modus für E-Ink-Geräte.
- **Das Menü beim Lesen** erscheint beim Tippen in die Seitenmitte: ein Bogen aus
  Kapiteln unter deinem Finger und die Schaltflächen, die du ausgewählt hast, der Rest
  unter ⋮. Kapitel, Lesezeichen, Bilder des Buchs, Suche im Text, Ersetzen von Namen
  im Text; „Zurück“ führt dorthin, wo du vor einem Sprung warst.
- **Statuszeile:** Uhr, Akku, Zeit bis zum Ende des Kapitels und des Buchs, Prozent.
- **Lesestatistik** von allen Geräten: heute, Woche, Monat, Jahr und gesamte Zeit, in
  Stunden oder in Wörtern. Das Zifferblatt des Tages, die Tagessäulen, der Jahresring
  und der Stapel ausgelesener Bücher tragen die Farben der Cover. Jeden Tag, jeden
  Monat und jedes Buch kannst du öffnen, und der Jahresring steht auch neben Woche und
  Monat. Tagesziel, Serien, Rekorde, Lesetempo, Stunden und Wochentage.
- **Die Seite eines Buchs:** eine Karte seiner Kapitel, bei jedem davon kannst du
  einsteigen (und wieder zurückkehren), Tage und Stunden mit diesem Buch und eine
  Prognose, wann du es ausgelesen haben wirst; sie lässt sich mit dem Finger ziehen.
  Solange du erst wenige eigene Tage hast, zeigt ein Beispiel, wie die Statistik
  aussehen wird.
- **Sprache der App:** Russisch, Englisch, Deutsch, Spanisch, Französisch, Portugiesisch
  (Brasilien), Chinesisch (vereinfacht) oder wie im System.
- **Einstellungen übertragen:** in eine Datei und zurück, in die Cloud und zurück.
- **Updates:** Beim Start meldet die App eine neue Version auf GitHub, lädt sie
  herunter und öffnet den Installationsdialog (die Prüfung lässt sich abschalten).

</details>

<details open>
<summary><b>Windows</b></summary>

- **Bibliothek:** Das geöffnete Buch hängt am Himmel, um es herum liegen seine Kapitel
  als Ring, und der Ring führt dich zu jedem davon. Unter dem Horizont steht das Regal:
  Je länger das Buch, desto dicker ist der Buchrücken. Zieh ein anderes Buch mit der Maus
  hinauf an den Himmel, und das ganze Fenster wechselt die Farben. Ein Raster aus Covern
  gibt es auch.
- **Ordnung im Regal:** Reihen, Autoren, Tags, Favoriten, Bewertungen, Filter und Suche.
  Bücher, die nur in der Cloud oder in deinem Bücherordner liegen, stehen mit
  gestricheltem Umriss ebenfalls dort und werden mit einem Klick geladen. Zieh eine Datei
  ins Fenster oder nimm „Öffnen mit“.
- **Lesen** in Einzel- oder Doppelseiten, mit Maus, Mausrad oder Tastatur, und die Seite
  lässt sich auch ziehen. Kursivschrift, Fußnoten direkt beim Wort, Bilder,
  Silbentrennung, Lesezeichen, Suche, Kopieren. Entlang des Horizonts liegt das ganze
  Buch, Kapitel für Kapitel, dazu die Zeit bis zum Ende des Kapitels und des Buchs.
- **Automatisches Lesen:** Wörter werden in deinem Tempo hervorgehoben, die Seiten
  blättern automatisch um. In den Leseeinstellungen kannst du ganze Zeilen auswählen.
- **Nur die Seite:** Klicke in die Mitte, um das Menü und beide Bögen auszublenden. Unten siehst du
  die Seitenzahlen im Kapitel, die Restzeit für Kapitel und Buch sowie den Lesefortschritt.
  Der Balken hebt das Kapitel hervor, der Punkt zeigt deine Position. Balken und Restzeit lassen
  sich getrennt ausblenden. Bei PDF und CBZ siehst du die Originalseitenzahlen ohne Zeitangabe.
- **Inhalt → Bilder:** Öffne ein Vorschaubild und blättere mit den Pfeiltasten. Esc führt zurück
  zur Übersicht, „Zur Stelle im Buch“ öffnet die Seite mit dem Bild.
- **Vollbild:** Beim Maximieren des Fensters oder mit F11 wird die ganze Ansicht skaliert.
  Zeilenumbrüche und Seitenzahlen bleiben gleich.
- **Eine Seite nach deinem Geschmack:** mitgelieferte Schriften und die aus deinem
  Windows, Schriftgröße, Zeilenabstand, Absätze, Seitenränder, Spaltenabstand, Silbentrennung,
  Umblättern, fünf Sorten Papier. Neben den Einstellungen steht eine Seite deines Buchs
  als Live-Vorschau.
- **Das Ende eines Buchs:** Der Ring schließt sich, am Horizont steigt jeder Abend auf,
  den du mit dem Buch verbracht hast, und daneben wartet der nächste Band.
- **Statistik** von allen Geräten: heute, Woche, Monat, Jahr und gesamte Zeit. Tage,
  Uhrzeiten, der Jahresring, alles Gelesene als Stapel in Zentimetern, eine Prognose, an
  welchem Tag du mit dem Buch fertig wirst, ein Tagesziel, Serien und Rekorde.
- **Licht des Programms:** vom Cover des geöffneten Buchs oder dauerhaft eine
  Lichtstimmung: Meer, Wald, Dämmerung, Flieder, Glut. Dunkles oder helles Design, auf
  Wunsch wie in Windows, dazu ein schwarzer Hintergrund.
- **Sprache des Programms:** dieselben sieben Sprachen oder wie in Windows; der Wechsel
  wirkt sofort.
- **Übertragen:** Positionen, Lesezeichen und Lesestunden in einer Datei.
- **Updates ab 0.9.0:** In den Einstellungen kannst du automatische Downloads von GitHub
  aktivieren. Wähle nach der Dateiprüfung „Installieren und neu starten“. Dazu sind
  Schreibrechte im Programmordner nötig. Die Suche nach Updates lässt sich abschalten.

</details>

### Buchdatei aktualisieren

Unter Windows in den Buchdetails oder unter Android im Buchmenü **Datei aktualisieren…**
wählen. Titel, Größe und Textänderungen vor dem Ersetzen prüfen. Für eine bereits
in Dropbox geänderte Datei **Dropbox prüfen** wählen. Kopien in Google Drive bleiben
unverändert. Einige Texte erscheinen noch auf Englisch.

## 🔄 Synchronisation

```mermaid
flowchart LR
    D[("☁️ Dropbox<br/>/Apps/Books")] <--> A["📱 Orbit unter Android"] <--> G[("☁️ Google Drive<br/>Ordner Orbit Reader")]
    D <--> W["💻 Orbit unter Windows"] <--> G
    D <--> M["🌙 Moon+ Reader"]
```

- **Eine Cloud genügt, du kannst aber auch beide nutzen.** Position, Lesezeichen und
  Statistik sind dann in beiden gleich; Bücher werden nicht automatisch von einer Cloud in
  die andere kopiert.
- **Position, Lesezeichen, Statistik, Reihen und Tags** liegen bei deinen Büchern: in
  Dropbox in der Datei `orbit-progress-v1.json` (der Ordner ist standardmäßig
  `/Apps/Books`); in Google Drive im Ordner „Orbit Reader“, mit einer solchen Datei für
  jedes Gerät.
- **Die Position von Moon+ Reader** läuft über dessen `.po`-Dateien im Ordner deiner
  Bücher in Dropbox, auf den Absatz genau und in beide Richtungen. Über Google Drive
  läuft sie nicht.
- **Statistik wird addiert, nie überschrieben:** Jedes Gerät führt seine eigenen
  Lesestunden, und die werden zusammengezählt. Was du offline liest, kommt mit der
  nächsten Synchronisation an, egal in welcher Reihenfolge die Geräte online gehen.
- **Auch Lesezeichen werden zusammengeführt:** Was du offline auf verschiedenen
  Geräten setzt, geht nicht verloren, und ein entferntes Lesezeichen verschwindet
  überall. Von zwei Positionen gewinnt die zuletzt gelesene.
- Unter Android wird jede Seite sofort auf dem Gerät gespeichert. Der Abgleich mit
  der Cloud läuft, wenn du die App startest oder zu ihr zurückkehrst, ein Buch öffnest
  oder schließt, die Statistik öffnest, die App verlässt oder den Bildschirm
  ausschaltest, und die App sagt dir Bescheid.

### Cloud verbinden

In der App: **Einstellungen → Cloud**. Du meldest dich nur einmal an, den Zugriff
erneuert die App selbst. Sollte die Cloud doch wieder eine Anmeldung verlangen, bieten die
Einstellungen „Neu anmelden“ an. Die Builds aus den Releases enthalten alle Schlüssel
bereits, du musst sie nicht eingeben.

- **Dropbox:** Erlaube auf der geöffneten Seite den Zugriff, kopiere den Code und füge
  ihn in die App ein. Bücher, die du in `/Apps/Books` legst, erscheinen von selbst im
  Regal.
- **Google Drive:** Wähle auf der geöffneten Seite dein Konto und erlaube den Zugriff.
  Unter Android zeigt die App zuerst einen kurzen Code: Gib ihn auf google.com/device
  ein, auf demselben Gerät oder auf einem anderen. Die Google-Play-Dienste brauchst du
  dafür nicht.

> [!NOTE]
> Google zeigt dem Programm nur, was Orbit Reader selbst in Drive hochgeladen hat. Ein
> Buch, das du über den Browser dort ablegst, erscheint nicht im Regal: Füge es in Orbit
> Reader hinzu und lade es von dort aus in Drive hoch.

<details>
<summary>Eigener Schlüssel für die Dropbox-App</summary>

Lege in der [Dropbox App Console](https://www.dropbox.com/developers/apps) eine App an
(Scoped access, Full Dropbox), aktiviere `files.metadata.read`,
`files.content.read`, `files.content.write` und trage ihren App Key ein.

</details>

### Wo die Daten unter Windows liegen

| Was | Wo |
|---|---|
| Bibliothek, Positionen, Lesezeichen, Lesestunden, Einstellungen | `Documents\Orbit Reader\Library` |
| Bücher aus der Cloud | `Documents\Orbit Reader\Books` (der Ordner lässt sich ändern) |
| Anmeldung bei Dropbox und Google | Windows-Anmeldeinformationsverwaltung |

## 🛠 Aus dem Quellcode bauen

```
core/          der Kern in Rust (orbit-core): EPUB/FB2/TXT, Positionen, Statistik,
               Dropbox und Google Drive, die Bibliothek auf dem Gerät
text/          die Texte beider Programme, ein Ordner für jede Sprache
desktop/       die Windows-App (Rust, GPUI)
android/rust/  die Schnittstelle des Kerns für Kotlin (orbit-ffi, UniFFI)
android/       die Android-App (Kotlin, Jetpack Compose)
```

Eine Position ist „Kapitel + Versatz in Zeichen“ in dem Text, den der Kern
extrahiert. Beide Versionen müssen deshalb mit demselben Kern gebaut werden. Der Test
`books::golden::extracted_text_is_frozen` schlägt fehl, wenn sich dieser Text ändert.

<details>
<summary><b>Windows</b></summary>

```powershell
cd desktop
cargo build --release --locked
```

Das Ergebnis ist `desktop\target\release\orbit-desktop.exe`. Du brauchst Rust stable
(MSVC) und das Windows SDK, in dem der Shader-Compiler `fxc.exe` steckt. Den Schlüssel
der Dropbox-App bekommt der Build über die Variable `DROPBOX_APP_KEY`; ohne sie gibst du
ihn in den Einstellungen ein. Der OAuth-Client von Google (Typ „Desktop app“) kommt aus
den Variablen `GOOGLE_CLIENT_ID` und `GOOGLE_CLIENT_SECRET`; ohne sie gibt es im Programm
kein Google Drive. Wie das Programm aufgebaut ist, steht in
[desktop/README.md](desktop/README.md) (auf Russisch).

</details>

<details>
<summary><b>Android</b></summary>

Du brauchst das Android SDK und NDK, JDK 21 und `cargo-ndk`:

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` baut eine Debug-APK nach `dist\`, `-Install -Device host:port`
installiert sie auf einem Gerät oder Emulator, `-Release` baut das signierte Release.
Der Signaturschlüssel, der Dropbox-Schlüssel und der OAuth-Client von Google kommen aus
`android\local.properties` (nicht in Git). Der Client muss zum selben
Google-Cloud-Projekt gehören wie der für Windows, aber vom Typ „TVs and Limited Input
devices“ sein; ohne ihn gibt es in der App kein Google Drive:

```properties
dropbox.appKey=...
google.deviceClientId=...
google.deviceClientSecret=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> Der Signaturschlüssel gilt für immer: Jedes Update muss damit signiert sein, sonst
> installiert Android die neue Version nicht über die alte. Bewahre eine Kopie davon
> an einem anderen Ort auf.

Um etwas ohne die echten Clouds auszuprobieren, gibt es einen lokalen Ersatz für beide:
`cargo run -p orbit-core --example mock_clouds -- <Ordner> 8787` (in einem
Debug-Build der Android-App trägst du seine Adresse in den Cloud-Einstellungen ein,
der Anmeldecode für Dropbox ist `mock-code`).

</details>

<details>
<summary><b>Eine Version veröffentlichen</b></summary>

Beide Plattformen teilen sich eine Version, `version` in der `Cargo.toml` im
Hauptverzeichnis; Android übernimmt sie von dort
(versionCode = major·10000 + minor·100 + patch).

1. `version` in `Cargo.toml` erhöhen und committen.
2. `git tag v0.7.0` und `git push origin main --tags`.

Der Workflow `.github/workflows/release.yml` baut die APK und das Windows-Programm und
erstellt ein Release mit beidem. Das Repository braucht die Secrets
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`DROPBOX_APP_KEY`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_DEVICE_CLIENT_ID`
und `GOOGLE_DEVICE_CLIENT_SECRET`. Die vier Google-Werte separat in GitHub Actions eintragen.

</details>

## ⚠️ Einschränkungen

- Passwortgeschützte PDFs, Vorlesen, DRM und komplexes CSS in EPUB werden nicht unterstützt.
- Lesezeichen und Notizen von Moon+ werden nicht übernommen, nur die Position, und das
  nur über Dropbox.
- Der Abgleich läuft, solange die App offen ist oder gerade verlassen wird; einen
  Hintergrunddienst gibt es nicht.

---

<p align="center"><sub>Gemacht für mich selbst und für alle, die auf mehr als einem Bildschirm lesen. Die verwendeten Bibliotheken stehen in <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Datenschutzerklärung</a> (auf Englisch)</sub></p>
