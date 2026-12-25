# Changelog

## 1.8.0

### Added
- Cesvy updates itself. It looks for a new version once a day, checks the file against the SHA-256 that GitHub gives, and opens it when Cesvy is not in use: not while its window is open, it is paused or items wait in the queue. With a password, the new version opens the next time that Cesvy starts. If it cannot be opened, the old one goes back in place. The setting “Update automatically” turns this off.

### Changed
- The button to check for updates also installs them, instead of opening the page.
- Cesvy goes online once a day to look for updates, unless that setting is off.

## 1.7.0

### Added
- A size for the text and everything else that Cesvy draws, from 75% to 200%, on top of the scale of Windows. The larger ones stop where the window would no longer fit on the screen.

### Changed
- What was called “Size” in the settings, from Minimal to Full, is now “Mode”.

## 1.6.1

### Changed
- Windows+V is chosen in “Open Cesvy”, like any other shortcut, and no longer has a setting of its own. Cesvy frees it when it is chosen, and gives it back to Windows when other keys are.

## 1.6.0

### Added
- The settings show the version of Cesvy, with a button to check for updates. Cesvy goes online only when it is pressed.

## 1.5.1

### Added
- Versions for 32-bit Windows (`Cesvy-x86.exe`) and for ARM processors (`Cesvy-arm64.exe`). In the x86 one, the limits for a text and an image go up to 64 MB.

### Fixed
- An export with an item too large for the memory says so, instead of saying that the password is wrong.
- Images of more than 130 million pixels are pasted only as PNG, instead of filling the memory.

## 1.5.0

The history of older versions is converted the first time this one opens. After that, older versions cannot open it.

### Added
- A small setup the first time Cesvy opens: language, theme, size, place, how much to keep, password and shortcuts.
- A password for the history, if you want one. Cesvy then asks for it each time it starts.
- The history can be exported to usual text and image files, or to one file with a password, which can be imported again on any PC.
- Limits for the size of a text and of an image, from 1 to 500 MB.

### Changed
- Stronger encryption: AES-256 with a key of its own. Programs that only ask Windows to open the files no longer can.
- The size that counts for an image is the one it takes in the history, so large screenshots are no longer left out for their size in memory.

### Fixed
- A power cut or a crash while something is written no longer damages an item, a pin or the settings.
- Damaged settings come back from a copy. Without one, no item is deleted because the limit went back to the usual one.

## 1.4.0

### Added
- Ignored programs: what you copy in them is not kept.
- Items can be deleted after 1, 7, 30 or 90 days. Pinned ones stay.
- Pause, in the menu of the tray icon or with a shortcut of your choice. While paused, nothing you copy is kept.
- Pasting without formatting can be the usual way, and Shift+Enter then keeps the formatting.
- The shortcuts to paste the next item and to pause can be left empty.

### Changed
- The settings have three parts: General, History and Shortcuts.

### Fixed
- Copying the newest item again updates its time.

## 1.3.0

### Added
- More details below the preview: the type, dimensions, length, frame rate, pages, author, version, camera and others, depending on the file; characters, words and lines of texts; the site of links; and how many files a folder has.

### Changed
- Clearing the history asks for the number of items that will be deleted. Clicking alone, however many times, no longer deletes anything.

## 1.2.0

Ferpas is now called Cesvy, from the C and the V of Ctrl+C and Ctrl+V. To keep your settings, rename `ferpas.ini` to `cesvy.ini` and leave it and the `history` folder beside `Cesvy.exe`. If the old program started with Windows, turn that off there first.

### Added
- A new icon.

### Fixed
- Addresses copied from the address bar of Vivaldi are kept.

## 1.1.0

Pasty is now called Ferpas. To keep your settings, rename `pasty.ini` to `ferpas.ini` and leave it and the `history` folder beside `Ferpas.exe`. If the old program started with Windows, turn that off there first.

### Added
- When something does not work, a message in the corner of the screen says why and, when Windows tells, which program is in the way: a shortcut that is taken, a clipboard in use, an app that runs as administrator, a damaged file and others.
- A new icon.

### Fixed
- Windows+V can be chosen like any other shortcut, also when the program in place of Explorer takes these keys for itself.

## 1.0.1

### Fixed
- Turning Windows+V on or off no longer restarts anything on computers that use another program in place of Explorer as the taskbar and desktop. It takes effect at once there.

## 1.0.0

First release.
