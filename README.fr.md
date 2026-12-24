<p align="center">
  <img src="docs/banner.en.svg" alt="Orbit Reader, un lecteur EPUB et FB2 pour Android et Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Dernière version" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=version"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Téléchargements" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=t%C3%A9l%C3%A9chargements"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.de.md">Deutsch</a> · <b>Français</b> · <a href="README.pt-BR.md">Português</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">Télécharger</a></b> ·
  <a href="#-fonctionnalités">Fonctionnalités</a> ·
  <a href="#-synchronisation">Synchronisation</a> ·
  <a href="#-compiler-depuis-les-sources">Compilation</a>
</p>

---

**Orbit Reader** est un lecteur de livres numériques pour Android et Windows.
Commencez un chapitre sur la tablette, continuez sur l’ordinateur : le livre s’ouvre
exactement au même paragraphe. Votre position, vos signets et vos statistiques
passent par votre propre Dropbox, et avec **Moon+ Reader** la position est
synchronisée dans les deux sens.

Les deux versions reposent sur le même noyau écrit en Rust : un livre est donc
analysé de la même façon sur tous les appareils, et la position correspond au
paragraphe près.

> [!NOTE]
> L’interface des deux programmes est en russe pour l’instant. Les livres peuvent
> être dans n’importe quelle langue.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="La page principale sur une tablette : le livre ouvert flotte dans son orbite, les autres sont rangés sur l’étagère" width="100%">
</p>

## ✨ En bref

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Les livres</h3>
      EPUB, FB2, TXT et Markdown. Couvertures, séries,
      auteurs, étiquettes, notes et filtres. « Ouvrir avec » depuis n’importe quel
      gestionnaire de fichiers.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Une seule position</h3>
      Dropbox conserve la position, les signets et les statistiques de tous vos
      appareils. Orbit lit et écrit aussi la position de Moon+ Reader : vous pouvez
      utiliser les deux.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 La lumière de votre livre</h3>
      L’application Android prend les couleurs de la couverture du livre ouvert. Vous
      pouvez aussi choisir l’une des cinq lumières fixes, de jour ou de nuit, un fond
      noir ou le mode e-ink.
    </td>
  </tr>
</table>

## 📥 Télécharger

Les versions prêtes à l’emploi se trouvent sur la page [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).
Windows en reste à la version 0.4.0 pour le moment ; le nouveau programme pour
ordinateur sortira ensuite.

