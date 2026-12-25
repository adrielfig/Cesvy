<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

一款轻量美观的 Windows 剪贴板管理器，支持预览、搜索和依次粘贴。

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <b>简体中文</b> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>

<img src="../assets/preview/zh-CN.png" width="820" alt="Cesvy 窗口">

**[下载](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## 功能

- **你复制的一切。** 带格式的文本、链接、图片和文件，支持搜索和固定。保留多少条由你决定，最多 10,000 条。
- **留下什么由你决定。** 可以在几天后删除旧内容、忽略所选程序，或暂停一段时间。已固定的内容始终保留。你还可以设置文本和图片的大小上限。
- **按空格键预览。** PDF 页面、图片、视频、可播放的音频、代码、Markdown、文件夹，以及其他任何文件的图标，并显示名称、路径、大小、日期以及时长、尺寸、作者等其他已知信息。
- **依次粘贴。** 把多个条目加入队列，每按一次快捷键就粘贴下一项。也可以让复制的内容自动加入队列。
- **Windows+V。** Cesvy 可以取代 Windows 的剪贴板历史记录。
- **随你所好。** 六种主题、从极简到完整的四种模式、75% 到 200% 的大小、自定义快捷键，窗口可在鼠标处、屏幕中央、任意边缘或上次的位置打开。
- **加密。** 历史记录保存在你的电脑上，只有你的 Windows 用户能打开。设置密码后，只有输入密码才能打开。
- **导出和导入。** 可以把历史保存为普通的文本和图片文件，也可以保存为一个带密码的文件，用于备份或转移到其他电脑。
- **轻量。** 一个小程序，无需安装。在你复制内容或按下快捷键之前，它什么也不做。它只在查找新版本时联网：每天一次，或在你按下按钮时。
- **始终最新。** Cesvy 会自动安装新版本，检查文件是否完整，并在你不使用它时打开新版本。可以在设置中关闭。
- **绝不保留密码。** 来自密码管理器和身份验证器的内容不会显示也不会保存，并且没有任何选项可以更改这一点。Ctrl+V 仍可粘贴。
- **8 种语言。** 英语、德语、西班牙语、法语、葡萄牙语、中文、日语和韩语。

<img src="../assets/themes.png" width="820" alt="六种主题">

## 开始使用

1. 下载[最新版本](https://github.com/adrielfig/Cesvy/releases/latest)，放到单独的文件夹中：大多数电脑用 `Cesvy.exe`，32 位 Windows 用 `Cesvy-x86.exe`，ARM 处理器（如 Snapdragon）的电脑用 `Cesvy-arm64.exe`。
2. 打开它。一个简单的设置向导会询问主题、历史大小、密码等选项。图标会出现在时钟旁的系统托盘中。
3. 按 **Ctrl+Alt+V**，选择一项，然后按 Enter。

<img src="../assets/setup/zh-CN.png" width="820" alt="Cesvy 的三步设置">

适用于 Windows 10 和 11。x64 和 x86 版本已在 Windows 10 上测试，ARM64 版本只通过了自动测试。程序没有签名，首次运行时 Windows 可能会显示警告。设置保存在 `cesvy.ini` 中，历史记录保存在 `history` 文件夹中，都在程序旁边。文本或图片的大小上限最高可设为 500 MB，x86 版本为 64 MB。

## 按键

| 按键 | 作用 |
| --- | --- |
| `Ctrl+Alt+V` | 打开 Cesvy |
| `Ctrl+Alt+B` | 粘贴队列中的下一项 |
| `Enter`, `Shift+Enter` | 粘贴，或不带格式粘贴 |
| `Space` | 预览 |
| `Ctrl+Enter`, `Ctrl+Click` | 加入或移出队列 |
| `Ctrl+1` … `Ctrl+9` | 粘贴前九项之一 |
| `Ctrl+P`, `Delete` | 固定，或删除 |
| `Tab` | 切换标签 |
| `Ctrl+,` | 设置 |

## 如何识别密码

- 复制内容的程序、其窗口标题或网站属于已知的密码管理器或身份验证器，例如 Bitwarden、1Password、KeePass 或 Authy。
- 内容来自浏览器扩展或浏览器自身的页面。Chrome、Edge、Brave 等会说明复制内容的来源。所有扩展都会被排除，因为无法得知哪些扩展保存密码。Vivaldi 自身的窗口也算作扩展，因此从其地址栏和设置中只保留网址。
- 程序自己把内容标记为私密。
- 浏览器不说明页面来源（例如 Firefox），而文本看起来像生成的密码或登录验证码。这只是推测：可能会漏掉其他文本，也识别不出由普通单词组成的密码。

从其他地方（例如文本文件）复制的密码会像普通文本一样保留。

## 历史如何受到保护

- 每一项都使用 AES-256-GCM 加密。密钥是随机生成的，由 Windows 只为你的用户保管，并结合 Cesvy 自己的一个秘密值。
- 没有密码时，这可以阻止其他用户、其他电脑，以及只会请求 Windows 打开文件的程序。专门为读取 Cesvy 而编写、并以你的用户身份运行的程序仍可能读取。设置密码后，没有密码就无法打开这些文件。Cesvy 打开并解锁期间，密钥保存在它的内存中。
- 新文件完整写入磁盘后，才会取代旧文件。密钥和设置都有第二份副本。
- 忘记的密码无法找回。要重新开始，请关闭 Cesvy 并删除 `history` 文件夹。
- 重装 Windows 后或在其他电脑上，`history` 文件夹无法打开。请事先导出为受保护的文件。

## Windows+V

在设置中点按“打开 Cesvy”的按钮，然后按 Windows+V。Cesvy 会通过当前用户的注册表让 Windows 释放 Windows+V，并重新启动任务栏和打开的文件夹。选择其他按键后，它会还给 Windows。删除 Cesvy 之前请先这样做，否则 Windows+V 将不起作用。

## 性能

| 状态 | CPU（单核） | 专用内存 | 工作集 |
| --- | ---: | ---: | ---: |
| 等待中，打开之前 | 0.000% | 1.7 MB | 0.1 MB |
| 等待中，打开并关闭之后 | 0.000% | 4.7 MB | 1.2 MB |

1.0.0 版，在 Intel Core i5-2400 和 Windows 10 上每种状态测量 10 秒。预览文件后可能会占用最多约 10 MB。查找新版本后会多占用约 2.5 MB。要自行测量，请使用 PowerShell 7：

```powershell
.\scripts\benchmark.ps1
```

## 从源码构建

需要 [Rust](https://rustup.rs) 1.95 或更新版本，以及 Visual Studio C++ 生成工具。

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

程序生成在 `target\release\cesvy.exe`。要添加语言，请编辑 `src/i18n.rs`；要添加主题，请编辑 `src/theme.rs`。编译器会指出缺少的内容。

## 许可证

[MIT](../LICENSE)：可自由使用、修改、分享和销售，只需保留版权声明。
