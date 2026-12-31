<p align="center">
  <img src="docs/hero.png" alt="Orbit Reader, un lector de EPUB y FB2 para Windows, tableta y teléfono" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=versi%C3%B3n"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Descargas" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=descargas"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-084CCF?style=flat-square">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <b>Español</b> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">Descargar</a></b> ·
  <a href="#-qué-puede-hacer">Funciones</a> ·
  <a href="#-sincronización">Sincronización</a> ·
  <a href="#-compilar-desde-el-código-fuente">Compilación</a>
</p>

---

**Orbit Reader** es un lector de libros electrónicos para Android y Windows. Empieza
un capítulo en la tableta, sigue en el PC y el libro se abrirá en el mismo párrafo.
Tu posición, los marcadores y las estadísticas viajan a través de tu propio Dropbox,
de Google Drive o de ambos a la vez. Con **Moon+ Reader**, la posición se sincroniza a
través de Dropbox, en ambos sentidos.

Las dos versiones comparten un mismo núcleo escrito en Rust, así que el texto se
procesa igual en todos los dispositivos y la posición coincide hasta el párrafo. La
interfaz está disponible en siete idiomas: ruso, inglés, alemán, español, francés,
portugués de Brasil y chino simplificado. Los libros pueden estar en cualquier idioma.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="La página principal en una tableta: el libro abierto flota en su órbita y los demás están en el estante" width="100%">
</p>

## ✨ Lo principal

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Libros</h3>
      EPUB, FB2, PDF, CBZ, HTML, TXT y Markdown, también en un ZIP. Portadas, series, autores,
      etiquetas, valoraciones y filtros. «Abrir con» desde cualquier gestor
      de archivos.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Una sola posición</h3>
      Dropbox, Google Drive o ambos a la vez guardan la posición, los marcadores y las
      estadísticas de todos los dispositivos. Orbit también lee y escribe la posición de
      Moon+ Reader (a través de Dropbox), así que puedes usar las dos aplicaciones.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 La luz de tu libro</h3>
      Los colores salen de la portada del libro abierto. O elige una de las cinco luces
      fijas, día o noche, fondo negro y, en Android, el modo para tinta electrónica.
    </td>
  </tr>
</table>

## 📥 Descargar

Las versiones ya compiladas están en la página
[**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).

| Plataforma | Archivo | Requisitos |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<versión>.apk` | Android 8.0+, teléfonos y tabletas, sin servicios de Google |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<versión>.exe` | Windows 10/11 (64 bits), sin instalación, ponlo en cualquier carpeta |

**Android:** copia el APK al dispositivo y ábrelo (permite una vez la instalación
desde esa fuente). Las actualizaciones se instalan encima de la versión anterior; la
biblioteca y los ajustes se conservan. A partir de la 0.6.0, la propia aplicación te
avisa de que hay una versión nueva, la descarga y abre el instalador.

**Windows:** ejecuta el archivo, no hace falta nada más. El programa no tiene
certificado de editor, por eso Windows puede bloquearlo la primera vez: haz clic en
«Más información» y luego en «Ejecutar de todas formas». Los libros, las posiciones, los
marcadores y las horas de lectura de la versión anterior se trasladan solos; la carpeta
antigua se queda como estaba. El archivo comprimido `-windows.zip` contiene el mismo
programa con una guía breve y las licencias.

## 🖼 Qué aspecto tiene

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader.png" alt="El menú de lectura: un arco de capítulos bajo la página"></td>
    <td width="50%"><img src="docs/screenshots/android-statistics.png" alt="Estadísticas: el año como un anillo de días"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: lectura, el arco de capítulos y los botones que tú elijas</sub></td>
    <td align="center"><sub>Android: estadísticas, el año como un anillo de días con los colores de los libros</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-settings.png" alt="Ajustes con un ejemplo en vivo"></td>
    <td width="50%"><img src="docs/screenshots/android-day.png" alt="La página principal con el tema claro"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: ajustes, cada cambio se ve al instante</sub></td>
    <td align="center"><sub>Android: la misma biblioteca de día</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="Lectura en Windows: una doble página y, debajo, todo el libro como una franja de capítulos"></td>
    <td width="50%"><img src="docs/screenshots/windows-statistics.png" alt="Estadísticas en Windows: los días de un mes y el anillo del año"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: lectura, con todo el libro extendido a lo largo del horizonte</sub></td>
    <td align="center"><sub>Windows: estadísticas, un mes con los colores de los libros y el año como un anillo</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-end.png" alt="Un libro terminado: el anillo se ha cerrado"></td>
    <td width="50%"><img src="docs/screenshots/windows-day.png" alt="La biblioteca en Windows con el tema claro"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: un libro terminado y, en el horizonte, todas las noches que pasaste con él</sub></td>
    <td align="center"><sub>Windows: la biblioteca de día</sub></td>
  </tr>
