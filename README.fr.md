<p align="center">
  <img src="docs/hero.png" alt="Orbit Reader, un lecteur EPUB et FB2 pour Windows, tablette et téléphone" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Dernière version" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=version"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Téléchargements" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=t%C3%A9l%C3%A9chargements"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-084CCF?style=flat-square">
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
passent par votre propre Dropbox, par Google Drive ou par les deux à la fois. Avec
**Moon+ Reader**, la position est synchronisée via Dropbox, dans les deux sens.

Les deux versions reposent sur le même noyau écrit en Rust : un livre est donc
analysé de la même façon sur tous les appareils, et la position correspond au
paragraphe près. L’interface est disponible en sept langues : russe, anglais,
allemand, espagnol, français, portugais du Brésil et chinois simplifié. Les livres
peuvent être dans n’importe quelle langue.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="La page principale sur une tablette : le livre ouvert flotte dans son orbite, les autres sont rangés sur l’étagère" width="100%">
</p>

## ✨ En bref

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Les livres</h3>
      EPUB, FB2, PDF, CBZ, HTML, TXT et Markdown, aussi dans un ZIP. Couvertures, séries,
      auteurs, étiquettes, notes et filtres. « Ouvrir avec » depuis n’importe quel
      gestionnaire de fichiers.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Une seule position</h3>
      Dropbox, Google Drive ou les deux à la fois conservent la position, les signets
      et les statistiques de tous vos appareils. Orbit lit et écrit aussi la position
      de Moon+ Reader (via Dropbox) : vous pouvez utiliser les deux applications.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 La lumière de votre livre</h3>
      Les couleurs viennent de la couverture du livre ouvert. Vous pouvez aussi
      choisir l’une des cinq lumières fixes, le jour ou la nuit, un fond noir ou, sur
      Android, le mode e-ink.
    </td>
  </tr>
</table>

## 📥 Télécharger

Les versions prêtes à l’emploi se trouvent sur la page [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).

| Plateforme | Fichier | Configuration requise |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<version>.apk` | Android 8.0+, téléphones et tablettes, sans services Google |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<version>.exe` | Windows 10/11 (64 bits), sans installation, à placer dans le dossier de votre choix |

**Android :** copiez l’APK sur l’appareil et ouvrez-le (autorisez une fois
l’installation depuis cette source). Les mises à jour s’installent par-dessus
l’ancienne version, la bibliothèque et les réglages sont conservés. À partir de la
version 0.6.0, l’application signale elle-même les nouvelles versions, les télécharge
et ouvre l’installateur.

**Windows :** lancez le fichier, il n’y a rien d’autre à faire. Comme le programme n’a
pas de certificat d’éditeur, Windows peut le bloquer au premier lancement : cliquez sur
« Informations complémentaires », puis sur « Exécuter quand même ». Les livres,
positions, signets et heures de lecture de l’ancienne version sont repris
automatiquement, et l’ancien dossier reste tel quel. L’archive `-windows.zip` contient
le même programme avec un petit guide et les licences.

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
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="La lecture sur Windows : une double page et, dessous, tout le livre en une bande de chapitres"></td>
    <td width="50%"><img src="docs/screenshots/windows-statistics.png" alt="Les statistiques sur Windows : les jours d’un mois et l’anneau de l’année"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows : la lecture, tout le livre s’étend le long de l’horizon</sub></td>
    <td align="center"><sub>Windows : les statistiques, un mois aux couleurs des livres et l’année en anneau</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-end.png" alt="Un livre terminé : l’anneau s’est refermé"></td>
    <td width="50%"><img src="docs/screenshots/windows-day.png" alt="La bibliothèque sur Windows avec le thème clair"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows : la fin d’un livre et, à l’horizon, chaque soirée passée à le lire</sub></td>
    <td align="center"><sub>Windows : la bibliothèque de jour</sub></td>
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
  « Ouvrir avec » pour EPUB et FB2. Les livres qui ne sont que dans le cloud y
  figurent aussi, en pointillés, et se téléchargent d’un seul appui.
