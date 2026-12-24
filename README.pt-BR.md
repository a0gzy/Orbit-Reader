<p align="center">
  <img src="docs/banner.en.svg" alt="Orbit Reader, um leitor de EPUB e FB2 para Android e Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=vers%C3%A3o"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=downloads"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <b>Português</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">Baixar</a></b> ·
  <a href="#-o-que-ele-faz">Recursos</a> ·
  <a href="#-sincronização">Sincronização</a> ·
  <a href="#-compilando-a-partir-do-código-fonte">Compilação</a>
</p>

---

O **Orbit Reader** é um leitor de e-books para Android e Windows. Comece um capítulo
no tablet, continue no computador, e o livro abre exatamente no mesmo parágrafo. Sua
posição, seus marcadores e suas estatísticas passam pelo seu próprio Dropbox, e com o
**Moon+ Reader** a posição é sincronizada nos dois sentidos.

As duas versões usam o mesmo núcleo, escrito em Rust. Assim, o livro é processado do
mesmo jeito em todos os dispositivos e a posição coincide até o parágrafo.

> [!NOTE]
> Por enquanto, a interface dos dois programas está em russo. Os livros podem estar em
> qualquer idioma.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="A página principal em um tablet: o livro aberto paira em sua órbita, os outros ficam na estante" width="100%">
</p>

## ✨ Destaques

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Livros</h3>
      EPUB, FB2, TXT e Markdown. Capas, séries,
      autores, tags, avaliações e filtros. “Abrir com” em qualquer gerenciador de
      arquivos.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Uma só posição</h3>
      O Dropbox guarda a posição, os marcadores e as estatísticas de todos os
      dispositivos. O Orbit também lê e grava a posição do Moon+ Reader, então dá para
      usar os dois.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 A luz do seu livro</h3>
      O app para Android tira as cores da capa do livro aberto. Ou escolha uma das
      cinco luzes fixas, dia ou noite, fundo preto ou o modo e-ink.
    </td>
  </tr>
</table>

## 📥 Baixar

Os arquivos prontos estão na página [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).
Por enquanto, a versão para Windows continua sendo a 0.4.0; o novo programa para
computador vem a seguir.

