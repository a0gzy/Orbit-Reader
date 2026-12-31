<p align="center">
  <img src="docs/hero.png" alt="Orbit Reader, um leitor de EPUB e FB2 para Windows, tablet e celular" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=vers%C3%A3o"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=downloads"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-084CCF?style=flat-square">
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
posição, seus marcadores e suas estatísticas passam pelo seu próprio Dropbox, pelo
Google Drive ou pelos dois ao mesmo tempo. Com o **Moon+ Reader**, a posição é
sincronizada pelo Dropbox, nos dois sentidos.

As duas versões usam o mesmo núcleo, escrito em Rust. Assim, o livro é processado do
mesmo jeito em todos os dispositivos e a posição coincide até o parágrafo. A interface
está disponível em sete idiomas: russo, inglês, alemão, espanhol, francês, português do
Brasil e chinês simplificado. Os livros podem estar em qualquer idioma.

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="A página principal em um tablet: o livro aberto paira em sua órbita, os outros ficam na estante" width="100%">
</p>

## ✨ Destaques

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 Livros</h3>
      EPUB, FB2, PDF, CBZ, HTML, TXT e Markdown, também em um ZIP. Capas, séries, autores,
      tags, avaliações e filtros. “Abrir com” em qualquer gerenciador de
      arquivos.
    </td>
    <td width="33%" valign="top">
      <h3>🔄 Uma só posição</h3>
      O Dropbox, o Google Drive ou os dois ao mesmo tempo guardam a posição, os
      marcadores e as estatísticas de todos os dispositivos. O Orbit também lê e grava a
      posição do Moon+ Reader (pelo Dropbox), então dá para usar os dois apps.
    </td>
    <td width="33%" valign="top">
      <h3>🎨 A luz do seu livro</h3>
      As cores vêm da capa do livro aberto. Ou escolha uma das cinco luzes fixas, dia
      ou noite, fundo preto e, no Android, o modo e-ink.
    </td>
  </tr>
</table>

## 📥 Baixar

Os arquivos prontos estão na página [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest).

| Plataforma | Arquivo | Requisitos |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<versão>.apk` | Android 8.0+, celulares e tablets, sem serviços do Google |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<versão>.exe` | Windows 10/11 (64 bits), sem instalação, basta colocar em qualquer pasta |

**Android:** copie o APK para o dispositivo e abra-o (permita uma vez a instalação a
partir dessa fonte). As atualizações são instaladas por cima da versão antiga, e a
biblioteca e as configurações são mantidas. A partir da 0.6.0, o próprio app avisa
quando há uma versão nova, baixa o arquivo e abre o instalador.

**Windows:** execute o arquivo e pronto, não é preciso mais nada. O programa não tem um
certificado digital de desenvolvedor, então o Windows pode bloqueá-lo na primeira vez:
clique em “Mais informações” e depois em “Executar assim mesmo”. Os livros, as posições,
os marcadores e as horas de leitura da versão anterior passam sozinhos para a nova, e a
pasta antiga fica como estava. O arquivo `-windows.zip` traz o mesmo programa com um
pequeno guia e as licenças.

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
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="Leitura no Windows: uma página dupla e, embaixo dela, o livro inteiro como uma faixa de capítulos"></td>
    <td width="50%"><img src="docs/screenshots/windows-statistics.png" alt="Estatísticas no Windows: os dias de um mês e o anel do ano"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: leitura, o livro inteiro se estende ao longo do horizonte</sub></td>
    <td align="center"><sub>Windows: estatísticas, um mês nas cores dos livros e o ano como um anel</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-end.png" alt="Um livro terminado: o anel se fechou"></td>
    <td width="50%"><img src="docs/screenshots/windows-day.png" alt="A biblioteca no Windows com o tema claro"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows: o fim de um livro e, no horizonte, todas as noites que você passou com ele</sub></td>
    <td align="center"><sub>Windows: a biblioteca de dia</sub></td>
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
  com” para EPUB e FB2. Os livros que estão só na nuvem também aparecem ali, com
  contorno tracejado, e são baixados com um toque.
