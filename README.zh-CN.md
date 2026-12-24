<p align="center">
  <img src="docs/hero.png" alt="Orbit Reader，适用于 Windows、平板和手机的 EPUB、FB2 阅读器" width="100%">
</p>

<p align="center">
  <a href="https://github.com/a0gzy/Orbit-Reader/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/a0gzy/Orbit-Reader?style=flat-square&color=2F6652&label=%E7%89%88%E6%9C%AC"></a>
  <a href="https://github.com/a0gzy/Orbit-Reader/releases"><img alt="下载量" src="https://img.shields.io/github/downloads/a0gzy/Orbit-Reader/total?style=flat-square&color=2F6652&label=%E4%B8%8B%E8%BD%BD%E9%87%8F"></a>
  <img alt="Android 8.0+" src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Kotlin" src="https://img.shields.io/badge/UI-Kotlin%20%C2%B7%20Compose-7F52FF?style=flat-square&logo=kotlin&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-084CCF?style=flat-square">
</p>

<p align="center">
  <a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.es.md">Español</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <b>简体中文</b>
</p>

<p align="center">
  <b><a href="https://github.com/a0gzy/Orbit-Reader/releases/latest">下载</a></b> ·
  <a href="#-功能">功能</a> ·
  <a href="#-同步">同步</a> ·
  <a href="#-从源码构建">构建</a>
</p>

---

**Orbit Reader** 是一款适用于 Android 和 Windows 的电子书阅读器。在平板上开始读一章，换到电脑上接着读，书会直接打开到同一段。阅读位置、书签和统计通过你自己的 Dropbox 传递，与 **Moon+ Reader** 之间则双向同步阅读位置。

两个版本共用一个用 Rust 编写的核心，每台设备解析书籍的方式完全相同，因此阅读位置可以精确到段落。

> [!NOTE]
> 两个程序的界面目前都只有俄语。书籍本身可以是任何语言。

<p align="center">
  <img src="docs/screenshots/android-library.png" alt="平板上的主页：打开的书悬在轨道中，其他书立在书架上" width="100%">
</p>

## ✨ 亮点

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>📚 书籍</h3>
      支持 EPUB、FB2、TXT 和 Markdown，也支持装在 ZIP 里的书。有封面、系列、作者、标签、评分和筛选。可以从任何文件管理器用“打开方式”打开书籍。
    </td>
    <td width="33%" valign="top">
      <h3>🔄 同一个位置</h3>
      Dropbox 保存所有设备的阅读位置、书签和统计。Orbit 也能读写 Moon+ Reader 的阅读位置，两个应用可以一起用。
    </td>
    <td width="33%" valign="top">
      <h3>🎨 来自书的光色</h3>
      配色取自当前打开的书的封面。你也可以从五种固定光色中选一种，选择白天或夜间、纯黑背景，在 Android 上还有电子墨水屏模式。
    </td>
  </tr>
</table>

## 📥 下载

