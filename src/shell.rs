//! The tray icon, starting with Windows and taking Windows+V over.

use crate::clipboard;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, FILETIME, HINSTANCE, HWND};
use windows::Win32::System::Registry::*;
use windows::Win32::System::RestartManager::*;
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, Result, w};

pub struct Tray {
    data: NOTIFYICONDATAW,
}

impl Tray {
    pub fn new(window: HWND, instance: HINSTANCE, message: u32) -> Result<Self> {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let id = PCWSTR(1 as *const u16); // the icon of the program
        let icon =
            unsafe { LoadImageW(Some(instance), id, IMAGE_ICON, size, size, LR_DEFAULTCOLOR)? };
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: message,
            hIcon: HICON(icon.0),
            ..Default::default()
        };
        fill(&mut data.szTip, "Pasty");
        let tray = Tray { data };
        tray.add();
        Ok(tray)
    }

    /// Also called again when the taskbar restarts, which forgets every icon.
    pub fn add(&self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &self.data);
        }
    }

    pub fn balloon(&self, text: &str) {
        let mut data = self.data;
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        fill(&mut data.szInfoTitle, "Pasty");
        fill(&mut data.szInfo, text);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub fn remove(&self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}

/// Copies text into a fixed field, cut to fit without splitting a character.
fn fill<const N: usize>(field: &mut [u16; N], text: &str) {
    *field = [0; N];
    let mut at = 0;
    for c in text.chars() {
        if at + c.len_utf16() >= N {
            break;
        }
        at += c.encode_utf16(&mut field[at..]).len();
    }
}

fn read_registry(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut value = [0u16; 1024];
    let mut bytes = size_of_val(&value) as u32;
    let data = Some(value.as_mut_ptr().cast());
    let result = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, data, Some(&mut bytes))
    };
    let length = (bytes as usize / 2).saturating_sub(1); // without the zero at the end
    (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&value[..length]))
}

/// An empty value is removed.
fn write_registry(key: PCWSTR, name: PCWSTR, value: &str) -> bool {
    unsafe {
        if value.is_empty() {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) == ERROR_SUCCESS;
        }
        let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let bytes = (value.len() * 2) as u32;
        let data = Some(value.as_ptr().cast());
        RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, data, bytes) == ERROR_SUCCESS
    }
}

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_NAME: PCWSTR = w!("Pasty");

pub fn starts_with_windows() -> bool {
    read_registry(RUN_KEY, RUN_NAME).is_some()
}

/// Registers this program where it is now, or removes it from the startup list.
pub fn set_start_with_windows(on: bool) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let command = if on { format!("\"{}\"", exe.display()) } else { String::new() };
    write_registry(RUN_KEY, RUN_NAME, &command)
}

const EXPLORER_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
/// The letters that Windows leaves free when pressed with the Windows key.
const FREE_LETTERS: PCWSTR = w!("DisabledHotkeys");

pub fn takes_win_v() -> bool {
    read_registry(EXPLORER_KEY, FREE_LETTERS).is_some_and(|letters| letters.contains('V'))
}

/// Windows only notices once Explorer restarts.
pub fn set_takes_win_v(on: bool) -> bool {
    let mut letters = read_registry(EXPLORER_KEY, FREE_LETTERS).unwrap_or_default();
    letters.retain(|letter| letter != 'V');
    if on {
        letters.push('V');
    }
    write_registry(EXPLORER_KEY, FREE_LETTERS, &letters)
}

/// Some people replace the taskbar and the desktop with another program, which must be left alone.
pub fn is_explorer() -> bool {
    clipboard::process_name(unsafe { GetShellWindow() })
        .is_some_and(|name| name.eq_ignore_ascii_case("explorer"))
}

/// Closes and opens the taskbar the way installers do. Takes a few seconds.
pub fn restart_explorer() {
    unsafe {
        let mut process = RM_UNIQUE_PROCESS::default();
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut process.dwProcessId));
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process.dwProcessId)
        else {
            return;
        };
        let [mut exit, mut kernel, mut user] = [FILETIME::default(); 3];
        let started = &mut process.ProcessStartTime;
        let _ = GetProcessTimes(handle, started, &mut exit, &mut kernel, &mut user);
        let _ = CloseHandle(handle);

        let mut session = 0;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        if RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())) != ERROR_SUCCESS {
            return;
        }
        if RmRegisterResources(session, None, Some(&[process]), None) == ERROR_SUCCESS {
            let _ = RmShutdown(session, 0, None);
            let _ = RmRestart(session, None, None);
        }
        let _ = RmEndSession(session);
        if GetShellWindow().is_invalid() {
            let _ = std::process::Command::new("explorer.exe").spawn();
        }
    }
}
