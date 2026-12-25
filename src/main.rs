//! Cesvy keeps what you copy, to paste it again later.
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
mod keyboard;
mod notice;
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
use std::fmt::Display;
use std::io::ErrorKind;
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
use windows::core::{Error, HRESULT, HSTRING, PCWSTR, w};

const WM_TRAY: u32 = WM_APP;
const WM_PREVIEW: u32 = WM_APP + 1;
const WM_ALREADY_OPEN: u32 = WM_APP + 2;
/// These two come with the code of the error.
const WM_RESTART_FAILED: u32 = WM_APP + 3;
const WM_SOUND_FAILED: u32 = WM_APP + 4;

/// Gives the app that gets the paste a moment to come to the front.
const PASTE_TIMER: usize = 1;
const PASTE_AFTER_MS: u32 = 40;

const OPEN_SHORTCUT: i32 = 1;
const SEQUENCE_SHORTCUT: i32 = 2;
const WIN_V_SHORTCUT: i32 = 3;
const PAUSE_SHORTCUT: i32 = 4;

const MENU_OPEN: usize = 1;
const MENU_SETTINGS: usize = 2;
const MENU_EXIT: usize = 3;
const MENU_PAUSE: usize = 4;

const WINDOW_CLASS: PCWSTR = w!("CesvyWindow");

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
    /// While on, nothing that is copied is kept. Ends with the program.
    paused: bool,
    popup: Popup,
    tray: shell::Tray,
}

impl App {
    fn texts(&self) -> &'static Language {
        i18n::language(&self.config.language)
    }

    fn save(&self) {
        self.report(self.config.save(&self.config_path), self.texts().save_failed);
    }

    fn notify(&self, text: &str) {
        let theme = &theme::THEMES[theme::index(&self.config.theme)];
        let _ = notice::show(text, theme, self.texts().code);
    }

    /// Tells the user about an error, with the reason in the `{}` of the text.
    fn report<T, E: Display>(&self, result: Result<T, E>, text: &str) -> Option<T> {
        result.map_err(|e| self.notify(&with(text, e))).ok()
    }

    /// Why something that was kept cannot be read.
    fn reason(&self, e: &std::io::Error) -> String {
        match e.kind() {
            ErrorKind::InvalidData => self.texts().damaged.into(),
            _ => e.to_string(),
        }
    }

    /// Like `report`, and says which app is in the way if the clipboard is in use.
    fn report_clipboard<T>(&self, result: windows::core::Result<T>, text: &str) -> Option<T> {
        let reason = |e| match clipboard::holder() {
            Some(app) => with(self.texts().clipboard_busy, app),
            None => format!("{e}"),
        };
        self.report(result.map_err(reason), text)
    }

    /// Says what is wrong if one of the shortcuts does not work.
    fn register_shortcuts(&self) -> Option<String> {
        let t = self.texts();
        let Config { open_shortcut, sequence_shortcut, pause_shortcut, .. } = &self.config;
        let chosen = [open_shortcut, sequence_shortcut, pause_shortcut].map(String::as_str);
        let takes_win_v = shell::takes_win_v();
        let is_chosen = chosen.contains(&"Win+V");
        let win_v = if takes_win_v && !is_chosen { "Win+V" } else { "" };
        keyboard::hook_win_v((takes_win_v || is_chosen) && !shell::is_explorer());
        let mut problem = None;
        for (id, shortcut) in [
            (OPEN_SHORTCUT, chosen[0]),
            (SEQUENCE_SHORTCUT, chosen[1]),
            (PAUSE_SHORTCUT, chosen[2]),
            (WIN_V_SHORTCUT, win_v),
        ] {
            unsafe {
                let _ = UnregisterHotKey(Some(self.window), id);
                if shortcut.is_empty() {
                    continue;
                }
                let Some((modifiers, key)) = shortcuts::parse(shortcut) else {
                    problem = Some(format!("{shortcut}: {}", t.shortcut_invalid));
                    continue;
                };
                if RegisterHotKey(Some(self.window), id, modifiers | MOD_NOREPEAT, key).is_err() {
                    let is_windows = shortcut == "Win+V" && !takes_win_v && shell::is_explorer();
                    let is_repeated = chosen.iter().filter(|s| **s == shortcut).count() > 1;
                    problem = Some(if is_repeated {
                        with(t.shortcut_repeated, shortcut)
                    } else if is_windows {
                        t.win_v_taken.to_string()
                    } else {
                        with(t.shortcut_taken, shortcut)
                    });
                }
            }
        }
        problem
    }

    fn unregister_shortcuts(&self) {
        for id in [OPEN_SHORTCUT, SEQUENCE_SHORTCUT, PAUSE_SHORTCUT, WIN_V_SHORTCUT] {
            let _ = unsafe { UnregisterHotKey(Some(self.window), id) };
        }
    }

    fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        let t = self.texts();
        self.tray.set_tip(if self.paused { t.paused } else { "Cesvy" });
        self.notify(if self.paused { t.paused } else { t.resumed });
        self.repaint();
    }

    /// Removes what is older than the settings say. Not while they are open, so that going through
    /// the choices removes nothing.
    fn remove_old(&mut self) {
        if self.popup.settings.is_some() {
            return;
        }
        for id in self.history.older_than(self.config.keep_days) {
            let result = self.history.remove(id);
            if self.report(result, self.texts().delete_failed).is_none() {
                break;
            }
        }
        self.queue.retain(|id| self.history.get(*id).is_some());
    }

    fn on_copy(&mut self) {
        if self.paused {
            return;
        }
        let t = self.texts();
        let copied = clipboard::read(self.window, &self.config.ignored);
        let copied = self.report_clipboard(copied, t.copy_failed);
        let Some(copied) = copied.flatten() else {
            return;
        };
        self.remove_old();
        let result = self.history.add(copied, self.config.limit);
        if let Some(id) = self.report(result, t.save_failed)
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
        let t = self.texts();
        let Some(parts) =
            self.report(self.history.parts(id).map_err(|e| self.reason(&e)), t.paste_failed)
        else {
            return false;
        };
        let result = clipboard::write(self.window, &parts, plain);
        self.report_clipboard(result, t.paste_failed).is_some()
    }

    fn press_paste(&self) {
        let front = unsafe { GetForegroundWindow() };
        if clipboard::is_protected(front) {
            self.notify(&with(self.texts().paste_blocked, clipboard::app_name(front)));
        } else {
            clipboard::press_paste();
        }
    }

    fn paste_next(&mut self) {
        if self.queue.is_empty() {
            self.notify(self.texts().queue_empty);
            return;
        }
        let id = self.queue.remove(0);
        if self.popup.open {
            self.paste(id, self.config.plain_paste);
        } else if self.copy_item(id, self.config.plain_paste) {
            self.press_paste();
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
    let Some((texts, paused)) = with_app(|app| (app.texts(), app.paused)) else {
        return;
    };
    let choice = unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        for (id, text) in [
            (MENU_OPEN, texts.open),
            (MENU_PAUSE, texts.pause),
            (MENU_SETTINGS, texts.settings),
            (MENU_EXIT, texts.exit),
        ] {
            let mark = if id == MENU_PAUSE && paused { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, MF_STRING | mark, id, &HSTRING::from(text));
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
        MENU_PAUSE => with_app(App::toggle_pause),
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
                _ if app.is_capturing() => {
                    app.on_settings_key(VK_V);
                }
                SEQUENCE_SHORTCUT => app.paste_next(),
                PAUSE_SHORTCUT => app.toggle_pause(),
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
        WM_RESTART_FAILED => {
            let e = Error::from_hresult(HRESULT(wp.0 as i32));
            with_app(|app| app.notify(&with(app.texts().restart_failed, e)));
        }
        WM_SOUND_FAILED => {
            let e = Error::from_hresult(HRESULT(wp.0 as i32));
            with_app(|app| app.on_sound_failed(e));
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
            with_app(App::on_focus_lost);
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
        WM_KEYUP | WM_SYSKEYUP => {
            with_app(|app| app.on_key_up(VIRTUAL_KEY(wp.0 as u16)));
            return unsafe { DefWindowProcW(window, msg, wp, lp) };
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
                if let Some(problem) = app.register_shortcuts() {
                    app.notify(&problem);
                }
            });
        }
        _ => return unsafe { DefWindowProcW(window, msg, wp, lp) },
    }
    LRESULT(0)
}