- **Lecture** par pages (une, ou deux sur tablette) ou par défilement ; les pages se
  courbent, glissent, se fondent ou changent d’un coup ; appuis sur les côtés,
  balayages, touches de volume. L’italique et le gras s’affichent comme dans le livre ;
  touchez l’appel d’une note et elle apparaît à côté.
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
- **Langue de l’application :** russe, anglais, allemand, espagnol, français, portugais
  (Brésil), chinois (simplifié) ou celle du système.
- **Transfert des réglages** vers un fichier ou depuis un fichier, vers le cloud ou
  depuis le cloud.
- **Mises à jour :** au démarrage, l’application signale une nouvelle version sur
  GitHub, la télécharge et ouvre l’installateur (la vérification peut être désactivée).

</details>

<details open>
<summary><b>Windows</b></summary>

- **Bibliothèque :** le livre ouvert flotte dans le ciel, ses chapitres forment un
  anneau autour de lui, et cet anneau vous mène à n’importe lequel d’entre eux. Sous
  l’horizon se trouve l’étagère : plus le livre est long, plus son dos est épais.
  Soulevez un autre livre vers le ciel avec la souris, et toute la fenêtre change de
  couleurs. Il y a aussi une grille de couvertures.
- **Rangement de l’étagère :** séries, auteurs, étiquettes, favoris, notes, filtres et
  recherche. Les livres qui ne sont que dans le cloud ou dans votre dossier de livres y
  figurent aussi, en pointillés, et se récupèrent d’un seul clic. Déposez un fichier dans
  la fenêtre ou passez par « Ouvrir avec ».
- **Lecture** en page simple ou double, à la souris, à la molette ou au clavier, et vous
  pouvez aussi faire glisser la page. Italique, notes de bas de page juste à côté du mot,
  images, césure, signets, recherche, copie du texte. Tout le livre s’étend le long de
  l’horizon, chapitre par chapitre, avec le temps restant jusqu’à la fin du chapitre et
  du livre.
- **Lecture automatique :** les mots sont surlignés à votre rythme et les pages tournent
  seules. Les réglages de lecture permettent de surligner des lignes entières.
- **Rien que la page :** cliquez au centre pour masquer le menu et les deux arcs. En bas de page
  figurent les pages du chapitre, le temps restant pour le chapitre et le livre et la progression totale.
  La barre met en évidence le chapitre et le point indique votre position. Vous pouvez masquer la barre
  et le temps séparément. Les PDF et CBZ gardent leur pagination d’origine sans estimation de durée.
- **Sommaire → Images :** ouvrez une miniature, puis parcourez les images avec les flèches. Échap revient
  aux miniatures et « Voir dans le livre » ouvre la page de l’image.
- **Plein écran :** agrandir la fenêtre avec le bouton de maximisation ou avec F11
  conserve les retours à la ligne et la pagination.
- **Une page à votre goût :** polices fournies et celles de votre Windows, taille des
  caractères, interligne, paragraphes, marges, espace entre colonnes, césure, façon de tourner les
  pages, cinq sortes de papier. À côté des réglages, une page de votre livre montre
  chaque changement en direct.
- **La fin d’un livre :** l’anneau se referme, chaque soirée passée avec ce livre se
  lève à l’horizon, et le tome suivant attend juste à côté.
- **Statistiques** de tous les appareils : aujourd’hui, semaine, mois, année et depuis
  le début. Jours, heures de la journée, anneau de l’année, pile de vos lectures en
  centimètres, prévision de la date à laquelle vous finirez votre livre, objectif du
  jour, séries de jours et records.
- **Lumière du programme :** celle de la couverture du livre ouvert, ou une seule, à
  demeure : mer, forêt, crépuscule, lilas, braises. Thème sombre, clair ou celui de
  Windows, et un fond noir.
- **Langue du programme :** l’une des sept mêmes langues ou celle de Windows ; le
  changement est immédiat.
- **Transfert :** positions, signets et heures de lecture dans un seul fichier.
- **Mises à jour à partir de la version 0.9.0 :** activez les téléchargements automatiques
  depuis GitHub dans les paramètres. Après vérification du fichier, choisissez « Installer
  et redémarrer ». Le dossier du programme doit être accessible en écriture. Vous pouvez
  désactiver la recherche de mises à jour.

