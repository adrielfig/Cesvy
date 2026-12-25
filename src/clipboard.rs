//! Reads what other apps copy, puts items back and pastes them.

use crate::config::Config;
use crate::history::Kind;
use crate::images;
use crate::keyboard;
use crate::privacy::{Source, is_ignored, is_link, is_private};
use std::cell::Cell;
use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_TOO_LARGE, GlobalFree, HANDLE, HGLOBAL, HWND,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, Result, w};

pub const TEXT: &str = "Text";
pub const FILES: &str = "Files";
pub const PNG: &str = "PNG";
pub const HTML: &str = "HTML Format";
pub const RICH_TEXT: &str = "Rich Text Format";

/// Larger formats are left out, so that one huge copy does not fill the memory.
pub const MAX_BYTES: usize = if cfg!(target_pointer_width = "32") { 128 } else { 512 } << 20;

/// The name of a clipboard format and its bytes.
pub type Part = (String, Vec<u8>);

pub fn part<'a>(parts: &'a [Part], name: &str) -> Option<&'a [u8]> {
    parts.iter().find(|(other, _)| other == name).map(|(_, bytes)| &bytes[..])
}

pub struct Copied {
    pub app: String,
    pub kind: Kind,
    /// The text, the paths of the files or the size of the image.
    pub text: String,
    pub parts: Vec<Part>,
}

/// Closes the clipboard when it goes out of scope.
#[derive(Default)]
struct Clipboard {
    /// Something was left out because of its size.
    too_large: Cell<bool>,
}

impl Clipboard {
    fn open(window: HWND) -> Result<Self> {
        // The app that is copying can take a moment to close it.
        for _ in 0..20 {
            if unsafe { OpenClipboard(Some(window)) }.is_ok() {
                return Ok(Clipboard::default());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        unsafe { OpenClipboard(Some(window)) }.map(|()| Clipboard::default())
    }

    fn get(&self, format: u32, max_bytes: usize) -> Option<Vec<u8>> {
        unsafe {
            IsClipboardFormatAvailable(format).ok()?;
            let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
            let size = GlobalSize(memory);
            if size > max_bytes {
                self.too_large.set(true);
            }
            if size == 0 || size > max_bytes {
                return None;
            }
            let start = GlobalLock(memory);
            if start.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(start as *const u8, size).to_vec();
            let _ = GlobalUnlock(memory);
            Some(bytes)
        }
    }

    fn set(&self, format: u32, bytes: &[u8]) -> Result<()> {
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(memory).cast(), bytes.len());
            let _ = GlobalUnlock(memory);
            // From here on the memory belongs to the clipboard, unless it refuses it.
            if let Err(e) = SetClipboardData(format, Some(HANDLE(memory.0))) {
                let _ = GlobalFree(Some(memory));
                return Err(e);
            }
            Ok(())
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn format_id(name: &str) -> u32 {
    match name {
        TEXT => CF_UNICODETEXT.0 as u32,
        FILES => CF_HDROP.0 as u32,
        _ => unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) },
    }
}

/// Reads what was just copied. `None` if it is private, empty, from an ignored
/// program or of a kind that is not kept.
pub fn read(window: HWND, config: &Config) -> Result<Option<Copied>> {
    if unsafe { GetClipboardOwner() } == Ok(window) {
        return Ok(None); // an item of the history, put there by `write`
    }
    let clipboard = Clipboard::open(window)?;
    let source = source(&clipboard);
    // Before anything is read, and again below with the text.
    if is_ignored(&source, &config.ignored) || is_private(&source, "") {
        return Ok(None);
    }

    let (max_text, max_image) = (config.text_mb << 20, config.image_mb << 20);
    let mut parts = Vec::new();
    let (kind, text);
    if let Some(files) = clipboard.get(format_id(FILES), MAX_BYTES) {
        kind = Kind::Files;
        text = file_paths(&files).join("\n");
        parts.push((FILES.to_string(), files));
    } else if let Some(bytes) = clipboard.get(format_id(TEXT), max_text) {
        text = from_utf16(&bytes);
        if text.trim().is_empty() || is_private(&source, &text) {
            return Ok(None);
        }
        kind = if is_link(&text) { Kind::Link } else { Kind::Text };
        for name in [HTML, RICH_TEXT] {
            let bytes = clipboard.get(format_id(name), max_text);
            parts.extend(bytes.map(|bytes| (name.to_string(), bytes)));
        }
        parts.push((TEXT.to_string(), bytes));
    } else {
        // The second one is not compressed, so its size says little about what will be kept.
        let png = clipboard.get(format_id(PNG), max_image);
        let dib = clipboard.get(CF_DIB.0 as u32, MAX_BYTES);
        let is_too_large = clipboard.too_large.get();
        drop(clipboard); // converting takes a while, and other apps may need the clipboard
        let (image, png) = match (png, dib) {
            (Some(png), _) => (images::open(&png)?, png),
            (None, Some(dib)) => {
                let image = images::open_dib(&dib)?;
                let png = images::to_png(&image)?;
                (image, png)
            }
            (None, None) if is_too_large => return Err(ERROR_FILE_TOO_LARGE.into()),
            (None, None) => return Ok(None),
        };
        if png.len() > max_image {
            return Err(ERROR_FILE_TOO_LARGE.into());
        }
        let (width, height) = images::size(&image)?;
        kind = Kind::Image;
        text = format!("{width} × {height}");
        parts.push((PNG.to_string(), png));
    }
    Ok(Some(Copied { app: source.app, kind, text, parts }))
}

fn source(clipboard: &Clipboard) -> Source {
    let get = |name| clipboard.get(unsafe { RegisterClipboardFormatW(name) }, MAX_BYTES);
    let has = |name| unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok() };
    let foreground = unsafe { GetForegroundWindow() };
    let owner = unsafe { GetClipboardOwner() }.ok().and_then(process_name);
    let front = process_name(foreground);