fn run() -> windows::core::Result<()> {
    let mut config_path = std::env::current_exe().unwrap_or_default().with_file_name("cesvy.ini");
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
        let _single_instance = CreateMutexW(None, false, w!("Cesvy.SingleInstance"))?;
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
            w!("Cesvy"),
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
        let config = Config::load(&config_path);
        let (history, unreadable) = History::load(config_path.with_file_name("history"));
        APP.set(Some(App {
            window,
            config: config.as_ref().cloned().unwrap_or_default(),
            history,
            config_path,
            queue: Vec::new(),
            collecting: false,
            paused: false,
            popup: Popup::default(),
            tray: shell::Tray::new(window, instance, WM_TRAY)?,
        }));
        with_app(|app| {
            app.remove_old();
            let t = app.texts();
            let mut problems: Vec<_> = app.register_shortcuts().into_iter().collect();
            if let Err(e) = &config {
                problems.push(with(&with(t.read_failed, "cesvy.ini"), app.reason(e)));
            }
            if let Some(e) = unreadable.first() {
                let items = format!("history ({})", unreadable.len());
                problems.push(with(&with(t.read_failed, items), app.reason(e)));
            }
            if !problems.is_empty() {
                app.notify(&problems.join("\n"));
            } else if is_first_run {
                app.notify(&with(t.first_run, &app.config.open_shortcut));
            }
            if is_first_run {
                app.save();
            }
        });
        AddClipboardFormatListener(window)?;

        // If the program was moved, this corrects its place in the startup list.
        if uses_own_config && shell::starts_with_windows() {
            let result = shell::set_start_with_windows(true);
            with_app(|app| app.report(result, app.texts().registry_failed));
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
        unsafe { MessageBoxW(None, &text, w!("Cesvy"), MB_ICONERROR) };
    }
}