</details>

### Mettre à jour un livre

Choisissez **Mettre à jour…** dans la fiche du livre sous Windows ou dans le menu du
livre sous Android. Vérifiez le titre, la taille et les changements du texte avant
de confirmer. Si le fichier a déjà changé dans Dropbox, choisissez **Vérifier Dropbox**.
La copie sur Google Drive reste inchangée. Certains textes restent en anglais.

## 🔄 Synchronisation

```mermaid
flowchart LR
    D[("☁️ Dropbox<br/>/Apps/Books")] <--> A["📱 Orbit sur Android"] <--> G[("☁️ Google Drive<br/>dossier Orbit Reader")]
    D <--> W["💻 Orbit sur Windows"] <--> G
    D <--> M["🌙 Moon+ Reader"]
```

- **Un seul cloud suffit, mais vous pouvez utiliser les deux.** La position, les signets
  et les statistiques y sont alors les mêmes ; les livres, eux, ne se copient pas tout
  seuls d’un cloud à l’autre.
- **Position, signets, statistiques, séries et étiquettes** sont conservés à côté des
  livres : dans Dropbox, dans le fichier `orbit-progress-v1.json` (dossier `/Apps/Books`
  par défaut) ; dans Google Drive, dans le dossier « Orbit Reader », avec un fichier de
  ce type par appareil.
- **La position de Moon+ Reader** passe par ses fichiers `.po` dans le dossier de livres
  de Dropbox, au paragraphe près et dans les deux sens. Elle ne passe pas par Google
  Drive.
- **Les statistiques s’additionnent, elles ne s’écrasent jamais :** chaque appareil
  compte ses propres heures de lecture, et le total en fait la somme. Ce que vous lisez
  hors ligne arrive à la synchronisation suivante, quel que soit l’ordre dans lequel
  les appareils se connectent.
- **Les signets s’additionnent aussi :** ceux posés hors ligne sur différents appareils
  ne sont pas perdus, et un signet supprimé disparaît partout. Entre deux positions,
  c’est la dernière lue qui l’emporte.
- Sur Android, chaque page est aussitôt enregistrée sur l’appareil ; l’échange avec
  le cloud a lieu quand vous lancez l’application ou y revenez, ouvrez ou fermez un
  livre, ouvrez les statistiques, quittez l’application ou éteignez l’écran, et
  l’application vous le signale.

### Connecter le cloud

Dans l’application : **Réglages → Cloud**. Vous ne vous connectez qu’une seule fois,
l’application renouvelle l’accès elle-même. Si Dropbox ou Google le redemande malgré
tout, les réglages proposent « Se reconnecter ». Les versions de la page Releases
contiennent déjà toutes les clés, inutile de les saisir.

- **Dropbox :** sur la page qui s’ouvre, autorisez l’accès, copiez le code et collez-le
  dans l’application. Les livres que vous mettez dans `/Apps/Books` apparaissent tout
  seuls sur l’étagère.
- **Google Drive :** sur la page qui s’ouvre, choisissez votre compte et autorisez
  l’accès. Sur Android, l’application affiche d’abord un code court : saisissez-le sur
  google.com/device, depuis le même appareil ou un autre. Les services Google Play ne
  sont pas nécessaires pour cela.

> [!NOTE]
> Google ne montre au programme que ce qu’Orbit Reader a lui-même envoyé vers Drive. Un
> livre que vous y avez déposé avec le navigateur n’apparaît pas sur l’étagère :
> ajoutez-le à Orbit Reader, puis envoyez-le vers Drive depuis le programme.

<details>
<summary>Votre propre clé d’application Dropbox</summary>

Créez une application dans la [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), activez `files.metadata.read`,
`files.content.read`, `files.content.write` et saisissez son App Key.

</details>

### Où sont conservées les données sur Windows

