<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

プレビュー、検索、順番に貼り付けができる、軽くて美しい Windows 用クリップボード管理アプリ。

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a> · <b>日本語</b> · <a href="README.ko.md">한국어</a>

<img src="../assets/preview/ja.png" width="820" alt="Cesvy のウィンドウ">

**[ダウンロード](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## 機能

- **コピーしたものすべて。** 書式付きのテキスト、リンク、画像、ファイルを残し、検索と固定ができます。残す件数は 10,000 件まで自由に決められます。
- **残すものを決められます。** 古い項目を数日後に削除したり、選んだプログラムを無視したり、しばらく一時停止したりできます。固定した項目はいつも残ります。テキストや画像の大きさの上限も決められます。
- **スペースキーでプレビュー。** PDF のページ、画像、動画、再生できる音声、コード、Markdown、フォルダー、その他のファイルのアイコンを、名前、場所、サイズ、日時のほか、長さ、寸法、作成者などの分かる情報とともに表示します。
- **順番に貼り付け。** 複数の項目を順番待ちに入れ、ショートカットを押すたびに次を貼り付けます。コピーしたものを自動で順番待ちに入れることもできます。
- **Windows+V。** Windows のクリップボード履歴の代わりに使えます。
- **お好みで。** 6 つのテーマ、最小からフルまでの 4 つのサイズ、自由なショートカット。マウスの位置、中央、画面の端、前回の場所のどこにでも開けます。
- **暗号化。** 履歴は自分の PC に残り、自分の Windows ユーザーだけが開けます。パスワードを決めると、入力するまで開きません。
- **書き出しと読み込み。** 履歴を通常のテキストや画像のファイルとして、またはパスワード付きの 1 つのファイルとして保存し、バックアップや別の PC への移動に使えます。
- **軽い。** インストール不要の小さなプログラム 1 つです。コピーするかショートカットを押すまで何もしません。
- **パスワードは決して残しません。** パスワード管理アプリや認証アプリからのコピーは表示も保存もされず、それを変える設定もありません。Ctrl+V での貼り付けは今までどおりです。
- **8 言語。** 英語、ドイツ語、スペイン語、フランス語、ポルトガル語、中国語、日本語、韓国語。

<img src="../assets/themes.png" width="820" alt="6 つのテーマ">

## はじめかた

1. [最新版](https://github.com/adrielfig/Cesvy/releases/latest)をダウンロードし、専用のフォルダーに置きます。ほとんどの PC は `Cesvy.exe`、32 ビット版 Windows は `Cesvy-x86.exe`、Snapdragon などの ARM プロセッサーの PC は `Cesvy-arm64.exe` です。
2. 開くと、テーマ、履歴の量、パスワードなどを選ぶ小さな初期設定が出ます。時計の横の通知領域にアイコンが現れます。
3. **Ctrl+Alt+V** を押し、項目を選んで Enter を押します。

<img src="../assets/setup/ja.png" width="820" alt="Cesvy の 3 段階の初期設定">

Windows 10 と 11 用です。x64 版と x86 版は Windows 10 で動作を確認し、ARM64 版は自動テストだけで確認しています。署名がないため、初回に Windows が警告を出すことがあります。設定は `cesvy.ini`、履歴は `history` フォルダーにあり、どちらもプログラムの隣です。テキストや画像の大きさの上限は 500 MB まで、x86 版では 64 MB まで設定できます。

## キー

| キー | 動作 |
| --- | --- |
| `Ctrl+Alt+V` | Cesvy を開く |
| `Ctrl+Alt+B` | 次の順番待ちを貼り付け |
| `Enter`, `Shift+Enter` | 貼り付け、または書式なしで貼り付け |
| `Space` | プレビュー |
| `Ctrl+Enter`, `Ctrl+Click` | 順番待ちに入れる・外す |
| `Ctrl+1` … `Ctrl+9` | 最初の 9 件のいずれかを貼り付け |
| `Ctrl+P`, `Delete` | 固定、または削除 |
| `Tab` | タブを切り替え |
| `Ctrl+,` | 設定 |

## パスワードの見分け方

- コピー元のアプリ、そのウィンドウのタイトル、またはサイトが、Bitwarden、1Password、KeePass、Authy などの既知のパスワード管理アプリや認証アプリである。
- ブラウザーの拡張機能、またはブラウザー自身のページからのコピーである。Chrome、Edge、Brave などはコピー元を伝えます。どの拡張機能がパスワードを扱うかは分からないため、すべての拡張機能が対象です。Vivaldi はウィンドウ自体が拡張機能として扱われるため、アドレスバーや設定からはアドレスだけを残します。
- アプリ自身がコピーを非公開と示している。
- Firefox のようにブラウザーがページを伝えず、テキストが生成されたパスワードや認証コードに見える。これは推測なので、ほかのテキストが残らないことや、普通の単語でできたパスワードを見逃すことがあります。

テキストファイルなど、ほかの場所からコピーしたパスワードは普通のテキストとして残ります。

## 履歴の保護のしくみ

- 各項目は AES-256-GCM で暗号化されます。鍵はランダムで、Windows が自分のユーザーのためだけに、Cesvy の秘密の値と合わせて保管します。
- パスワードがない場合、ほかのユーザー、ほかのコンピューター、Windows にファイルを開くよう頼むだけのプログラムを防ぎます。自分のユーザーで動き、Cesvy を読むために作られたプログラムなら、まだ読めます。パスワードがあれば、それなしではファイルは開きません。Cesvy が開いてロックが解除されている間、鍵はメモリーにあります。
- 新しいファイルは、ディスクに完全に書き込まれてから古いファイルと入れ替わります。鍵と設定には 2 つ目のコピーがあります。
- 忘れたパスワードは元に戻せません。やり直すには、Cesvy を閉じて `history` フォルダーを削除してください。
- Windows を入れ直したあとや別の PC では、`history` フォルダーは開けません。その前に、保護されたファイルに書き出してください。

## Windows+V

設定でオンにします。Cesvy は自分のユーザーのレジストリで Windows+V を空けるよう Windows に伝え、タスクバーと開いているフォルダーを再起動します。Cesvy を削除する前にオフにしてください。そうしないと Windows+V は何もしなくなります。

## 計測

| 状態 | CPU（1 コア） | プライベートメモリ | ワーキングセット |
| --- | ---: | ---: | ---: |
| 待機中、開く前 | 0.000% | 1.7 MB | 0.1 MB |
| 待機中、開いて閉じた後 | 0.000% | 4.7 MB | 1.2 MB |

バージョン 1.0.0。Intel Core i5-2400、Windows 10 で各状態を 10 秒計測しました。ファイルのプレビュー後は最大で約 10 MB を使うことがあります。自分で計測するには PowerShell 7 を使います。

```powershell
.\scripts\benchmark.ps1
```

## ソースからビルド

[Rust](https://rustup.rs) 1.95 以降と Visual Studio の C++ ビルドツールが必要です。

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

プログラムは `target\release\cesvy.exe` にできます。言語を追加するには `src/i18n.rs`、テーマを追加するには `src/theme.rs` を編集します。足りないものはコンパイラーが教えてくれます。

## ライセンス

[MIT](../LICENSE)：著作権表示を残せば、自由に使用、変更、共有、販売できます。