    let mut title = [0; 512];
    let length = unsafe { GetWindowTextW(foreground, &mut title) } as usize;
    Source {
        // Some apps copy without saying who they are; then it is the one in front.
        app: owner.or_else(|| front.clone()).unwrap_or_default(),
        front: front.unwrap_or_default(),
        window_title: String::from_utf16_lossy(&title[..length]),
        url: get(w!("Chromium internal source URL"))
            .map(|bytes| String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_string()),
        marked_private: has(w!("ExcludeClipboardContentFromMonitorProcessing"))
            || has(w!("Clipboard Viewer Ignore"))
            || get(w!("CanIncludeInClipboardHistory"))
                .is_some_and(|allowed| allowed.iter().all(|byte| *byte == 0)),
    }
}

pub fn text(window: HWND) -> Option<String> {
    let bytes = Clipboard::open(window).ok()?.get(format_id(TEXT), MAX_BYTES)?;
    Some(from_utf16(&bytes))
}

/// The app that keeps the clipboard open, so that no other can use it.
pub fn holder() -> Option<String> {
    process_name(unsafe { GetOpenClipboardWindow() }.ok()?)
}

pub fn app_name(window: HWND) -> String {
    process_name(window).unwrap_or_else(|| "Windows".into())
}

/// Whether the app runs as administrator and Cesvy does not. Windows then ignores the keys that
/// Cesvy presses there, without an error.
pub fn is_protected(window: HWND) -> bool {
    let is_elevated = |process| unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_err() {
            return true;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let size = size_of::<TOKEN_ELEVATION>() as u32;
        let data = Some((&raw mut elevation).cast());
        let result = GetTokenInformation(token, TokenElevation, data, size, &mut 0);
        let _ = CloseHandle(token);
        result.is_ok() && elevation.TokenIsElevated != 0
    };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let result = is_elevated(process) && !is_elevated(GetCurrentProcess());
        let _ = CloseHandle(process);
        result
    }
}

/// The program's file name, without ".exe".
pub fn process_name(window: HWND) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let buffer = PWSTR(path.as_mut_ptr());
        let done = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer, &mut length);
        let _ = CloseHandle(process);
        done.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    Some(Path::new(&path).file_stem()?.to_string_lossy().into_owned())
}

pub fn from_utf16(bytes: &[u8]) -> String {
    let units = bytes.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair));
    let units: Vec<u16> = units.take_while(|unit| *unit != 0).collect();
    String::from_utf16_lossy(&units)
}

pub fn file_paths(files: &[u8]) -> Vec<String> {
    let files = HDROP(files.as_ptr() as *mut _);
    unsafe {
        let count = DragQueryFileW(files, u32::MAX, None);
        (0..count)
            .map(|i| {
                let mut path = vec![0; DragQueryFileW(files, i, None) as usize + 1];
                let length = DragQueryFileW(files, i, Some(&mut path)) as usize;
                String::from_utf16_lossy(&path[..length])
            })
            .collect()
    }
}

/// Puts an item back in the clipboard, with its formatting or only as plain text.
pub fn write(window: HWND, parts: &[Part], plain: bool) -> Result<()> {
    let has_text = part(parts, TEXT).is_some();
    let dib = match part(parts, PNG).map(|png| images::to_dib(&images::open(png)?)) {
        // Without compression it would take too much memory. Most programs can paste the PNG.
        Some(Err(e)) if e.code() == ERROR_FILE_TOO_LARGE.to_hresult() => None,
        dib => dib.transpose()?,
    };

    let clipboard = Clipboard::open(window)?;
    unsafe { EmptyClipboard()? };
    for (name, bytes) in parts {
        if !plain || !has_text || name == TEXT {
            clipboard.set(format_id(name), bytes)?;
        }
    }
    if let Some(dib) = dib {
        clipboard.set(CF_DIB.0 as u32, &dib)?;
    }
    Ok(())
}

/// Presses Ctrl+V in the app in front.
pub fn press_paste() {
    // A key without a meaning. Between pressing and releasing Alt or Win, it keeps them from
    // opening a menu.
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);
    let modifiers =
        [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN, VK_LCONTROL, VK_RCONTROL];
    let modifiers: Vec<_> = modifiers.into_iter().filter(|key| keyboard::is_down(*key)).collect();

    let mut keys = vec![(NOTHING, true), (NOTHING, false)];
    keys.extend(modifiers.iter().map(|key| (*key, false)));
    keys.extend([(VK_CONTROL, true), (VK_V, true), (VK_V, false), (VK_CONTROL, false)]);
    // Whoever holds Ctrl+Alt and taps the shortcut again still has them held.
    keys.extend(modifiers.iter().map(|key| (*key, true)));
    keys.extend([(NOTHING, true), (NOTHING, false)]);
    keyboard::press(&keys);
}
