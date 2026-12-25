<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

미리보기, 검색, 순서대로 붙여넣기를 갖춘 가볍고 아름다운 Windows용 클립보드 관리자.

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a> · <b>한국어</b>

<img src="../assets/preview/ko.png" width="820" alt="Cesvy 창">

**[다운로드](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## 기능

- **복사한 모든 것.** 서식이 있는 텍스트, 링크, 이미지, 파일을 보관하고 검색과 고정을 할 수 있습니다. 보관할 개수는 10,000개까지 직접 정합니다.
- **무엇을 남길지 직접 정합니다.** 오래된 항목을 며칠 후 삭제하거나, 고른 프로그램을 무시하거나, 잠시 멈출 수 있습니다. 고정한 항목은 항상 남습니다. 텍스트와 이미지의 최대 크기도 정할 수 있습니다.
- **스페이스 키로 미리보기.** PDF 페이지, 이미지, 동영상, 재생할 수 있는 오디오, 코드, Markdown, 폴더와 그 밖의 모든 파일의 아이콘을 이름, 경로, 크기, 날짜, 그리고 길이, 치수, 만든 이처럼 알 수 있는 다른 정보와 함께 보여 줍니다.
- **순서대로 붙여넣기.** 여러 항목을 대기열에 넣고 단축키를 누를 때마다 다음 항목을 붙여넣습니다. 복사하는 모든 내용을 대기열에 넣을 수도 있습니다.
- **Windows+V.** Cesvy가 Windows의 클립보드 기록을 대신할 수 있습니다.
- **내 마음대로.** 여섯 가지 테마, 최소부터 전체까지 네 가지 모드, 75%부터 200%까지의 크기, 나만의 단축키. 창은 마우스 위치, 가운데, 화면 가장자리 또는 마지막 위치에서 열립니다.
- **암호화.** 기록은 내 PC에만 있으며 내 Windows 사용자만 열 수 있습니다. 비밀번호를 정하면 입력한 뒤에만 열립니다.
- **내보내기와 가져오기.** 기록을 일반 텍스트와 이미지 파일로, 또는 비밀번호가 있는 파일 하나로 저장해 백업하거나 다른 PC로 옮길 수 있습니다.
- **가벼움.** 설치가 필요 없는 작은 프로그램 하나입니다. 무언가를 복사하거나 단축키를 누르기 전에는 아무 일도 하지 않습니다. 하루에 한 번 또는 버튼을 누를 때 새 버전을 찾기 위해서만 인터넷에 연결합니다.
- **항상 최신.** Cesvy는 새 버전을 스스로 설치하고, 파일이 온전한지 확인한 뒤 사용하지 않을 때 새 버전을 엽니다. 설정에서 끌 수 있습니다.
- **비밀번호는 절대 보관하지 않습니다.** 비밀번호 관리자와 인증 앱에서 복사한 내용은 표시하지도 저장하지도 않으며, 이를 바꾸는 설정도 없습니다. Ctrl+V로는 그대로 붙여넣을 수 있습니다.
- **8개 언어.** 영어, 독일어, 스페인어, 프랑스어, 포르투갈어, 중국어, 일본어, 한국어.

<img src="../assets/themes.png" width="820" alt="여섯 가지 테마">

## 시작하기

1. [최신 버전](https://github.com/adrielfig/Cesvy/releases/latest)을 내려받아 별도의 폴더에 넣습니다. 대부분의 PC는 `Cesvy.exe`, 32비트 Windows는 `Cesvy-x86.exe`, Snapdragon 같은 ARM 프로세서 PC는 `Cesvy-arm64.exe`입니다.
2. 실행하면 테마, 기록의 양, 비밀번호 등을 묻는 간단한 초기 설정이 나옵니다. 시계 옆 시스템 트레이에 아이콘이 나타납니다.
3. **Ctrl+Alt+V**를 누르고 항목을 고른 다음 Enter를 누릅니다.

<img src="../assets/setup/ko.png" width="820" alt="Cesvy의 3단계 초기 설정">

Windows 10과 11용입니다. x64와 x86 버전은 Windows 10에서 테스트했고, ARM64 버전은 자동 테스트만 거쳤습니다. 프로그램에 서명이 없어 처음 실행할 때 Windows가 경고를 표시할 수 있습니다. 설정은 `cesvy.ini`, 기록은 `history` 폴더에 있으며 모두 프로그램 옆에 있습니다. 텍스트나 이미지의 최대 크기는 500MB까지, x86 버전에서는 64MB까지 정할 수 있습니다.

## 키

| 키 | 동작 |
| --- | --- |
| `Ctrl+Alt+V` | Cesvy 열기 |
| `Ctrl+Alt+B` | 대기열의 다음 항목 붙여넣기 |
| `Enter`, `Shift+Enter` | 붙여넣기, 또는 서식 없이 붙여넣기 |
| `Space` | 미리보기 |
| `Ctrl+Enter`, `Ctrl+Click` | 대기열에 넣기 또는 빼기 |
| `Ctrl+1` … `Ctrl+9` | 처음 아홉 항목 중 하나 붙여넣기 |
| `Ctrl+P`, `Delete` | 고정, 또는 삭제 |
| `Tab` | 탭 바꾸기 |
| `Ctrl+,` | 설정 |

## 비밀번호를 알아보는 방법

- 복사한 앱, 그 창의 제목 또는 사이트가 Bitwarden, 1Password, KeePass, Authy처럼 알려진 비밀번호 관리자나 인증 앱입니다.
- 브라우저 확장 프로그램이나 브라우저 자체 페이지에서 복사했습니다. Chrome, Edge, Brave 등은 복사한 곳을 알려 줍니다. 어떤 확장 프로그램이 비밀번호를 다루는지 알 수 없으므로 모든 확장 프로그램이 제외됩니다. Vivaldi는 창 자체가 확장 프로그램으로 취급되므로, 주소 표시줄과 설정에서는 주소만 보관합니다.
- 앱이 직접 비공개로 표시했습니다.
- Firefox처럼 브라우저가 페이지를 알려 주지 않고, 텍스트가 생성된 비밀번호나 로그인 코드처럼 보입니다. 이는 추측이므로 다른 텍스트가 빠질 수 있고, 평범한 단어로 된 비밀번호는 알아채지 못합니다.

텍스트 파일 등 다른 곳에서 복사한 비밀번호는 일반 텍스트처럼 보관됩니다.

## 기록을 보호하는 방법

- 각 항목은 AES-256-GCM으로 암호화됩니다. 키는 무작위이며, Windows가 내 사용자만을 위해 Cesvy의 비밀 값과 함께 보관합니다.
- 비밀번호가 없으면 다른 사용자, 다른 컴퓨터, 그리고 Windows에 파일을 열어 달라고만 하는 프로그램을 막습니다. 내 사용자로 실행되며 Cesvy를 읽도록 만든 프로그램은 여전히 읽을 수 있습니다. 비밀번호가 있으면 비밀번호 없이는 파일이 열리지 않습니다. Cesvy가 열려 있고 잠금이 풀린 동안 키는 메모리에 있습니다.
- 새 파일은 디스크에 완전히 저장된 뒤에만 이전 파일을 대신합니다. 키와 설정에는 두 번째 사본이 있습니다.
- 잊은 비밀번호는 복구할 수 없습니다. 다시 시작하려면 Cesvy를 닫고 `history` 폴더를 삭제하세요.
- Windows를 다시 설치한 뒤나 다른 PC에서는 `history` 폴더가 열리지 않습니다. 그 전에 보호된 파일로 내보내세요.

## Windows+V

설정에서 ‘Cesvy 열기’의 버튼을 누른 다음 Windows+V를 누릅니다. Cesvy는 내 사용자의 레지스트리에서 Windows+V를 비워 두도록 Windows에 요청하고, 작업 표시줄과 열린 폴더를 다시 시작합니다. 다른 키를 고르면 Windows에 돌려줍니다. Cesvy를 삭제하기 전에 그렇게 하세요. 그러지 않으면 Windows+V가 아무 동작도 하지 않습니다.

## 측정

| 상태 | CPU(코어 하나) | 전용 메모리 | 작업 집합 |
| --- | ---: | ---: | ---: |
| 대기 중, 열기 전 | 0.000% | 1.7 MB | 0.1 MB |
| 대기 중, 열었다 닫은 후 | 0.000% | 4.7 MB | 1.2 MB |

버전 1.0.0. Intel Core i5-2400과 Windows 10에서 상태마다 10초 동안 측정했습니다. 파일을 미리 본 뒤에는 최대 약 10MB를 사용할 수 있습니다. 새 버전을 찾은 뒤에는 약 2.5 MB를 더 사용합니다. 직접 측정하려면 PowerShell 7을 사용하세요.

```powershell
.\scripts\benchmark.ps1
```

## 소스에서 빌드

[Rust](https://rustup.rs) 1.95 이상과 Visual Studio C++ 빌드 도구가 필요합니다.

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

프로그램은 `target\release\cesvy.exe`에 만들어집니다. 언어를 추가하려면 `src/i18n.rs`, 테마를 추가하려면 `src/theme.rs`를 편집하세요. 빠진 것은 컴파일러가 알려 줍니다.

## 라이선스

[MIT](../LICENSE): 저작권 표시를 유지하면 자유롭게 사용, 수정, 공유, 판매할 수 있습니다.