构建好的版本在 [**Releases**](https://github.com/a0gzy/Orbit-Reader/releases/latest) 页面。

| 平台 | 文件 | 要求 |
|---|---|---|
| <img src="https://img.shields.io/badge/-Android-3DDC84?style=flat-square&logo=android&logoColor=white" alt=""> | `OrbitReader-<版本>.apk` | Android 8.0+，手机和平板均可，不需要 Google 服务 |
| <img src="https://img.shields.io/badge/-Windows-0078D4?style=flat-square&logo=windows&logoColor=white" alt=""> | `OrbitReader-<版本>.exe` | Windows 10/11（64 位），无需安装，放进任意文件夹即可 |

**Android**：把 APK 复制到设备上并打开（首次需要允许从该来源安装应用）。更新时直接覆盖旧版本，书库和设置都会保留。从 0.6.0 开始，应用会自己提示有新版本，下载后打开安装程序。

**Windows**：直接运行这个文件就行，不需要其他东西。程序没有发布者证书，所以第一次运行时可能会被 Windows 拦下，这时点“更多信息”，再点“仍要运行”。旧版本里的书籍、阅读位置、书签和阅读时长会自动搬过来，旧文件夹保持原样。压缩包 `-windows.zip` 里是同一个程序，另附简短说明和许可证。

## 🖼 界面预览

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-reader.png" alt="阅读时的菜单：页面下方的章节弧线"></td>
    <td width="50%"><img src="docs/screenshots/android-statistics.png" alt="统计：由每一天组成的年度圆环"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android：阅读、章节弧线和你自选的按钮</sub></td>
    <td align="center"><sub>Android：统计，由每一天组成的年度圆环，颜色取自书籍</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/android-settings.png" alt="带实时示例的设置"></td>
    <td width="50%"><img src="docs/screenshots/android-day.png" alt="浅色主题下的主页"></td>
  </tr>
  <tr>
    <td align="center"><sub>Android：设置，每项改动立即可见</sub></td>
    <td align="center"><sub>Android：白天的同一个书库</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-reader.png" alt="在 Windows 上阅读：双页，下方的长条是按章节展开的整本书"></td>
    <td width="50%"><img src="docs/screenshots/windows-statistics.png" alt="Windows 上的统计：一个月中的每一天和年度圆环"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows：阅读，整本书沿着地平线铺开</sub></td>
    <td align="center"><sub>Windows：统计，用书籍颜色呈现的一个月，以及年度圆环</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/windows-end.png" alt="读完的书：圆环已经合拢"></td>
    <td width="50%"><img src="docs/screenshots/windows-day.png" alt="Windows 上的书库，浅色主题"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows：读完一本书，地平线上是读它的每个晚上</sub></td>
    <td align="center"><sub>Windows：白天的书库</sub></td>
  </tr>
</table>

<sub>截图中的书是专门为截图编写的演示书籍。</sub>

## 🧭 功能

<details open>
<summary><b>Android</b></summary>

- **书库**：打开的书悬在轨道中，圆环显示已读进度，手指沿着圆环滑动可以到达任意一章。地平线上是今天的记录：你在什么时候读了哪本书。其他书立在书架上，点一下书脊，或者用手指把书拿起来，它就会飞进轨道。也可以用封面网格显示。
- **书架整理**：系列（也能从书名中识别卷号）、作者、标签、收藏、评分、格式、排序、筛选和搜索；支持用“打开方式”打开 EPUB 和 FB2。只存放在 Dropbox 里的书也在书架上，用虚线轮廓表示，点一下即可下载。
- **阅读**方式有翻页（单页，平板上可双页）和滚动；翻页效果有卷页、滑动、淡入淡出和直接切换；可以点按两侧、滑动或按音量键翻页。斜体和粗体与书中一致；点一下脚注标记，注释就会显示在旁边。
- **自动阅读**：按每分钟词数自动滚动或翻页，速度可以采用实测的你的阅读速度，也可以自己设定；滚动时会在章末停下，等你读完这一屏（或者等待你设定的秒数）。
- **屏幕方向**可以用书籍菜单里和书架上的按钮锁定（手机上在 ⋮ 菜单中）。
- **应用的光色**：颜色取自当前打开的书的封面，换一本书，整个界面随之改变。也可以固定用一种：海洋、森林、暮色、丁香、余烬。可选夜间、白天或跟随系统，还有适合 OLED 屏幕的纯黑背景。
- **页面**：有现成的配色（纸张、亚麻、白色、米色、板岩、石墨、AMOLED……），也可以自定义；应用自带 Spectral 字体，也能使用系统字体和你自己的字体文件（TTF/OTF）；可调字号、行距、段距和首行缩进；可调左右两侧、双页中缝以及上下的边距；章节标题可加粗；支持俄语断字。设置旁边有一个实时页面，每项改动都能看到。
- **屏幕光线**：用手指在左边缘调节亮度（低于零时会进一步变暗），暖光（蓝光过滤），以及适合电子墨水屏设备的模式。
- **阅读菜单**：点一下页面中央即可打开，里面有可用手指滑动的章节弧线和你选好的按钮，其余的在 ⋮ 里。包括章节、书签、书中图片、正文搜索和正文人名替换；“返回”会带你回到跳转之前的位置。
- **状态栏**：时钟、电量、读完本章和全书的剩余时间、百分比。
- **阅读统计**汇总所有设备的数据：今天、本周、本月、今年和全部时间，按小时或词数显示。一天的表盘、每日的柱形、年度圆环和由读完的书摞成的书堆，都用封面的颜色呈现；任意一天、一个月或一本书都可以点开，在周和月的视图旁也能看到年度圆环。还有每日目标、连续阅读天数、纪录、速度、时段和星期分布。
- **书籍页面**：有章节地图，可以从任意一章开始读（也能再回来）；有这本书的阅读天数和小时数；还有预计读完的时间，可以用手指拖动。在你自己的阅读天数还不多时，会用示例展示统计的样子。
- **迁移设置**：可以导出到文件或 Dropbox，也可以再导入回来。
- **更新**：启动时，应用会提示 GitHub 上的新版本，下载后打开安装程序（可以关闭检查）。

</details>

<details open>
<summary><b>Windows</b></summary>

- **书库**：打开的书悬在天空中，周围是由章节组成的圆环，通过圆环可以到达任意一章。地平线下面是书架，书越长，书脊就越厚。用鼠标把另一本书拖到天空中，整个窗口的颜色就会随之改变。也可以用封面网格显示。
- **书架整理**：系列、作者、标签、收藏、评分、筛选和搜索。只存放在 Dropbox 或你的书籍文件夹里的书也在书架上，用虚线轮廓表示，点一下就能取过来。可以把文件拖进窗口，也可以用“打开方式”打开。
- **阅读**可以单页或双页显示，用鼠标、滚轮或键盘翻页，也可以直接拖动书页。支持斜体，脚注就显示在词语旁边，还有图片、断字、书签、搜索和复制。整本书按章节沿着地平线铺开，旁边是读完本章和全书的剩余时间。
- **自动阅读**：一道光按你自己的速度（每分钟词数）逐行移动，并自动翻页。
- **只留页面**：点一下页面中央，就只剩下正文。
- **合你心意的页面**：可以用程序自带的字体，也能用你 Windows 里的字体；可调字号、行距、段落样式、正文宽度、断字和翻页效果，还有五种纸张。设置旁边有一个实时页面，显示的就是你的书。
- **读完一本书**：圆环合拢，你读这本书的每个晚上都在地平线上升起，下一卷就在旁边等着。
- **统计**汇总所有设备的数据：今天、本周、本月、今年和全部时间。可以看到每天和一天中各个时段的阅读情况、年度圆环、已读内容摞成的书堆（高度以厘米计）、预计读完的日期、每日目标、连续阅读天数和纪录。
- **程序的光色**：颜色取自当前打开的书的封面，也可以固定用一种：海洋、森林、暮色、丁香、余烬。可选深色主题、浅色主题或跟随 Windows，还有纯黑背景。
- **迁移**：一个文件就能带走阅读位置、书签和阅读时长。
- **更新**：程序会提示 GitHub 上的新版本（可以关闭检查）。

</details>

## 🔄 同步

```mermaid
flowchart LR
    A["📱 Android 版 Orbit"] <--> D[("☁️ Dropbox<br/>/Apps/Books")]
    W["💻 Windows 版 Orbit"] <--> D
    M["🌙 Moon+ Reader"] <--> D
```

- **阅读位置、书签、统计、系列和标签**保存在书籍文件夹（默认为 `/Apps/Books`）中的 `orbit-progress-v1.json` 文件里。
- **Moon+ Reader 的阅读位置**通过同一文件夹中它的 `.po` 文件双向同步，精确到段落。
- **统计只会累加，不会覆盖**：每台设备各自记录阅读时长，再汇总到一起。离线时读的内容会在下次同步时补上，设备以什么顺序联网都可以。
- **书签同样会合并**：在不同设备上离线添加的书签不会丢失，删除的书签会在所有设备上消失。阅读位置有多个时，以最后阅读的为准。
- 在 Android 上，每一页都会立即保存到设备；启动或返回应用、打开或关闭书籍、打开统计、离开应用或关闭屏幕时，会与 Dropbox 同步，应用也会给出提示。

### 连接 Dropbox

在应用中打开 **Настройки → Войти в Dropbox**（设置 → 登录 Dropbox）。随后会打开 Dropbox 页面：允许访问，复制授权码，再粘贴到应用里。Releases 中的版本已经内置 Dropbox 应用的密钥，不需要输入。只需登录一次，应用会自动续期访问权限。如果 Dropbox 再次要求授权，设置中会出现 «Войти заново»（重新登录）。

<details>
<summary>使用自己的 Dropbox 应用密钥</summary>

在 [Dropbox App Console](https://www.dropbox.com/developers/apps) 中创建一个应用（Scoped access，Full Dropbox），启用 `files.metadata.read`、`files.content.read`、`files.content.write`，然后填入它的 App Key。

</details>

### Windows 上的数据存放位置

| 内容 | 位置 |
|---|---|
| 书库、阅读位置、书签、阅读时长、设置 | `Documents\Orbit Reader\Library` |
| 来自 Dropbox 的书籍 | `Documents\Orbit Reader\Books`（文件夹可以更改） |
| Dropbox 登录信息 | Windows 凭据管理器 |

## 🛠 从源码构建

```
core/          Rust 核心 (orbit-core)：EPUB/FB2/TXT、阅读位置、统计、
               Dropbox、磁盘上的书库
desktop/       Windows 应用 (Rust, GPUI)
android/rust/  供 Kotlin 使用的核心接口 (orbit-ffi, UniFFI)
android/       Android 应用 (Kotlin, Jetpack Compose)
```

阅读位置就是核心所提取文本中的“章节 + 字符偏移量”，因此两个版本必须使用同一个核心构建。如果提取的文本发生变化，测试 `books::golden::extracted_text_is_frozen` 就会失败。

<details>
<summary><b>Windows</b></summary>

```powershell
cd desktop
cargo build --release --locked
```

构建结果是 `desktop\target\release\orbit-desktop.exe`。需要 Rust stable（MSVC）和 Windows SDK，着色器编译器 `fxc.exe` 就在 SDK 里。构建时通过环境变量 `DROPBOX_APP_KEY` 传入 Dropbox 应用的密钥；不传入的话，就要在设置里输入密钥。程序的内部结构写在 [desktop/README.md](desktop/README.md) 里（俄语）。

</details>

<details>
<summary><b>Android</b></summary>

需要 Android SDK 和 NDK、JDK 21 以及 `cargo-ndk`：

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
```

`android\build.ps1` 会把调试版 APK 构建到 `dist\`，`-Install -Device host:port` 会把它安装到设备或模拟器上，`-Release` 会构建已签名的发布版。签名密钥和 Dropbox 密钥取自 `android\local.properties`（不在 git 中）：

```properties
dropbox.appKey=...
signing.storeFile=C:/path/to/release.jks
signing.storePassword=...
signing.keyAlias=...
```

> [!IMPORTANT]
> 签名密钥要一直使用同一个：每次更新都必须用它签名，否则 Android 不会用新版本覆盖旧版本。请在别处另存一份副本。

如果想在没有真实 Dropbox 的情况下测试，可以使用本地替代服务：`cargo run -p orbit-core --example mock_dropbox -- <文件夹> 8787`（在 Android 调试版的 Dropbox 设置里输入它的地址，授权码是 `mock-code`）。

</details>

<details>
<summary><b>发布版本</b></summary>

两个平台共用一个版本号，即根目录 `Cargo.toml` 中的 `version`；Android 也从那里读取（versionCode = 主版本号·10000 + 次版本号·100 + 修订号）。

1. 提高 `Cargo.toml` 中的 `version` 并提交。
2. 执行 `git tag v0.7.0` 和 `git push origin main --tags`。

工作流 `.github/workflows/release.yml` 会构建 APK 和 Windows 程序，并用它们创建发布。要给 APK 签名，仓库需要设置 secrets：`ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS` 和 `DROPBOX_APP_KEY`；`scripts\set-release-secrets.ps1` 会根据 `android\local.properties` 设置它们（需要已登录 GitHub 的 `gh`）。

</details>

## ⚠️ 限制

- 不支持 PDF、漫画、朗读、DRM 和 EPUB 中的复杂 CSS。
- 不会导入 Moon+ 的书签和笔记，只同步阅读位置。
- 只在应用打开或正在离开应用时同步，没有后台服务。

---

<p align="center"><sub>为自己而做，也为每一个在不止一块屏幕上阅读的人而做。所用的库列在 <a href="CREDITS.md">CREDITS.md</a> 中。<br><a href="PRIVACY.md#in-english">隐私政策</a>（英文）</sub></p>