- **Leitura** em páginas (uma, ou duas no tablet) ou com rolagem; as páginas se curvam,
  deslizam, surgem aos poucos ou trocam na hora; toques nas laterais, gestos de
  deslizar, botões de volume. Itálico e negrito aparecem como no livro; toque no sinal
  de uma nota de rodapé e ela aparece ao lado.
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
- **Idioma do app:** russo, inglês, alemão, espanhol, francês, português (Brasil), chinês
  (simplificado) ou o do sistema.
- **Transferência das configurações** para um arquivo e de volta, para a nuvem e de
  volta.
- **Atualizações:** ao iniciar, o app avisa se há uma versão nova no GitHub, baixa o
  arquivo e abre o instalador (a verificação pode ser desativada).

</details>

<details open>
<summary><b>Windows</b></summary>

- **Biblioteca:** o livro aberto paira no céu, com os capítulos em um anel à sua volta, e
  pelo anel você chega a qualquer um deles. Abaixo do horizonte fica a estante: quanto
  mais longo o livro, mais grossa a lombada. Levante outro livro para o céu com o mouse,
  e a janela inteira muda de cor. Também há uma grade de capas.
- **Ordem na estante:** séries, autores, tags, favoritos, avaliações, filtros e busca. Os
  livros que estão só na nuvem ou na sua pasta de livros aparecem ali com contorno
  tracejado, e basta um clique para trazê-los. Arraste um arquivo para a janela ou use
  “Abrir com”.
- **Leitura** em páginas simples ou duplas, com o mouse, a rodinha ou o teclado, e também
  dá para arrastar a página. Itálico, notas de rodapé bem ao lado da palavra, imagens,
  hifenização, marcadores, busca, cópia de texto. O livro inteiro se estende ao longo do
  horizonte, capítulo por capítulo, com o tempo que falta até o fim do capítulo e do
  livro.
- **Leitura automática:** as palavras são destacadas no seu ritmo e as páginas viram
  sozinhas. Nas configurações de leitura, você pode voltar a destacar linhas inteiras.
- **Só a página:** clique no meio para ocultar o menu e os dois arcos. O rodapé mostra as páginas do capítulo,
  o tempo que falta para terminar o capítulo e o livro e o progresso total. A barra destaca o capítulo
  e o ponto marca sua posição. Você pode ocultar a barra e o tempo separadamente. Em PDF e CBZ aparece
  a numeração original das páginas, sem estimativa de tempo.
- **Sumário → Imagens:** abra uma miniatura e use as setas para percorrer as imagens. Esc volta às
  miniaturas e “Ir ao local no livro” abre a página da imagem.
- **Tela cheia:** ao maximizar a janela ou pressionar F11, a página aumenta por inteiro.
  As quebras de linha e os números das páginas permanecem iguais.
- **Uma página do seu jeito:** as fontes que vêm com o programa e as do seu Windows,
  tamanho da letra, espaçamento entre linhas, parágrafos, margens, espaço entre colunas, hifenização,
  virada de página, cinco tipos de papel. Ao lado das configurações, uma página do seu
  livro mostra cada mudança na hora.
- **O fim de um livro:** o anel se fecha, todas as noites que você passou com o livro
  surgem no horizonte, e o próximo volume espera ao lado.
- **Estatísticas** de todos os dispositivos: hoje, semana, mês, ano e todo o período. Os
  dias, as horas do dia, o anel do ano, a pilha do que você já leu (em centímetros), uma
  previsão do dia em que você vai terminar o livro, meta diária, dias seguidos de leitura
  e recordes.
- **Luz do programa:** vem da capa do livro aberto ou é uma luz fixa, sempre a mesma: mar,
  floresta, crepúsculo, lilás, brasas. Tema escuro, claro ou conforme o Windows, e fundo
  preto.
