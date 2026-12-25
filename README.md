<div align="center">

<img src="assets/cesvy.png" width="96" alt="">

# Cesvy

A light and beautiful clipboard manager for Windows, with previews, search and pasting in order.

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](LICENSE)

<b>English</b> · <a href="docs/README.de.md">Deutsch</a> · <a href="docs/README.es.md">Español</a> · <a href="docs/README.fr.md">Français</a> · <a href="docs/README.pt-BR.md">Português (Brasil)</a> · <a href="docs/README.zh-CN.md">简体中文</a> · <a href="docs/README.ja.md">日本語</a> · <a href="docs/README.ko.md">한국어</a>

<img src="assets/preview/en.png" width="820" alt="The Cesvy window">

**[Download](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## Features

- **Everything you copy.** Text with its formatting, links, images and files, with search and pinned items. You choose how many it keeps, up to 10,000.
- **You decide what stays.** Delete old items after some days, ignore the programs you choose, or pause for a while. Pinned items always stay. You choose how large a text or an image can be.
- **Preview with the space key.** PDF pages, images, videos, songs you can play, code, Markdown, folders and the icon of any other file, with its name, path, size, dates and what else is known about it, such as the length, the dimensions or the author.
- **Paste in order.** Queue several items and paste the next one with each press of a shortcut. Or let everything you copy join the queue.
- **Windows+V.** Cesvy can take the place of the clipboard history of Windows.
- **Yours.** Six themes, four modes from Minimal to Full, any size from 75% to 200%, your own shortcuts, and a window that opens at the mouse, in the center, at any edge or where you left it.
- **Encrypted.** The history stays on your PC, and only your Windows user can open it. Add a password, and it opens only after you type it.
- **Export and import.** Save the history as usual text and image files, or as one file with a password to keep as a backup or take to another PC.
- **Light.** One small program, with nothing to install. It does nothing until you copy something or press a shortcut. It goes online only to look for a new version, once a day or when you press the button.
- **Always up to date.** Cesvy installs new versions by itself, checks that they arrived whole, and opens them when you are not using it. You can turn this off in the settings.
- **Never your passwords.** What comes from password managers and authenticators is not shown or saved, and there is no setting to change that. Ctrl+V still pastes it.
- **8 languages.** English, German, Spanish, French, Portuguese, Chinese, Japanese and Korean.

<img src="assets/themes.png" width="820" alt="The six themes">

## Getting started

1. Get the [latest release](https://github.com/adrielfig/Cesvy/releases/latest) and put it in a folder of its own: `Cesvy.exe` for most PCs, `Cesvy-x86.exe` for 32-bit Windows or `Cesvy-arm64.exe` for PCs with an ARM processor, such as Snapdragon.
2. Open it. A small setup asks for the theme, the size of the history, a password and more. Its icon appears in the system tray, next to the clock.
3. Press **Ctrl+Alt+V**, choose an item and press Enter.

<img src="assets/setup/en.png" width="820" alt="The setup of Cesvy, in three steps">

Made for Windows 10 and 11. The x64 and x86 versions were tested on Windows 10, and the ARM64 one only by automatic tests. The program is not signed, so Windows may show a warning the first time. Settings are in `cesvy.ini` and the history in the `history` folder, both beside the program. The limits for the size of a text or an image go up to 500 MB, or 64 MB in the x86 version.

## Keys

| Key | What it does |
| --- | --- |
| `Ctrl+Alt+V` | Open Cesvy |
| `Ctrl+Alt+B` | Paste the next item in the queue |
| `Enter`, `Shift+Enter` | Paste, or paste without formatting |
| `Space` | Preview |
| `Ctrl+Enter`, `Ctrl+Click` | Add to the queue or take out |
| `Ctrl+1` … `Ctrl+9` | Paste one of the first nine items |
| `Ctrl+P`, `Delete` | Pin, or delete |
| `Tab` | Change the tab |
| `Ctrl+,` | Settings |

## How passwords are recognized

- The app that copied, the title of its window or the site is a known password manager or authenticator, such as Bitwarden, 1Password, KeePass or Authy.
- The copy came from a browser extension or from a page of the browser itself. Chrome, Edge, Brave and others tell where a copy came from. This leaves out every extension, because nothing tells which ones keep passwords. In Vivaldi, whose own window counts as an extension, only addresses are kept from the address bar and the settings.
- The app itself marked the copy as private.
- The browser does not tell the page, as in Firefox, and the text looks like a generated password or a sign-in code. This is a guess: it can leave out other text, and it does not notice a password made of plain words.

A password copied from anywhere else, such as a text file, is kept like any other text.

## How the history is protected

- Each item is encrypted with AES-256-GCM. The key is random, and Windows keeps it for your user only, together with a secret of Cesvy.
- Without a password, this stops other users, other computers and programs that only ask Windows to open the files. A program of your own user that was made to read Cesvy could still do it. With a password, the files do not open without it. While Cesvy is open and unlocked, the key is in its memory.
- A file only takes the place of the old one once it is whole on the disk. The key and the settings have a second copy.
- A forgotten password cannot be recovered. To start again, close Cesvy and delete the `history` folder.
- After Windows is installed again, or on another PC, the `history` folder does not open. Before that, export it to a protected file.

## Windows+V

In the settings, press the button of “Open Cesvy” and then Windows+V. Cesvy asks Windows, in the registry of your user, to leave Windows+V free, and restarts the taskbar and the open folders. Choosing other keys gives it back to Windows. Do that before you delete Cesvy, or Windows+V will do nothing.

## Benchmarks

| State | CPU (one core) | Private memory | Working set |
| --- | ---: | ---: | ---: |
| Waiting, before it is opened | 0.000% | 1.7 MB | 0.1 MB |
| Waiting, after it was opened and closed | 0.000% | 4.7 MB | 1.2 MB |

Version 1.0.0, measured over 10 seconds in each state on an Intel Core i5-2400 with Windows 10. Previews of files can leave up to about 10 MB in use. Looking for a new version leaves about 2.5 MB more in use. To measure yours, use PowerShell 7:

```powershell
.\scripts\benchmark.ps1
```

## Build from source

You need [Rust](https://rustup.rs) 1.95 or newer and the Visual Studio C++ build tools.

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

The program is created at `target\release\cesvy.exe`. To add a language, edit `src/i18n.rs`; for a theme, `src/theme.rs`. The compiler points out whatever is missing.

## License

[MIT](LICENSE): use, change, share and sell it freely, keeping the copyright notice.