</table>

<sub>Las capturas muestran libros de demostración escritos para ellas.</sub>

## 🧭 Qué puede hacer

<details open>
<summary><b>Android</b></summary>

- **Biblioteca:** el libro abierto flota en su órbita; el anillo muestra cuánto has
  leído y, si pasas el dedo por él, llegas a cualquier capítulo. En el horizonte está
  el día de hoy: cuándo has leído y qué libro. Los demás libros están en el estante;
  toca un lomo o levanta el libro con el dedo y subirá volando a la órbita. También
  hay una cuadrícula de portadas.
- **Orden en el estante:** series (el número del tomo también se reconoce en el
  título), autores, etiquetas, favoritos, valoración, formato, ordenación, filtros y
  búsqueda; «Abrir con» para EPUB y FB2. Los libros que solo están en la nube también
  aparecen ahí, con el contorno discontinuo, y se descargan con un toque.
- **Lectura** por páginas (una, o dos en una tableta) o con desplazamiento; las
  páginas se curvan, se deslizan, se funden o cambian al instante; toques en los
  lados, gestos de deslizamiento y teclas de volumen. La cursiva y la negrita se ven
  como en el libro; toca la llamada de una nota al pie y la nota aparece a su lado.
- **Lectura automática:** desplaza el texto o pasa las páginas a una velocidad en
  palabras por minuto, medida a partir de tu lectura o fijada por ti; con
  desplazamiento, espera al final del capítulo hasta que termines de leer la pantalla
  (o los segundos que quieras).
- **La orientación de la pantalla** se puede bloquear con un botón en el menú del
  libro y en el estante (en un teléfono, en el menú ⋮).
- **Luz de la aplicación:** los colores salen de la portada del libro abierto, y con
  otro libro cambia todo. O una luz fija para siempre: mar, bosque, crepúsculo, lila,
  brasas. Noche, día o como el sistema, y fondo negro para OLED.
- **Página:** colores listos para usar (papel, lino, blanco, beige, pizarra, grafito,
  AMOLED…) y los tuyos propios; la fuente Spectral viene incluida, y también sirven
  las del sistema y tus propios archivos (TTF/OTF); tamaño de letra, espacio entre
  líneas y párrafos, sangría de la primera línea; márgenes a los lados, en el centro
  de la doble página, arriba y abajo; títulos de capítulo en negrita; división de
  palabras con guion para el ruso. Junto a los ajustes, una página en vivo muestra
  cada cambio.
- **Luz de la pantalla:** brillo con el dedo en el borde izquierdo (por debajo de cero
  oscurece aún más), luz cálida (filtro de luz azul) y un modo para dispositivos de
  tinta electrónica.
- **El menú de lectura** aparece al tocar el centro de la página: un arco de capítulos
  bajo el dedo y los botones que hayas elegido; el resto está en ⋮. Capítulos,
  marcadores, imágenes del libro, búsqueda en el texto, sustitución de nombres en el
  texto; «Volver» te lleva a donde estabas antes de un salto.
- **Línea de estado:** reloj, batería, tiempo hasta el final del capítulo y del libro,
  porcentaje.
- **Estadísticas de lectura** de todos los dispositivos: hoy, semana, mes, año y desde
  el principio, en horas o en palabras. La esfera del día, las columnas de los días,
  el anillo del año y la pila de libros terminados llevan los colores de las portadas;
  se puede abrir cualquier día, mes o libro, y el anillo del año también está junto a
  la semana y el mes. Objetivo diario, rachas, récords, velocidad, horas y días de la
  semana.