- **Idioma do programa:** qualquer um dos mesmos sete ou o do Windows; muda na hora.
- **Transferência:** posições, marcadores e horas de leitura em um só arquivo.
- **Atualizações a partir da versão 0.9.0:** ative os downloads automáticos do GitHub nas
  configurações. Após a verificação do arquivo, escolha “Instalar e reiniciar”. É preciso
  ter permissão de gravação na pasta do programa. Você pode desativar a busca por atualizações.

</details>

### Atualizar um livro

Escolha **Atualizar arquivo…** nos detalhes do livro no Windows ou no menu do livro no Android.
Confira o título, o tamanho e as mudanças no texto antes de confirmar. Se já trocou
o arquivo no Dropbox, escolha **Verificar Dropbox**. A cópia no Google Drive permanece
inalterada. Alguns textos ainda aparecem em inglês.

## 🔄 Sincronização

```mermaid
flowchart LR
    D[("☁️ Dropbox<br/>/Apps/Books")] <--> A["📱 Orbit no Android"] <--> G[("☁️ Google Drive<br/>pasta Orbit Reader")]
    D <--> W["💻 Orbit no Windows"] <--> G
    D <--> M["🌙 Moon+ Reader"]
```

- **Uma nuvem já basta, mas você pode usar as duas.** Nesse caso, a posição, os
  marcadores e as estatísticas são os mesmos em ambas; os livros, porém, não passam
  sozinhos de uma para a outra.
- **Posição, marcadores, estatísticas, séries e tags** ficam junto com os livros: no
  Dropbox, no arquivo `orbit-progress-v1.json` (a pasta é `/Apps/Books` por padrão); no
  Google Drive, na pasta “Orbit Reader”, com um arquivo desse tipo para cada dispositivo.
- **A posição do Moon+ Reader** passa pelos arquivos `.po` dele na pasta de livros do
  Dropbox, com precisão de parágrafo e nos dois sentidos. Pelo Google Drive ela não
  passa.
- **As estatísticas são somadas, nunca sobrescritas:** cada dispositivo registra as
  próprias horas de leitura, e elas são somadas. O que você leu offline chega na próxima
  sincronização, não importa em que ordem os dispositivos se conectem.
- **Os marcadores também são reunidos:** os que foram criados offline em dispositivos
  diferentes não se perdem, e um marcador removido some de todos os lugares. Entre duas
  posições, vale a da leitura mais recente.
- No Android, cada página é salva na hora no dispositivo; a troca de dados com a nuvem
  acontece quando você inicia o app ou volta a ele, abre ou fecha um livro, abre as
  estatísticas, sai do app ou desliga a tela, e o app avisa quando isso acontece.

### Conectando a nuvem

No app: **Configurações → Nuvem**. Basta entrar uma vez: o app renova o acesso sozinho.
Se mesmo assim o Dropbox ou o Google pedir que você entre outra vez, as configurações
mostram “Entrar de novo”. As versões da página Releases já trazem todas as chaves, então
não é preciso informá-las.

- **Dropbox:** na página que se abre, permita o acesso, copie o código e cole-o no app.
  Os livros que você colocar em `/Apps/Books` vão aparecer sozinhos na estante.
- **Google Drive:** na página que se abre, escolha sua conta e permita o acesso. No
  Android, o app mostra antes um código curto: digite-o em google.com/device, no mesmo
  dispositivo ou em outro. Para isso, não é preciso ter o Google Play Services.

> [!NOTE]
> O Google só mostra ao programa o que o próprio Orbit Reader enviou para o Drive. Um
> livro que você colocou lá pelo navegador não aparece na estante: adicione-o ao Orbit
> Reader e envie-o para o Drive pelo próprio programa.

<details>
<summary>Sua própria chave de app do Dropbox</summary>