| Plateforme | Fichier | Configuration requise |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<version>.apk` | Android 8.0+, téléphones et tablettes, sans services Google |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | [`OrbitReader-0.4.0.exe`](https://github.com/a0gzy/Orbit-Reader/releases/tag/v0.4.0) | Windows 10/11, sans installation, à placer dans le dossier de votre choix |

**Android :** copiez l’APK sur l’appareil et ouvrez-le (autorisez une fois
l’installation depuis cette source). Les mises à jour s’installent par-dessus
l’ancienne version, la bibliothèque et les réglages sont conservés. À partir de la
version 0.6.0, l’application signale elle-même les nouvelles versions, les télécharge
et ouvre l’installateur.

## 🖼 Aperçu

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader.png" alt="Le menu de lecture : un arc de chapitres sous la page"></td>
    <td width="50%"><img src="docs/screenshots/android-statistics.png" alt="Statistiques : l’année en anneau de jours"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android : la lecture, l’arc des chapitres et les boutons que vous avez choisis</sub></td>
    <td align="center"><sub>Android : les statistiques, l’année en anneau de jours aux couleurs des livres</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-settings.png" alt="Les réglages avec un exemple en direct"></td>
    <td width="50%"><img src="docs/screenshots/android-day.png" alt="La page principale avec le thème clair"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android : les réglages, l’effet de chacun se voit aussitôt</sub></td>
    <td align="center"><sub>Android : la même bibliothèque de jour</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-library.png" alt="La bibliothèque sur Windows"></td>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="La lecture sur Windows"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows : la bibliothèque et « Continuer la lecture »</sub></td>
    <td align="center"><sub>Windows : la lecture en double page</sub></td>
  </tr>
</table>

<sub>Les captures d’écran montrent des livres de démonstration écrits pour l’occasion.</sub>

## 🧭 Fonctionnalités

<details open>
<summary><b>Android</b></summary>

- **Bibliothèque :** le livre ouvert flotte dans son orbite, l’anneau montre où vous
  en êtes, et en y glissant le doigt vous atteignez n’importe quel chapitre. À
  l’horizon s’étend la journée en cours : quand vous avez lu, et quel livre. Les
  autres livres sont rangés sur l’étagère ; touchez un dos ou soulevez le livre du
  doigt, et il s’envole vers l’orbite. Il y a aussi une grille de couvertures.
- **Rangement de l’étagère :** séries (le numéro du tome est aussi repéré dans le
  titre), auteurs, étiquettes, favoris, note, format, tri, filtres et recherche ;
  « Ouvrir avec » pour EPUB et FB2. Les livres qui ne sont que dans Dropbox y
  figurent aussi, en pointillés, et se téléchargent d’un seul appui.
- **Lecture** par pages (une, ou deux sur tablette) ou par défilement ; les pages se
  courbent, glissent, se fondent ou changent d’un coup ; appuis sur les côtés,
  balayages, touches de volume.
- **Lecture automatique :** fait défiler le texte ou tourne les pages à une vitesse en
  mots par minute, mesurée sur votre lecture ou fixée par vous ; en défilement, elle
  attend à la fin d’un chapitre que vous ayez fini de lire l’écran (ou le nombre de
  secondes de votre choix).
- **L’orientation de l’écran** se verrouille avec un bouton dans le menu du livre et
  sur l’étagère (sur téléphone, dans le menu ⋮).
- **Lumière de l’application :** les couleurs viennent de la couverture du livre
  ouvert, un autre livre change tout. Ou bien une seule lumière, à demeure : mer,
  forêt, crépuscule, lilas, braises. Nuit, jour ou comme le système, et un fond noir
  pour les écrans OLED.
- **Page :** couleurs prêtes à l’emploi (papier, lin, blanc, beige, ardoise, graphite,
  AMOLED…) ou les vôtres ; la police Spectral est fournie, celles du système et vos
  propres fichiers fonctionnent aussi (TTF/OTF) ; taille des caractères, interligne,
  espacement des paragraphes, retrait de première ligne ; marges sur les côtés, au
  milieu de la double page, en haut et en bas ; titres de chapitre en gras ; césure
  pour le russe. À côté des réglages, une page d’exemple montre chaque
  changement en direct.
- **Lumière de l’écran :** luminosité en glissant le doigt sur le bord gauche (sous
  zéro, l’écran s’assombrit encore), lumière chaude (filtre anti-lumière bleue), mode
  pour les appareils e-ink.
- **Le menu de lecture** apparaît d’un appui au milieu de la page : un arc de chapitres
  sous le doigt et les boutons que vous avez choisis, le reste sous ⋮. Chapitres,
  signets, images du livre, recherche dans le texte, remplacement de noms dans le
  texte ; « Retour » vous ramène là où vous étiez avant un saut.
- **Barre d’état :** heure, batterie, temps restant jusqu’à la fin du chapitre et du
  livre, pourcentage.
- **Statistiques de lecture** de tous les appareils : aujourd’hui, semaine, mois, année
  et depuis le début, en heures ou en mots. Le cadran de la journée, les colonnes des
  jours, l’anneau de l’année et la pile des livres terminés portent les couleurs des
  couvertures ; chaque jour, mois ou livre peut s’ouvrir, et l’anneau de l’année reste
  aussi à côté de la semaine et du mois. Objectif du jour, séries de jours, records,
  vitesse, heures et jours de la semaine.
- **La page d’un livre :** une carte de ses chapitres (commencez à lire à partir de
  n’importe lequel, puis revenez), les jours et les heures passés avec ce livre, et une
  prévision de la date à laquelle vous le finirez, que vous pouvez déplacer du doigt.
  Tant que vous n’avez que quelques jours de lecture, un exemple montre à quoi
  ressembleront les statistiques.
- **Transfert des réglages** vers un fichier ou depuis un fichier, vers Dropbox ou
  depuis Dropbox.
- **Mises à jour :** au démarrage, l’application signale une nouvelle version sur
  GitHub, la télécharge et ouvre l’installateur (la vérification peut être désactivée).

</details>

<details>
<summary><b>Windows</b></summary>

- Bibliothèque, lecture en page simple ou double, mêmes effets de page.
- Table des matières, signets, recherche dans le livre, statistiques.
- EPUB, FB2, TXT et Markdown.
- Dropbox : récupération des livres depuis le cloud et envoi des vôtres, position
  commune avec Android et Moon+.

</details>

## 🔄 Synchronisation

```mermaid
flowchart LR
    A["📱 Orbit sur Android"] <--> D[("☁️ Dropbox<br/>/Apps/Books")]
    W["💻 Orbit sur Windows"] <--> D
    M["🌙 Moon+ Reader"] <--> D