- **La página de un libro:** un mapa de sus capítulos, desde cualquiera de los cuales
  puedes empezar a leer (y volver), los días y las horas con ese libro y una previsión
  de cuándo lo terminarás, que puedes arrastrar con el dedo. Mientras tengas pocos
  días de lectura, un ejemplo muestra cómo serán las estadísticas.
- **Idioma de la aplicación:** ruso, inglés, alemán, español, francés, portugués
  (Brasil), chino (simplificado) o el del sistema.
- **Exportación e importación de los ajustes** mediante un archivo o la nube.
- **Actualizaciones:** al iniciarse, la aplicación te avisa si hay una versión nueva en
  GitHub, la descarga y abre el instalador (la comprobación se puede desactivar).

</details>

<details open>
<summary><b>Windows</b></summary>

- **Biblioteca:** el libro abierto flota en el cielo, rodeado por el anillo de sus
  capítulos, que te lleva a cualquiera de ellos. Bajo el horizonte está el estante:
  cuanto más largo es un libro, más grueso es su lomo. Levanta otro libro hacia el cielo
  con el ratón y toda la ventana cambiará de colores. También hay una cuadrícula de
  portadas.
- **Orden en el estante:** series, autores, etiquetas, favoritos, valoraciones, filtros
  y búsqueda. Los libros que solo están en la nube o en tu carpeta de libros aparecen
  ahí con el contorno discontinuo, y los traes con un clic. Suelta un archivo en la
  ventana o usa «Abrir con».
- **Lectura** en página simple o doble, con el ratón, la rueda o el teclado, y también
  puedes arrastrar la página. Cursiva, notas al pie justo al lado de la palabra,
  imágenes, división de palabras con guion, marcadores, búsqueda, copia de texto. Todo
  el libro se extiende a lo largo del horizonte, capítulo a capítulo, con el tiempo que
  queda hasta el final del capítulo y del libro.
- **Lectura automática:** se resalta cada palabra a tu ritmo y las páginas pasan solas.
  En los ajustes de lectura puedes volver a resaltar líneas completas.
- **Solo la página:** haz clic en el centro para ocultar el menú y los dos arcos. Abajo verás las páginas
  del capítulo, el tiempo que queda para terminar el capítulo y el libro, y el progreso total.
  La barra resalta el capítulo y el punto marca tu posición. Puedes ocultar la barra y el tiempo
  por separado. En PDF y CBZ se muestra la numeración original sin estimación de tiempo.
- **Índice → Imágenes:** abre una miniatura y usa las flechas para ver las demás. Esc vuelve a las
  miniaturas e «Ir al lugar en el libro» abre la página con la imagen.
- **Pantalla completa:** al maximizar la ventana o pulsar F11, se amplía toda la página
  y se conservan los saltos de línea y la numeración.
- **Una página a tu gusto:** las fuentes incluidas y las de tu Windows, tamaño de letra,
  interlineado, párrafos, márgenes, espacio entre columnas, división de palabras, paso de página,
  cinco tipos de papel. Junto a los ajustes hay una página en vivo de tu libro.
- **El final de un libro:** el anillo se cierra, todas las noches que pasaste con el
  libro se alzan en el horizonte y el siguiente tomo espera al lado.
- **Estadísticas** de todos los dispositivos: hoy, semana, mes, año y desde el
  principio. Días, horas del día, el anillo del año, una pila con lo que has leído (en
  centímetros), una previsión del día en que terminarás el libro, un objetivo diario,
  rachas y récords.
- **Luz del programa:** la de la portada del libro abierto o una fija para siempre: mar,
  bosque, crepúsculo, lila, brasas. Tema oscuro, claro o como en Windows, y fondo negro.
- **Idioma del programa:** cualquiera de los mismos siete o el de Windows; cambia al
  instante.
- **Exportación e importación:** posiciones, marcadores y horas de lectura en un solo
  archivo.
