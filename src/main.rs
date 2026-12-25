//! Pasty keeps what you copy, to paste it again later.
//!
//! `--config <file>` uses another settings file, and keeps the history beside it.
#![windows_subsystem = "windows"]

mod clipboard;
mod code;
mod config;
mod draw;
mod history;
mod i18n;
mod images;
mod paint;
mod popup;
mod preview;
mod privacy;
mod settings;
mod shell;
mod shortcuts;
mod theme;

use config::Config;
use history::History;
use i18n::{Language, with};
use popup::Popup;
use preview::Preview;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const WM_TRAY: u32 = WM_APP;
const WM_PREVIEW: u32 = WM_APP + 1;
const WM_ALREADY_OPEN: u32 = WM_APP + 2;

/// Gives the app that gets the paste a moment to come to the front.
const PASTE_TIMER: usize = 1;
const PASTE_AFTER_MS: u32 = 40;

const OPEN_SHORTCUT: i32 = 1;
const SEQUENCE_SHORTCUT: i32 = 2;
const WIN_V_SHORTCUT: i32 = 3;

const MENU_OPEN: usize = 1;
const MENU_SETTINGS: usize = 2;
const MENU_EXIT: usize = 3;

const WINDOW_CLASS: PCWSTR = w!("PastyWindow");

static LOADED_PREVIEW: Mutex<Option<Preview>> = Mutex::new(None);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

struct App {
    window: HWND,
    config: Config,
    config_path: PathBuf,
    history: History,
    /// The items that the sequence shortcut pastes next, in order.
    queue: Vec<u64>,
    /// While on, every new copy joins the queue.
    collecting: bool,
    popup: Popup,
    tray: shell::Tray,
}

impl App {
    fn texts(&self) -> &'static Language {
        i18n::language(&self.config.language)
    }

    fn save(&self) {
        self.report(self.config.save(&self.config_path));
    }

    fn report<T>(&self, result: std::io::Result<T>) -> Option<T> {
        result.map_err(|e| self.tray.balloon(&with(self.texts().save_failed, e))).ok()
    }

    /// False if another app already uses one of the shortcuts.
    fn register_shortcuts(&self) -> bool {
        let win_v = if shell::takes_win_v() { "Win+V" } else { "" };
        let mut all_free = true;
        for (id, shortcut) in [
            (OPEN_SHORTCUT, self.config.open_shortcut.as_str()),
            (SEQUENCE_SHORTCUT, &self.config.sequence_shortcut),
            (WIN_V_SHORTCUT, win_v),
        ] {
            unsafe {
                let _ = UnregisterHotKey(Some(self.window), id);
                if let Some((modifiers, key)) = shortcuts::parse(shortcut) {
                    let modifiers = modifiers | MOD_NOREPEAT;
                    let result = RegisterHotKey(Some(self.window), id, modifiers, key);
                    // Windows+V is only free once Explorer restarts.
                    all_free &= result.is_ok() || id == WIN_V_SHORTCUT;
                }
            }
        }
        all_free
    }

    fn unregister_shortcuts(&self) {
        for id in [OPEN_SHORTCUT, SEQUENCE_SHORTCUT, WIN_V_SHORTCUT] {
            let _ = unsafe { UnregisterHotKey(Some(self.window), id) };
        }
    }

    fn on_copy(&mut self) {
        let Ok(Some(copied)) = clipboard::read(self.window) else {
            return;
        };
        let result = self.history.add(copied, self.config.limit);
        if let Some(id) = self.report(result)
            && self.collecting
            && !self.queue.contains(&id)
        {
            self.queue.push(id);
        }
        self.queue.retain(|id| self.history.get(*id).is_some());
        if self.popup.open {
            self.update_list();
        } else {
            free_memory(); // an image takes a lot of it for a moment
        }
    }

    /// Puts an item in the clipboard. False if that was not possible.
    fn copy_item(&self, id: u64, plain: bool) -> bool {
        let Some(parts) = self.report(self.history.parts(id)) else {
            return false;
        };
        let result = clipboard::write(self.window, &parts, plain);
        self.report(result.map_err(std::io::Error::other)).is_some()
    }

    fn paste_next(&mut self) {
        if self.queue.is_empty() {
            self.tray.balloon(self.texts().queue_empty);
            return;
        }
        let id = self.queue.remove(0);
        if self.popup.open {
            self.paste(id, false);
        } else if self.copy_item(id, false) {
            clipboard::press_paste();
        }
    }

    fn toggle_queue(&mut self, id: u64) {
        if self.queue.contains(&id) {
            self.queue.retain(|other| *other != id);
        } else {
            self.queue.push(id);
        }
    }
}