```

- **Position, signets, statistiques, séries et étiquettes** sont conservés dans le
  fichier `orbit-progress-v1.json`, dans le dossier de vos livres (`/Apps/Books` par
  défaut).
- **La position de Moon+ Reader** passe par ses fichiers `.po` dans le même dossier, au
  paragraphe près et dans les deux sens.
- **Les statistiques s’additionnent, elles ne s’écrasent jamais :** chaque appareil
  compte ses propres heures de lecture, et le total en fait la somme. Ce que vous lisez
  hors ligne arrive à la synchronisation suivante, quel que soit l’ordre dans lequel
  les appareils se connectent.
- **Les signets s’additionnent aussi :** ceux posés hors ligne sur différents appareils
  ne sont pas perdus, et un signet supprimé disparaît partout. Entre deux positions,
  c’est la dernière lue qui l’emporte.
- Sur Android, chaque page est aussitôt enregistrée sur l’appareil ; l’échange avec
  Dropbox a lieu quand vous lancez l’application ou y revenez, ouvrez ou fermez un
  livre, ouvrez les statistiques, quittez l’application ou éteignez l’écran, et
  l’application vous le signale.

### Connecter Dropbox

Dans l’application : **Настройки → Войти в Dropbox** (Réglages → Se connecter à
Dropbox). La page de Dropbox s’ouvre : autorisez l’accès, copiez le code et collez-le
dans l’application. Les versions Android de la page Releases contiennent déjà la clé de
l’application Dropbox ; sur Windows, on la saisit une fois dans les réglages. Vous ne
vous connectez qu’une seule fois, l’application renouvelle l’accès elle-même. Si Dropbox
le redemande malgré tout, les réglages proposent «Войти заново» (se reconnecter).

<details>
<summary>Votre propre clé d’application Dropbox</summary>

Créez une application dans la [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), activez `files.metadata.read`,
`files.content.read`, `files.content.write` et saisissez son App Key.

</details>

### Où sont conservées les données sur Windows

| Quoi | Où |
|---|---|
| Réglages, bibliothèque, progression | `Documents\Orbit Reader\Data` |
| Livres de Dropbox | `Documents\Orbit Reader\Books` (le dossier peut être changé) |
| Clé d’accès à Dropbox | Gestionnaire d’informations d’identification Windows |

## 🛠 Compiler depuis les sources

```
core/          le noyau en Rust (orbit-core) : EPUB/FB2/TXT, positions, statistiques,
               Dropbox, la bibliothèque sur disque
src/           l’application Windows (Rust, eframe/egui)
android/rust/  l’interface du noyau pour Kotlin (orbit-ffi, UniFFI)
android/       l’application Android (Kotlin, Jetpack Compose)
```

Une position, c’est « chapitre + décalage en caractères » dans le texte extrait par le
noyau : les deux versions doivent donc être compilées avec le même noyau. Le test
`books::golden::extracted_text_is_frozen` échoue quand ce texte change.

<details>
<summary><b>Windows</b></summary>

```powershell
cargo build --release --locked
```

Le résultat est `target\release\orbit-reader.exe`. Il faut Rust stable (toolchain MSVC
ou GNU).

</details>

<details>
<summary><b>Android</b></summary>

Il faut le SDK et le NDK Android, JDK 21 et `cargo-ndk` :

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` compile un APK de débogage dans `dist\`, `-Install -Device host:port`
l’installe sur un appareil ou un émulateur, `-Release` compile la version signée. La clé
de signature et la clé Dropbox viennent de `android\local.properties` (absent de git) :

```properties
dropbox.appKey=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> La clé de signature est définitive : chaque mise à jour doit être signée avec elle,
> sinon Android n’installera pas la nouvelle version par-dessus l’ancienne. Gardez-en
> une copie ailleurs.

Pour faire des essais sans le vrai Dropbox, il existe un substitut local :
`cargo run -p orbit-core --example mock_dropbox -- <dossier> 8787` (dans une version de
débogage de l’application Android, son adresse se saisit dans les réglages Dropbox, le
code de connexion est `mock-code`).

</details>

<details>
<summary><b>Publier une version</b></summary>

Les deux plateformes partagent un même numéro de version, `version` dans le `Cargo.toml`
racine ; Android le reprend de là (versionCode = majeure·10000 + mineure·100 + correctif).

1. Augmentez `version` dans `Cargo.toml` et faites un commit.
2. `git tag v0.6.0` et `git push origin main --tags`.

Le workflow `.github/workflows/release.yml` compile l’APK et crée une release qui le
contient (le programme Windows est publié à part pour l’instant, sa dernière version est
la 0.4.0). Pour signer l’APK, le dépôt a besoin des secrets `ANDROID_KEYSTORE_BASE64`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` et `DROPBOX_APP_KEY` ;
`scripts\set-release-secrets.ps1` les définit à partir de `android\local.properties`
(il faut `gh` connecté à GitHub).

</details>

## ⚠️ Limites

- Les PDF, les bandes dessinées, la lecture à voix haute, les DRM et le CSS complexe dans
  les EPUB ne sont pas pris en charge.
- Les fichiers FB2 et TXT doivent être en UTF-8 ; les anciens fichiers en windows-1251 ne s’ouvrent pas encore.
- Les signets et les notes de Moon+ ne sont pas repris, seulement la position.
- L’échange a lieu quand l’application est ouverte ou au moment où vous la quittez ; il
  n’y a pas de service en arrière-plan.

---

<p align="center"><sub>Fait pour moi et pour tous ceux qui lisent sur plus d’un écran. Les bibliothèques utilisées sont listées dans <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Politique de confidentialité</a> (en anglais)</sub></p>