| Plataforma | Arquivo | Requisitos |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<versão>.apk` | Android 8.0+, celulares e tablets, sem serviços do Google |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | [`OrbitReader-0.4.0.exe`](https://github.com/a0gzy/Orbit-Reader/releases/tag/v0.4.0) | Windows 10/11, sem instalação, basta colocar em qualquer pasta |

**Android:** copie o APK para o dispositivo e abra-o (permita uma vez a instalação a
partir dessa fonte). As atualizações são instaladas por cima da versão antiga, e a
biblioteca e as configurações são mantidas. A partir da 0.6.0, o próprio app avisa
quando há uma versão nova, baixa o arquivo e abre o instalador.

## 🖼 Como ele é

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader.png" alt="O menu durante a leitura: um arco de capítulos embaixo da página"></td>
    <td width="50%"><img src="docs/screenshots/android-statistics.png" alt="Estatísticas: o ano como um anel de dias"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: leitura, o arco de capítulos e os botões que você escolheu</sub></td>
    <td align="center"><sub>Android: estatísticas, o ano como um anel de dias nas cores dos livros</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-settings.png" alt="Configurações com um exemplo ao vivo"></td>
    <td width="50%"><img src="docs/screenshots/android-day.png" alt="A página principal no tema claro"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android: configurações, o efeito de cada uma aparece na hora</sub></td>
    <td align="center"><sub>Android: a mesma biblioteca de dia</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-library.png" alt="A biblioteca no Windows"></td>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="Leitura no Windows"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: a biblioteca e “Continuar lendo”</sub></td>
    <td align="center"><sub>Windows: leitura em páginas duplas</sub></td>
  </tr>
</table>

<sub>As capturas de tela mostram livros de demonstração escritos para elas.</sub>

## 🧭 O que ele faz

<details open>
<summary><b>Android</b></summary>

- **Biblioteca:** o livro aberto paira em sua órbita; o anel mostra quanto você já leu,
  e deslizando o dedo por ele você chega a qualquer capítulo. No horizonte fica o dia
  de hoje: quando você leu e qual livro. Os outros livros ficam na estante; toque em
  uma lombada ou levante o livro com o dedo, e ele voa para a órbita. Também há uma
  grade de capas.
- **Ordem na estante:** séries (o número do volume também é reconhecido no título),
  autores, tags, favoritos, avaliação, formato, ordenação, filtros e busca; “Abrir
  com” para EPUB e FB2. Os livros que estão só no Dropbox também aparecem ali, com
  contorno tracejado, e são baixados com um toque.
- **Leitura** em páginas (uma, ou duas no tablet) ou com rolagem; as páginas se curvam,
  deslizam, surgem aos poucos ou trocam na hora; toques nas laterais, gestos de
  deslizar, botões de volume.
- **Leitura automática:** rola ou vira as páginas em uma velocidade em palavras por
  minuto, a sua, medida pelo app, ou uma que você definir; na rolagem, espera no fim do
  capítulo até você terminar de ler a tela (ou pelo número de segundos que você definir).
- **A orientação da tela** pode ser travada com um botão no menu do livro e na estante
  (no celular, no menu ⋮).
- **Luz do app:** as cores vêm da capa do livro aberto, e tudo muda quando você troca de
  livro. Ou uma luz fixa, sempre a mesma: mar, floresta, crepúsculo, lilás, brasas.
  Noite, dia ou conforme o sistema, e fundo preto para OLED.
- **Página:** cores prontas (papel, linho, branco, bege, ardósia, grafite, AMOLED…) e as
  suas próprias; a fonte Spectral vem com o app, e as fontes do sistema e os seus
  próprios arquivos também funcionam (TTF/OTF); tamanho da letra, espaçamento entre
  linhas e parágrafos, recuo da primeira linha; margens nas laterais, no meio da página
  dupla, em cima e embaixo; títulos de capítulo em negrito; hifenização para o russo.
  Uma página de exemplo ao lado das configurações mostra cada mudança na hora.
- **Luz da tela:** brilho com o dedo na borda esquerda (abaixo de zero, escurece ainda
  mais), luz quente (filtro de luz azul), um modo para aparelhos e-ink.
- **O menu de leitura** aparece com um toque no meio da página: um arco de capítulos
  sob o dedo e os botões que você escolheu, com o resto em ⋮. Capítulos, marcadores,
  imagens do livro, busca no texto, substituição de nomes no texto; “Voltar” leva para
  onde você estava antes de um salto.
- **Barra de status:** relógio, bateria, tempo até o fim do capítulo e do livro,
  porcentagem.
- **Estatísticas de leitura** de todos os dispositivos: hoje, semana, mês, ano e todo o
  período, em horas ou em palavras. O mostrador do dia, as colunas dos dias, o anel do
  ano e a pilha de livros terminados usam as cores das capas; qualquer dia, mês ou livro
  pode ser aberto, e o anel do ano também aparece ao lado da semana e do mês. Meta
  diária, dias seguidos de leitura, recordes, velocidade, horas e dias da semana.
- **A página do livro:** um mapa dos capítulos (dá para começar a ler por qualquer um
  deles e depois voltar), os dias e as horas com esse livro e uma previsão de quando
  você vai terminá-lo, que pode ser arrastada com o dedo. Enquanto você tem
  poucos dias registrados, um exemplo mostra como as estatísticas vão ficar.
- **Transferência das configurações** para um arquivo e de volta, para o Dropbox e de
  volta.
- **Atualizações:** ao iniciar, o app avisa se há uma versão nova no GitHub, baixa o
  arquivo e abre o instalador (a verificação pode ser desativada).

</details>

<details>
<summary><b>Windows</b></summary>

- Biblioteca, leitura em páginas simples ou duplas, os mesmos efeitos de página.
- Sumário, marcadores, busca no livro, estatísticas.
- EPUB, FB2, TXT e Markdown.
- Dropbox: baixar livros da nuvem e enviar os seus, com a mesma posição no Android e no
  Moon+.

</details>

## 🔄 Sincronização

```mermaid
flowchart LR
    A["📱 Orbit no Android"] <--> D[("☁️ Dropbox<br/>/Apps/Books")]
    W["💻 Orbit no Windows"] <--> D
    M["🌙 Moon+ Reader"] <--> D