Crie um app no [Dropbox App Console](https://www.dropbox.com/developers/apps)
(Scoped access, Full Dropbox), ative `files.metadata.read`, `files.content.read` e
`files.content.write` e informe a App Key dele.

</details>

### Onde ficam os dados no Windows

| O quê | Onde |
|---|---|
| Biblioteca, posições, marcadores, horas de leitura, configurações | `Documents\Orbit Reader\Library` |
| Livros da nuvem | `Documents\Orbit Reader\Books` (a pasta pode ser alterada) |
| Acesso ao Dropbox e ao Google | Gerenciador de Credenciais do Windows |

## 🛠 Compilando a partir do código-fonte

```
core/          o núcleo em Rust (orbit-core): EPUB/FB2/TXT, posições, estatísticas,
               Dropbox e Google Drive, a biblioteca no dispositivo
text/          os textos dos dois programas, uma pasta por idioma
desktop/       o app para Windows (Rust, GPUI)
android/rust/  a interface do núcleo para Kotlin (orbit-ffi, UniFFI)
android/       o app para Android (Kotlin, Jetpack Compose)
```

Uma posição é “capítulo + deslocamento em caracteres” no texto que o núcleo extrai, por
isso as duas versões precisam ser compiladas com o mesmo núcleo. O teste
`books::golden::extracted_text_is_frozen` falha quando esse texto muda.

<details>
<summary><b>Windows</b></summary>

```powershell
cd desktop
cargo build --release --locked
```

O resultado é `desktop\target\release\orbit-desktop.exe`. É preciso ter o Rust stable
(MSVC) e o Windows SDK, que traz o compilador de shaders `fxc.exe`. A chave do app do
Dropbox é passada para a compilação pela variável `DROPBOX_APP_KEY`; sem ela, a chave é
informada nas configurações. O cliente OAuth do Google (do tipo “Desktop app”) vem das
variáveis `GOOGLE_CLIENT_ID` e `GOOGLE_CLIENT_SECRET`; sem elas, o programa não oferece o
Google Drive. O [desktop/README.md](desktop/README.md) (em russo) conta como o programa é
feito por dentro.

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
A chave de assinatura, a chave do Dropbox e o cliente OAuth do Google vêm de
`android\local.properties` (fora do git). Esse cliente precisa ser do mesmo projeto do
Google Cloud que o do Windows, mas do tipo “TVs and Limited Input devices”; sem ele, o
app não oferece o Google Drive:

```properties
dropbox.appKey=...
google.deviceClientId=...
google.deviceClientSecret=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> A chave de assinatura é definitiva: toda atualização precisa ser assinada com ela, ou
> o Android não instala a versão nova por cima da antiga. Guarde uma cópia em outro
> lugar.

Para testes sem Dropbox nem Google Drive de verdade, há um substituto local dos dois:
`cargo run -p orbit-core --example mock_clouds -- <pasta> 8787` (em uma versão de
depuração do app para Android, o endereço dele é informado nas configurações da nuvem,
e o código de acesso do Dropbox é `mock-code`).

</details>

<details>
<summary><b>Lançando uma versão</b></summary>

As duas plataformas compartilham uma única versão, `version` no `Cargo.toml` da raiz; o
Android a lê de lá (versionCode = major·10000 + minor·100 + patch).

1. Aumente `version` no `Cargo.toml` e faça o commit.
2. `git tag v0.7.0` e `git push origin main --tags`.

O workflow `.github/workflows/release.yml` compila o APK e o programa para Windows e
cria uma release com os dois. O repositório precisa dos secrets
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
`DROPBOX_APP_KEY`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_DEVICE_CLIENT_ID`
e `GOOGLE_DEVICE_CLIENT_SECRET`. Configure os quatro valores do Google separadamente no GitHub Actions.

</details>

## ⚠️ Limitações

- Não há suporte a PDF com senha, leitura em voz alta, DRM nem CSS complexo em EPUB.
- Os marcadores e as notas do Moon+ não são importados, só a posição, e só pelo Dropbox.
- A troca de dados acontece enquanto o app está aberto ou quando você sai dele; não há
  serviço em segundo plano.

---

<p align="center"><sub>Feito para mim e para todo mundo que lê em mais de uma tela. As bibliotecas usadas estão listadas em <a href="CREDITS.md">CREDITS.md</a>.<br><a href="PRIVACY.md#in-english">Política de privacidade</a> (em inglês)</sub></p>
