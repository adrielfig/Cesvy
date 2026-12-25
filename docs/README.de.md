<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

Eine leichte und schöne Zwischenablageverwaltung für Windows, mit Vorschau, Suche und Einfügen der Reihe nach.

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <b>Deutsch</b> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>

<img src="../assets/preview/de.png" width="820" alt="Das Fenster von Cesvy">

**[Herunterladen](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## Funktionen

- **Alles, was du kopierst.** Text mit Formatierung, Links, Bilder und Dateien, mit Suche und angehefteten Einträgen. Du bestimmst, wie viele behalten werden, bis zu 10.000.
- **Du bestimmst, was bleibt.** Lösche alte Einträge nach einigen Tagen, ignoriere ausgewählte Programme oder mach eine Weile Pause. Angeheftete Einträge bleiben immer. Du bestimmst auch, wie groß ein Text oder ein Bild sein darf.
- **Vorschau mit der Leertaste.** PDF-Seiten, Bilder, Videos, abspielbare Musik, Code, Markdown, Ordner und das Symbol jeder anderen Datei, mit Name, Pfad, Größe, Daten und was sonst bekannt ist, etwa Länge, Abmessungen oder Autor.
- **Der Reihe nach einfügen.** Reihe mehrere Einträge ein und füge mit jedem Druck auf ein Tastenkürzel den nächsten ein. Oder lass alles Kopierte in die Reihe kommen.
- **Windows+V.** Cesvy kann den Zwischenablageverlauf von Windows ersetzen.
- **Ganz deins.** Sechs Designs, vier Modi von Minimal bis Voll, jede Größe von 75 % bis 200 %, eigene Tastenkürzel und ein Fenster, das sich an der Maus, in der Mitte, an jedem Rand oder am letzten Ort öffnet.
- **Verschlüsselt.** Der Verlauf bleibt auf deinem PC, und nur dein Windows-Benutzer kann ihn öffnen. Mit einem Passwort öffnet er sich erst nach der Eingabe.
- **Exportieren und importieren.** Speichere den Verlauf als gewöhnliche Text- und Bilddateien oder als eine Datei mit Passwort, als Sicherung oder für einen anderen PC.
- **Leicht.** Ein kleines Programm, ohne Installation. Es tut nichts, bis du etwas kopierst oder ein Tastenkürzel drückst. Es geht nur online, um nach einer neuen Version zu suchen, einmal am Tag oder wenn du auf den Knopf drückst.
- **Immer aktuell.** Cesvy installiert neue Versionen selbst, prüft, ob sie vollständig angekommen sind, und öffnet sie, wenn du es gerade nicht benutzt. In den Einstellungen kannst du das ausschalten.
- **Nie deine Passwörter.** Was aus Passwortmanagern und Authentifikatoren kommt, wird weder gezeigt noch gespeichert, und keine Einstellung ändert das. Strg+V fügt es weiterhin ein.
- **8 Sprachen.** Englisch, Deutsch, Spanisch, Französisch, Portugiesisch, Chinesisch, Japanisch und Koreanisch.

<img src="../assets/themes.png" width="820" alt="Die sechs Designs">

## Erste Schritte

1. Lade die [neueste Version](https://github.com/adrielfig/Cesvy/releases/latest) herunter und lege sie in einen eigenen Ordner: `Cesvy.exe` für die meisten PCs, `Cesvy-x86.exe` für 32-Bit-Windows oder `Cesvy-arm64.exe` für PCs mit ARM-Prozessor, etwa Snapdragon.
2. Öffne es. Eine kleine Einrichtung fragt nach Design, Größe des Verlaufs, Passwort und anderem. Das Symbol erscheint im Infobereich neben der Uhr.
3. Drücke **Strg+Alt+V**, wähle einen Eintrag und drücke Enter.

<img src="../assets/setup/de.png" width="820" alt="Die Einrichtung von Cesvy in drei Schritten">

Für Windows 10 und 11 gemacht. Die Versionen x64 und x86 wurden unter Windows 10 getestet, die für ARM64 nur mit automatischen Tests. Das Programm ist nicht signiert, daher kann Windows beim ersten Mal warnen. Die Einstellungen stehen in `cesvy.ini` und der Verlauf im Ordner `history`, beide neben dem Programm. Die Grenze für die Größe eines Textes oder Bildes geht bis 500 MB, in der x86-Version bis 64 MB.

## Tasten

| Taste | Wirkung |
| --- | --- |
| `Ctrl+Alt+V` | Cesvy öffnen |
| `Ctrl+Alt+B` | Nächsten Eintrag der Reihe einfügen |
| `Enter`, `Shift+Enter` | Einfügen, oder ohne Formatierung einfügen |
| `Space` | Vorschau |
| `Ctrl+Enter`, `Ctrl+Click` | Einreihen oder herausnehmen |
| `Ctrl+1` … `Ctrl+9` | Einen der ersten neun Einträge einfügen |
| `Ctrl+P`, `Delete` | Anheften, oder löschen |
| `Tab` | Tab wechseln |
| `Ctrl+,` | Einstellungen |

## Wie Passwörter erkannt werden

- Die App, aus der kopiert wurde, ihr Fenstertitel oder die Website ist ein bekannter Passwortmanager oder Authentifikator, etwa Bitwarden, 1Password, KeePass oder Authy.
- Die Kopie kam aus einer Erweiterung oder einer Seite des Browsers selbst. Chrome, Edge, Brave und andere verraten die Herkunft einer Kopie. Das schließt alle Erweiterungen aus, denn nichts verrät, welche Passwörter verwalten. In Vivaldi, dessen eigenes Fenster als Erweiterung zählt, werden aus der Adressleiste und den Einstellungen nur Adressen behalten.
- Die App selbst hat die Kopie als privat markiert.
- Der Browser verrät die Seite nicht, wie Firefox, und der Text sieht wie ein erzeugtes Passwort oder ein Anmeldecode aus. Das ist geraten: Es kann andere Texte auslassen und erkennt kein Passwort aus gewöhnlichen Wörtern.

Ein Passwort, das von anderswo kopiert wird, etwa aus einer Textdatei, wird wie jeder Text behalten.

## Wie der Verlauf geschützt ist

- Jeder Eintrag ist mit AES-256-GCM verschlüsselt. Der Schlüssel ist zufällig, und Windows bewahrt ihn nur für deinen Benutzer auf, zusammen mit einem Geheimnis von Cesvy.
- Ohne Passwort hält das andere Benutzer, andere Computer und Programme ab, die nur Windows bitten, die Dateien zu öffnen. Ein Programm deines eigenen Benutzers, das eigens für Cesvy gemacht wurde, könnte sie trotzdem lesen. Mit einem Passwort öffnen sich die Dateien nicht ohne es. Solange Cesvy offen und entsperrt ist, liegt der Schlüssel in seinem Speicher.
- Eine Datei ersetzt die alte erst, wenn sie vollständig auf dem Datenträger ist. Vom Schlüssel und von den Einstellungen gibt es eine zweite Kopie.
- Ein vergessenes Passwort lässt sich nicht wiederherstellen. Um neu anzufangen, schließe Cesvy und lösche den Ordner `history`.
- Nach einer Neuinstallation von Windows oder auf einem anderen PC öffnet sich der Ordner `history` nicht. Exportiere den Verlauf vorher in eine geschützte Datei.

## Windows+V

Drücke in den Einstellungen auf den Knopf bei „Cesvy öffnen“ und dann Windows+V. Cesvy bittet Windows in der Registrierung deines Benutzers, Windows+V freizugeben, und startet Taskleiste und offene Ordner neu. Wählst du andere Tasten, bekommt Windows es zurück. Mach das, bevor du Cesvy löschst, sonst bewirkt Windows+V nichts.

## Messwerte

| Zustand | CPU (ein Kern) | Privater Speicher | Working Set |
| --- | ---: | ---: | ---: |
| Wartet, vor dem Öffnen | 0.000% | 1.7 MB | 0.1 MB |
| Wartet, nach dem Öffnen und Schließen | 0.000% | 4.7 MB | 1.2 MB |

Version 1.0.0, je 10 Sekunden gemessen auf einem Intel Core i5-2400 mit Windows 10. Nach Dateivorschauen können bis zu etwa 10 MB belegt bleiben. Die Suche nach einer neuen Version belegt danach etwa 2,5 MB mehr. Für eigene Messungen mit PowerShell 7:

```powershell
.\scripts\benchmark.ps1
```

## Selbst kompilieren

Du brauchst [Rust](https://rustup.rs) 1.95 oder neuer und die C++-Buildtools von Visual Studio.

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

Das Programm entsteht unter `target\release\cesvy.exe`. Für eine neue Sprache bearbeite `src/i18n.rs`, für ein Design `src/theme.rs`. Der Compiler zeigt, was fehlt.

## Lizenz

[MIT](../LICENSE): frei verwenden, ändern, teilen und verkaufen, solange der Copyright-Hinweis erhalten bleibt.