/// Runs `f` with the app, unless it is closed or already in use.
fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Gives back to Windows the memory that is not needed while waiting.
fn free_memory() {
    let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

fn open_menu(window: HWND) {
    let Some(texts) = with_app(|app| app.texts()) else {
        return;
    };
    let choice = unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        for (id, text) in
            [(MENU_OPEN, texts.open), (MENU_SETTINGS, texts.settings), (MENU_EXIT, texts.exit)]
        {
            let _ = AppendMenuW(menu, MF_STRING, id, &HSTRING::from(text));
        }
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        // Without this, the menu would not close with a click outside.
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
        let choice = TrackPopupMenu(menu, flags, mouse.x, mouse.y, None, window, None);
        let _ = DestroyMenu(menu);
        choice.0 as usize
    };
    match choice {
        MENU_OPEN => with_app(|app| app.open_popup(false)),
        MENU_SETTINGS => with_app(|app| app.open_popup(true)),
        MENU_EXIT => unsafe { DestroyWindow(window) }.ok(),
        _ => None,
    };
}

unsafe extern "system" fn window_proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match msg {
        WM_CLIPBOARDUPDATE => {
            with_app(App::on_copy);
        }
        WM_HOTKEY => {
            with_app(|app| match wp.0 as i32 {
                SEQUENCE_SHORTCUT => app.paste_next(),
                _ if app.popup.open => app.close_popup(),
                _ => app.open_popup(false),
            });
        }
        WM_TRAY => match lp.0 as u32 {
            WM_LBUTTONUP => {
                with_app(|app| app.open_popup(false));
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => open_menu(window),
            _ => {}
        },
        WM_ALREADY_OPEN => {
            with_app(|app| app.open_popup(false));
        }
        WM_TIMER if wp.0 == PASTE_TIMER => {
            let _ = unsafe { KillTimer(Some(window), PASTE_TIMER) };
            with_app(|app| app.finish_paste());
        }
        WM_PREVIEW => {
            let preview = LOADED_PREVIEW.lock().unwrap().take();
            if let Some(preview) = preview {
                with_app(|app| app.on_preview(preview));
            }
        }

        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(window), None) };
            with_app(App::paint);
        }
        WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => {
            with_app(App::close_popup);
        }
        WM_MOUSEMOVE => {
            with_app(|app| app.on_mouse_move(x, y));
        }
        WM_MOUSELEAVE => {
            with_app(App::on_mouse_leave);
        }
        WM_LBUTTONUP => {
            with_app(App::on_click);
        }
        WM_MOUSEWHEEL => {
            with_app(|app| app.on_wheel((wp.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32));
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if with_app(|app| app.on_key(VIRTUAL_KEY(wp.0 as u16))) != Some(true) {
                return unsafe { DefWindowProcW(window, msg, wp, lp) };
            }
        }
        WM_CHAR => {
            with_app(|app| app.on_char(wp.0 as u16));
        }
        WM_IME_STARTCOMPOSITION => {
            with_app(|app| app.place_ime());
            return unsafe { DefWindowProcW(window, msg, wp, lp) };
        }
        WM_NCHITTEST if with_app(|app| app.is_handle(x, y)) == Some(true) => {
            return LRESULT(HTCAPTION as isize);
        }
        WM_MOVE => {
            with_app(|app| app.on_move(x, y));
        }
        WM_EXITSIZEMOVE => {
            with_app(|app| app.save());
        }

        WM_DESTROY => {
            with_app(|app| app.tray.remove());
            APP.with(|app| app.take());
            unsafe { PostQuitMessage(0) };
        }
        // Explorer restarted, maybe to leave Windows+V free.
        _ if Some(&msg) == TASKBAR_CREATED.get() => {
            with_app(|app| {
                app.tray.add();
                app.register_shortcuts();
            });
        }
        _ => return unsafe { DefWindowProcW(window, msg, wp, lp) },
    }
    LRESULT(0)
}

fn run() -> Result<()> {
    let mut config_path = std::env::current_exe().unwrap_or_default().with_file_name("pasty.ini");
    let mut uses_own_config = true;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config"
            && let Some(path) = args.next()
        {
            config_path = path.into();
            uses_own_config = false;
        }
    }

    unsafe {
        let _single_instance = CreateMutexW(None, false, w!("Pasty.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(other) = FindWindowW(WINDOW_CLASS, None) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(other), WM_ALREADY_OPEN, WPARAM(0), LPARAM(0));
            }
            return Ok(());
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;

        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        });
        let _ = TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            WINDOW_CLASS,
            w!("Pasty"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;

        let is_first_run = !config_path.exists();
        APP.set(Some(App {
            window,
            config: Config::load(&config_path),
            history: History::load(config_path.with_file_name("history")),
            config_path,
            queue: Vec::new(),
            collecting: false,
            popup: Popup::default(),
            tray: shell::Tray::new(window, instance, WM_TRAY)?,
        }));
        with_app(|app| {
            if !app.register_shortcuts() {
                app.tray.balloon(app.texts().shortcut_taken);
            } else if is_first_run {
                app.tray.balloon(&with(app.texts().first_run, &app.config.open_shortcut));
            }
            if is_first_run {
                app.save();
            }
        });
        AddClipboardFormatListener(window)?;

        // If the program was moved, this corrects its place in the startup list.
        if uses_own_config && shell::starts_with_windows() {
            shell::set_start_with_windows(true);
        }
        free_memory();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        let text = HSTRING::from(with(i18n::language("auto").launch_failed, e));
        unsafe { MessageBoxW(None, &text, w!("Pasty"), MB_ICONERROR) };
    }
}