| Quoi | Où |
|---|---|
| Bibliothèque, positions, signets, heures de lecture, réglages | `Documents\Orbit Reader\Library` |
| Livres du cloud | `Documents\Orbit Reader\Books` (le dossier peut être changé) |
| Connexion à Dropbox et à Google | Gestionnaire d’informations d’identification Windows |

## 🛠 Compiler depuis les sources

```
core/          le noyau en Rust (orbit-core) : EPUB/FB2/TXT, positions, statistiques,
               Dropbox et Google Drive, la bibliothèque sur l’appareil
text/          les textes des deux programmes, un dossier par langue
desktop/       l’application Windows (Rust, GPUI)
android/rust/  l’interface du noyau pour Kotlin (orbit-ffi, UniFFI)
android/       l’application Android (Kotlin, Jetpack Compose)
```

Une position, c’est « chapitre + décalage en caractères » dans le texte extrait par le
noyau : les deux versions doivent donc être compilées avec le même noyau. Le test
`books::golden::extracted_text_is_frozen` échoue quand ce texte change.

<details>
<summary><b>Windows</b></summary>

```powershell
cd desktop
cargo build --release --locked
```

Le résultat est `desktop\target\release\orbit-desktop.exe`. Il faut Rust stable (MSVC)
et le SDK Windows, qui contient le compilateur de shaders `fxc.exe`. La clé de
l’application Dropbox est transmise à la compilation par la variable `DROPBOX_APP_KEY` ;
sans cette variable, la clé se saisit dans les réglages. Le client OAuth de Google (de
type « Desktop app ») vient des variables `GOOGLE_CLIENT_ID` et `GOOGLE_CLIENT_SECRET` ;
sans elles, le programme ne propose pas Google Drive. Pour savoir comment le programme
est fait, lisez [desktop/README.md](desktop/README.md) (en russe).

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
de signature, la clé Dropbox et le client OAuth de Google viennent de
`android\local.properties` (absent de git). Ce client doit appartenir au même projet
Google Cloud que celui de Windows, mais être de type « TVs and Limited Input devices » ;
sans lui, l’application ne propose pas Google Drive :

```properties
dropbox.appKey=...
google.deviceClientId=...
google.deviceClientSecret=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> La clé de signature est définitive : chaque mise à jour doit être signée avec elle,
> sinon Android n’installera pas la nouvelle version par-dessus l’ancienne. Gardez-en
> une copie ailleurs.

Pour faire des essais sans les vrais Dropbox et Google Drive, un substitut local
remplace les deux :
`cargo run -p orbit-core --example mock_clouds -- <dossier> 8787` (dans une version de
débogage de l’application Android, son adresse se saisit dans les réglages du cloud, le
code de connexion à Dropbox est `mock-code`).

</details>

<details>
<summary><b>Publier une version</b></summary>

Les deux plateformes partagent un même numéro de version, `version` dans le `Cargo.toml`
racine ; Android le reprend de là (versionCode = majeure·10000 + mineure·100 + correctif).

1. Augmentez `version` dans `Cargo.toml` et faites un commit.
2. `git tag v0.7.0` et `git push origin main --tags`.

Le workflow `.github/workflows/release.yml` compile l’APK et le programme Windows, puis
crée une release qui contient les deux. Le dépôt a besoin des secrets
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`DROPBOX_APP_KEY`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_DEVICE_CLIENT_ID`
et `GOOGLE_DEVICE_CLIENT_SECRET`. Configurez les quatre valeurs Google séparément dans GitHub Actions.

</details>

## ⚠️ Limites

- Les PDF protégés par mot de passe, la lecture à voix haute, les DRM et le CSS complexe dans
  les EPUB ne sont pas pris en charge.
- Les signets et les notes de Moon+ ne sont pas repris, seulement la position, et
  uniquement via Dropbox.
- L’échange a lieu quand l’application est ouverte ou au moment où vous la quittez ; il
  n’y a pas de service en arrière-plan.

---

<p align="center"><sub>Fait pour moi et pour tous ceux qui lisent sur plus d’un écran. Les bibliothèques utilisées sont listées dans <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Politique de confidentialité</a> (en anglais)</sub></p>