- **Actualizaciones desde la versión 0.9.0:** activa las descargas automáticas de GitHub
  en los ajustes. Tras verificar el archivo, elige «Instalar y reiniciar». Se necesita
  permiso de escritura en la carpeta del programa. Puedes desactivar la comprobación.

</details>

### Actualizar el archivo de un libro

Elige **Actualizar archivo…** en los detalles del libro en Windows o en su menú en Android.
Comprueba el título, el tamaño y los cambios de texto antes de confirmar. Si ya
cambiaste el archivo en Dropbox, elige **Revisar Dropbox**. La copia de Google Drive
no cambia. Algunos textos todavía aparecen en inglés.

## 🔄 Sincronización

```mermaid
flowchart LR
    D[("☁️ Dropbox<br/>/Apps/Books")] <--> A["📱 Orbit en Android"] <--> G[("☁️ Google Drive<br/>carpeta Orbit Reader")]
    D <--> W["💻 Orbit en Windows"] <--> G
    D <--> M["🌙 Moon+ Reader"]
```

- **Basta con una nube, aunque también puedes usar las dos.** En ese caso, la posición,
  los marcadores y las estadísticas son los mismos en ambas, pero los libros no se
  copian solos de una a otra.
- **La posición, los marcadores, las estadísticas, las series y las etiquetas** se
  guardan junto a los libros: en Dropbox, en el archivo `orbit-progress-v1.json` (la
  carpeta es `/Apps/Books` por defecto); en Google Drive, en la carpeta «Orbit Reader»,
  con un archivo de ese tipo por cada dispositivo.
- **La posición de Moon+ Reader** pasa por sus archivos `.po` en la carpeta de libros de
  Dropbox, con precisión de párrafo y en ambos sentidos. Por Google Drive no pasa.
- **Las estadísticas se suman, nunca se sobrescriben:** cada dispositivo lleva la
  cuenta de sus horas de lectura, y el total es la suma de todas. Lo que lees sin
  conexión llega con la siguiente sincronización, sea cual sea el orden en que se
  conecten los dispositivos.
- **Los marcadores también se suman:** los que pones sin conexión en distintos
  dispositivos no se pierden, y el que quitas desaparece en todas partes. Entre dos
  posiciones gana la última leída.
- En Android, cada página se guarda al momento en el dispositivo; el intercambio con
  la nube se hace al iniciar la aplicación o volver a ella, al abrir o cerrar un libro,
  al abrir las estadísticas, al salir de la aplicación o al apagar la pantalla, y la
  aplicación te lo indica.

### Conectar la nube

En la aplicación: **Ajustes → Nube**. Basta con iniciar sesión una sola vez: la
aplicación renueva el acceso por su cuenta. Si aun así Dropbox o Google vuelven a
pedirlo, en los ajustes aparece «Iniciar sesión de nuevo». Las versiones de Releases ya
incluyen todas las claves, así que no hace falta introducirlas.

- **Dropbox:** en la página que se abre, permite el acceso, copia el código y pégalo en
  la aplicación. Los libros que pongas en `/Apps/Books` aparecerán solos en el estante.
- **Google Drive:** en la página que se abre, elige tu cuenta y permite el acceso. En
  Android, la aplicación muestra antes un código corto: introdúcelo en
  google.com/device, en el mismo dispositivo o en otro. Para eso no hacen falta los
  servicios de Google Play.

> [!NOTE]
> Google solo muestra al programa lo que el propio Orbit Reader ha subido a Drive. Un
> libro que hayas puesto allí desde el navegador no aparecerá en el estante: añádelo al
> programa y súbelo a Drive desde ahí.

<details>
<summary>Tu propia clave de aplicación de Dropbox</summary>

Crea una aplicación en la [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), activa `files.metadata.read`,
`files.content.read`, `files.content.write` e introduce su App Key.

</details>

### Dónde se guardan los datos en Windows

| Qué | Dónde |
|---|---|
| Biblioteca, posiciones, marcadores, horas de lectura, ajustes | `Documents\Orbit Reader\Library` |
| Libros de la nube | `Documents\Orbit Reader\Books` (la carpeta se puede cambiar) |
| Inicio de sesión en Dropbox y Google | Administrador de credenciales de Windows |