```

- **Posição, marcadores, estatísticas, séries e tags** ficam no arquivo
  `orbit-progress-v1.json`, na pasta dos seus livros (`/Apps/Books` por padrão).
- **A posição do Moon+ Reader** passa pelos arquivos `.po` dele na mesma pasta, com
  precisão de parágrafo e nos dois sentidos.
- **As estatísticas são somadas, nunca sobrescritas:** cada dispositivo registra as
  próprias horas de leitura, e elas são somadas. O que você leu offline chega na próxima
  sincronização, não importa em que ordem os dispositivos se conectem.
- **Os marcadores também são reunidos:** os que foram criados offline em dispositivos
  diferentes não se perdem, e um marcador removido some de todos os lugares. Entre duas
  posições, vale a da leitura mais recente.
- No Android, cada página é salva na hora no dispositivo; a troca de dados com o Dropbox
  acontece quando você inicia o app ou volta a ele, abre ou fecha um livro, abre as
  estatísticas, sai do app ou desliga a tela, e o app avisa quando isso acontece.

### Conectando o Dropbox

No app: **Настройки → Войти в Dropbox** (Configurações → Entrar no Dropbox). A página do
Dropbox será aberta: permita o acesso, copie o código e cole-o no app. As versões para
Android da página Releases já trazem a chave do app do Dropbox; no Windows, ela é
informada uma vez nas configurações. Basta entrar uma vez: o app renova o acesso
sozinho. Se o Dropbox pedir o acesso de novo, as configurações mostram
«Войти заново» (entrar novamente).

<details>
<summary>Sua própria chave de app do Dropbox</summary>

Crie um app no [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), ative `files.metadata.read`, `files.content.read` e
`files.content.write` e informe a App Key dele.

</details>

### Onde ficam os dados no Windows

| O quê | Onde |
|---|---|
| Configurações, biblioteca, progresso | `Documents\Orbit Reader\Data` |
| Livros do Dropbox | `Documents\Orbit Reader\Books` (a pasta pode ser alterada) |
| Chave de acesso ao Dropbox | Gerenciador de Credenciais do Windows |

## 🛠 Compilando a partir do código-fonte

```
core/          o núcleo em Rust (orbit-core): EPUB/FB2/TXT, posições, estatísticas,
               Dropbox, a biblioteca em disco
src/           o app para Windows (Rust, eframe/egui)
android/rust/  a interface do núcleo para Kotlin (orbit-ffi, UniFFI)
android/       o app para Android (Kotlin, Jetpack Compose)
```

Uma posição é “capítulo + deslocamento em caracteres” no texto que o núcleo extrai, por
isso as duas versões precisam ser compiladas com o mesmo núcleo. O teste
`books::golden::extracted_text_is_frozen` falha quando esse texto muda.

<details>
<summary><b>Windows</b></summary>

```powershell
cargo build --release --locked
```

O resultado é `target\release\orbit-reader.exe`. É preciso ter o Rust stable (toolchain
MSVC ou GNU).

</details>

<details>
<summary><b>Android</b></summary>

É preciso ter o Android SDK e o NDK, o JDK 21 e o `cargo-ndk`:

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` gera um APK de depuração em `dist\`, `-Install -Device host:port`
instala o APK em um dispositivo ou emulador, e `-Release` gera a versão final assinada.
A chave de assinatura e a chave do Dropbox vêm de `android\local.properties` (fora do
git):

```properties
dropbox.appKey=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> A chave de assinatura é definitiva: toda atualização precisa ser assinada com ela, ou
> o Android não instala a versão nova por cima da antiga. Guarde uma cópia em outro
> lugar.

Para fazer testes sem um Dropbox de verdade, há um substituto local:
`cargo run -p orbit-core --example mock_dropbox -- <pasta> 8787` (em uma versão de
depuração do app para Android, o endereço dele é informado nas configurações do Dropbox,
e o código de acesso é `mock-code`).

</details>

<details>
<summary><b>Lançando uma versão</b></summary>

As duas plataformas compartilham uma única versão, `version` no `Cargo.toml` da raiz; o
Android a lê de lá (versionCode = major·10000 + minor·100 + patch).

1. Aumente `version` no `Cargo.toml` e faça o commit.
2. `git tag v0.6.0` e `git push origin main --tags`.

O workflow `.github/workflows/release.yml` compila o APK e cria uma release com ele (por
enquanto, o programa para Windows é lançado separadamente, e a última versão é a 0.4.0).
Para assinar o APK, o repositório precisa dos secrets `ANDROID_KEYSTORE_BASE64`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` e `DROPBOX_APP_KEY`;
`scripts\set-release-secrets.ps1` os define a partir de `android\local.properties`
(requer o `gh` conectado ao GitHub).

</details>

## ⚠️ Limitações

- Não há suporte a PDF, quadrinhos, leitura em voz alta, DRM nem CSS complexo em EPUB.
- Arquivos FB2 e TXT precisam estar em UTF-8; os antigos em windows-1251 ainda não abrem.
- Os marcadores e as notas do Moon+ não são importados, só a posição.
- A troca de dados acontece enquanto o app está aberto ou quando você sai dele; não há
  serviço em segundo plano.

---

<p align="center"><sub>Feito para mim e para todo mundo que lê em mais de uma tela. As bibliotecas usadas estão listadas em <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Política de privacidade</a> (em inglês)</sub></p>