## 🛠 Compilar desde el código fuente

```
core/          el núcleo en Rust (orbit-core): EPUB/FB2/TXT, posiciones, estadísticas,
               Dropbox y Google Drive, la biblioteca en el dispositivo
text/          los textos de ambos programas, una carpeta por idioma
desktop/       la aplicación de Windows (Rust, GPUI)
android/rust/  la interfaz del núcleo para Kotlin (orbit-ffi, UniFFI)
android/       la aplicación de Android (Kotlin, Jetpack Compose)
```

Una posición es «capítulo + desplazamiento en caracteres» dentro del texto que extrae
el núcleo, así que ambas versiones deben compilarse con el mismo núcleo. La prueba
`books::golden::extracted_text_is_frozen` falla cuando ese texto cambia.

<details>
<summary><b>Windows</b></summary>

```powershell
cd desktop
cargo build --release --locked
```

El resultado es `desktop\target\release\orbit-desktop.exe`. Necesitas Rust estable
(MSVC) y el SDK de Windows, que incluye el compilador de shaders `fxc.exe`. La clave de
la aplicación de Dropbox se pasa a la compilación mediante la variable
`DROPBOX_APP_KEY`; sin ella, la clave se introduce en los ajustes. El cliente OAuth de
Google (de tipo «Desktop app») se toma de las variables `GOOGLE_CLIENT_ID` y
`GOOGLE_CLIENT_SECRET`; sin ellas, el programa no ofrece Google Drive. En
[desktop/README.md](desktop/README.md) se explica cómo está hecho el programa (en ruso).

</details>

<details>
<summary><b>Android</b></summary>

Necesitas el SDK y el NDK de Android, JDK 21 y `cargo-ndk`:

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` compila un APK de depuración en `dist\`,
`-Install -Device host:port` lo instala en un dispositivo o emulador y `-Release`
compila la versión firmada. La clave de firma, la de Dropbox y el cliente OAuth de
Google se toman de `android\local.properties` (no está en git). Ese cliente debe ser del
mismo proyecto de Google Cloud que el de Windows, pero de tipo «TVs and Limited Input
devices»; sin él, la aplicación no ofrece Google Drive:

```properties
dropbox.appKey=...
google.deviceClientId=...
google.deviceClientSecret=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> La clave de firma es para siempre: cada actualización debe ir firmada con ella; si
> no, Android no instalará la versión nueva sobre la anterior. Guarda una copia en otro
> lugar.

Para hacer pruebas sin Dropbox ni Google Drive reales hay un sustituto local de ambos:
`cargo run -p orbit-core --example mock_clouds -- <carpeta> 8787` (en una compilación
de depuración de la aplicación de Android, su dirección se introduce en los ajustes de
la nube; el código de inicio de sesión de Dropbox es `mock-code`).

</details>

<details>
<summary><b>Publicar una versión</b></summary>

Las dos plataformas comparten una sola versión, `version` en el `Cargo.toml` raíz;
Android la toma de ahí (versionCode = mayor·10000 + menor·100 + parche).

1. Incrementa `version` en `Cargo.toml` y haz un commit.
2. `git tag v0.7.0` y `git push origin main --tags`.

El workflow `.github/workflows/release.yml` compila el APK y el programa de Windows y
crea una release con ambos. El repositorio necesita los secretos
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`DROPBOX_APP_KEY`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_DEVICE_CLIENT_ID`
y `GOOGLE_DEVICE_CLIENT_SECRET`. Configura los cuatro valores de Google por separado en GitHub Actions.

</details>

## ⚠️ Limitaciones

- No se admiten PDF con contraseña, lectura en voz alta, DRM ni CSS complejo en EPUB.
- Los marcadores y las notas de Moon+ no se importan, solo la posición, y solo a través
  de Dropbox.
- El intercambio funciona mientras la aplicación está abierta o al salir de ella; no
  hay ningún servicio en segundo plano.

---

<p align="center"><sub>Hecho para mí y para todos los que leen en más de una pantalla. Las bibliotecas utilizadas figuran en <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Política de privacidad</a> (en inglés)</sub></p>
