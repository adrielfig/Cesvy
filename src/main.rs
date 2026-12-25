//! Cesvy keeps what you copy, to paste it again later.
//!
//! `--config <file>` uses another settings file, and keeps the history beside it.
#![windows_subsystem = "windows"]

mod backup;
mod clipboard;
mod code;
mod config;
mod crypt;
mod draw;
mod files;
mod history;
mod i18n;
mod ignored;
mod images;
mod keyboard;
mod notice;
mod paint;
mod pane;
mod password;
mod popup;
mod preview;
mod privacy;
mod settings;
mod shell;
mod shortcuts;
mod theme;
mod update;

use backup::{Done, Job};
use config::{Config, LIMITS, Problem};
use history::{History, now};
use i18n::{Language, with};
use password::Purpose;
use popup::Popup;
use preview::Preview;
use settings::SettingsPage;
use std::cell::RefCell;
use std::fmt::Display;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use update::{Answer, Release};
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
const WM_CHOOSE_FILE: u32 = WM_APP + 5;
const WM_JOB_DONE: u32 = WM_APP + 6;
const WM_UPDATE: u32 = WM_APP + 7;

/// Gives the app that gets the paste a moment to come to the front.
const PASTE_TIMER: usize = 1;
const PASTE_AFTER_MS: u32 = 40;
const UPDATE_TIMER: usize = 2;

const OPEN_SHORTCUT: i32 = 1;
const SEQUENCE_SHORTCUT: i32 = 2;
const PAUSE_SHORTCUT: i32 = 3;
/// Only while a shortcut is being chosen.
const CAPTURE_SHORTCUT: i32 = 4;

const MENU_OPEN: usize = 1;
const MENU_SETTINGS: usize = 2;
const MENU_EXIT: usize = 3;
const MENU_PAUSE: usize = 4;

const WINDOW_CLASS: PCWSTR = w!("CesvyWindow");

static LOADED_PREVIEW: Mutex<Option<Preview>> = Mutex::new(None);
static DONE_JOB: Mutex<Option<std::io::Result<Done>>> = Mutex::new(None);
static UPDATE_ANSWER: Mutex<Option<Answer>> = Mutex::new(None);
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
    /// The settings could not be read, so nothing is deleted because of the usual limit.
    lost_limit: bool,
    /// What the user chooses in a window of Windows, and the password for the file.
    choosing: Option<(shell::Choice, Option<String>)>,
    /// The history is being exported or imported.
    is_working: bool,
    /// `None` until GitHub answers.
    newest: Option<Release>,
    is_updating: bool,
    /// The user pressed the button, and wants to know how it ends.
    waits_for_update: bool,
    /// The new version is in place, and opens the next time.
    is_update_ready: bool,
    /// Why the last look for a newer version failed.
    update_problem: Option<String>,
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
        let _ = notice::show(text, theme, self.config.size, self.texts().code);
    }

    /// Tells the user about an error, with the reason in the `{}` of the text.
    fn report<T, E: Display>(&self, result: Result<T, E>, text: &str) -> Option<T> {
        result.map_err(|e| self.notify(&with(text, e))).ok()
    }

    /// Why something that was kept cannot be read.
    fn reason(&self, e: &std::io::Error) -> String {
        match e.kind() {
            ErrorKind::InvalidData => self.texts().damaged.into(),
            ErrorKind::FileTooLarge => self.texts().too_large.into(),
            _ => e.to_string(),
        }
    }

    /// Like `report`, and says which app is in the way if the clipboard is in use.
    fn report_clipboard<T>(&self, result: windows::core::Result<T>, text: &str) -> Option<T> {
        let reason = |e: Error| match clipboard::holder() {
            Some(app) => with(self.texts().clipboard_busy, app),
            None if e.code() == ERROR_FILE_TOO_LARGE.to_hresult() => {
                self.texts().too_large.to_string()
            }
            None => format!("{e}"),
        };
        self.report(result.map_err(reason), text)
    }

    /// Says what is wrong if one of the shortcuts does not work.
    fn register_shortcuts(&self) -> Option<String> {
        let t = self.texts();
        let chosen = self.config.shortcuts();
        keyboard::hook_win_v(chosen.contains(&"Win+V") && !shell::is_explorer(), VK_V);
        let mut problem = None;
        for (id, shortcut) in [
            (OPEN_SHORTCUT, chosen[0]),
            (SEQUENCE_SHORTCUT, chosen[1]),
            (PAUSE_SHORTCUT, chosen[2]),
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
                    let is_windows =
                        shortcut == "Win+V" && !shell::is_win_v_free() && shell::is_explorer();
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
        for id in [OPEN_SHORTCUT, SEQUENCE_SHORTCUT, PAUSE_SHORTCUT, CAPTURE_SHORTCUT] {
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

    /// Called once the history is there, at the start or after the password. Says what is wrong.
    fn on_history_read(&mut self, unreadable: &[std::io::Error]) -> Option<String> {
        if self.lost_limit {
            self.config.limit = self.config.limit.max(self.history.unpinned()).min(*LIMITS.end());
            self.lost_limit = false;
            self.save();
        }
        self.remove_old();
        let e = unreadable.first()?;
        let items = format!("history ({})", unreadable.len());
        Some(with(&with(self.texts().read_failed, items), self.reason(e)))
    }

    /// Asks for a file in a window of Windows, which works while the app is not in use.
    fn choose_file(&mut self, choice: shell::Choice, password: Option<String>) {
        self.choosing = Some((choice, password));
        let window = Some(self.window);
        let _ = unsafe { PostMessageW(window, WM_CHOOSE_FILE, WPARAM(0), LPARAM(0)) };
    }

    fn on_file_chosen(&mut self, path: windows::core::Result<Option<PathBuf>>) {
        let Some((choice, password)) = self.choosing.take() else {
            return;
        };
        self.popup.password = None;
        self.repaint();
        let Some(path) = self.report(path, self.texts().export_failed).flatten() else {
            return;
        };
        match choice {
            shell::Choice::ExportFolder => self.start_job(Job::Files(path)),
            shell::Choice::SaveExport => {
                self.start_job(Job::Protected(path, password.unwrap_or_default()));
            }
            shell::Choice::OpenExport => self.ask_password(Purpose::Import(path)),
        }
    }

    /// Exports or imports on a thread of its own, because it can take a while.
    fn start_job(&mut self, job: Job) {
        self.popup.password = None;
        self.is_working = true;
        self.set_note(Some(self.texts().working.into()));
        self.repaint();
        let (mut history, window) = (self.history.clone(), self.window.0 as isize);
        std::thread::spawn(move || unsafe {
            *DONE_JOB.lock().unwrap() = Some(backup::run(&mut history, &job));
            let window = Some(HWND(window as *mut _));
            let _ = PostMessageW(window, WM_JOB_DONE, WPARAM(0), LPARAM(0));
        });
    }

    fn on_job_done(&mut self, done: std::io::Result<Done>) {
        let t = self.texts();
        self.is_working = false;
        self.set_note(None);
        match done {
            Ok(Done::Exported(count, path)) => {
                self.notify(&with(&with(t.exported, count), path.display()));
            }
            Ok(Done::Imported(ids)) => {
                self.history.read_items();
                let result = self.history.trim(self.config.limit);
                self.report(result, t.delete_failed);
                for id in self.history.older_than(self.config.keep_days) {
                    let _ = self.history.remove(id);
                }
                let kept = ids.iter().filter(|id| self.history.get(**id).is_some()).count();
                self.notify(&with(&with(t.imported, kept), ids.len()));
                self.update_list();
            }
            Err(e) if e.kind() == ErrorKind::InvalidInput => self.notify(t.password_wrong),
            Err(e) => self.notify(&with(t.export_failed, self.reason(&e))),
        }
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
        if self.paused || self.history.is_locked() {
            return;
        }
        let t = self.texts();
        let copied = clipboard::read(self.window, &self.config);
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
        if self.history.is_locked() {
            self.open_popup(None);
            return;
        }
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
        MENU_OPEN => with_app(|app| app.open_popup(None)),
        MENU_PAUSE => with_app(App::toggle_pause),
        MENU_SETTINGS => with_app(|app| app.open_popup(Some(SettingsPage::default()))),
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
                _ => app.open_popup(None),
            });
        }
        WM_TRAY => match lp.0 as u32 {
            WM_LBUTTONUP => {
                with_app(|app| app.open_popup(None));
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => open_menu(window),
            _ => {}
        },
        WM_ALREADY_OPEN => {
            with_app(|app| app.open_popup(None));
        }
        WM_TIMER if wp.0 == PASTE_TIMER => {
            let _ = unsafe { KillTimer(Some(window), PASTE_TIMER) };
            with_app(|app| app.finish_paste());
        }
        WM_TIMER if wp.0 == UPDATE_TIMER => {
            with_app(App::on_update_timer);
        }
        WM_RESTART_FAILED => {
            let e = Error::from_hresult(HRESULT(wp.0 as i32));
            with_app(|app| app.notify(&with(app.texts().restart_failed, e)));
        }
        WM_SOUND_FAILED => {
            let e = Error::from_hresult(HRESULT(wp.0 as i32));
            with_app(|app| app.on_sound_failed(e));
        }
        WM_CHOOSE_FILE => {
            let choice = with_app(|app| app.choosing.as_ref().map(|(choice, _)| *choice));
            if let Some(choice) = choice.flatten() {
                let path = shell::choose(window, choice);
                with_app(|app| app.on_file_chosen(path));
            }
        }
        WM_JOB_DONE => {
            let done = DONE_JOB.lock().unwrap().take();
            if let Some(done) = done {
                with_app(|app| app.on_job_done(done));
            }
        }
        WM_UPDATE => {
            let answer = UPDATE_ANSWER.lock().unwrap().take();
            if let Some(answer) = answer {
                with_app(|app| app.on_update_answer(answer));
            }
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

/// Also says why some items could not be read, and where an older history was put aside.
fn load_history(folder: &Path) -> std::io::Result<(History, Vec<std::io::Error>, Option<PathBuf>)> {
    match History::load(folder.into()) {
        // Another Windows user or computer. The old one stays, for whoever can still open it.
        Err(e) if e.kind() == ErrorKind::InvalidData => {
            let aside = folder.with_file_name(format!("history-{}", now() / 1000));
            std::fs::rename(folder, &aside)?;
            let (history, unreadable) = History::load(folder.into())?;
            Ok((history, unreadable, Some(aside)))
        }
        result => result.map(|(history, unreadable)| (history, unreadable, None)),
    }
}

fn create_window(instance: HINSTANCE) -> windows::core::Result<HWND> {
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        });
        CreateWindowExW(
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
        )
    }
}

fn run() -> windows::core::Result<()> {
    let mut config_path = std::env::current_exe().unwrap_or_default().with_file_name("cesvy.ini");
    let mut uses_own_config = true;
    let mut waits_for_old = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config"
            && let Some(path) = args.next()
        {
            config_path = path.into();
            uses_own_config = false;
        }
        waits_for_old |= arg == update::UPDATED;
    }
    let was_updated = update::remove_old(waits_for_old);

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
        let _ = TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let window = create_window(instance)?;

        let is_first_run = !config_path.exists();
        let (config, problem) = Config::load(&config_path);
        let (history, unreadable, aside) = load_history(&config_path.with_file_name("history"))?;
        APP.set(Some(App {
            window,
            config,
            history,
            config_path,
            queue: Vec::new(),
            collecting: false,
            paused: false,
            lost_limit: is_first_run || matches!(problem, Some(Problem::Lost(_))),
            choosing: None,
            is_working: false,
            newest: None,
            is_updating: false,
            waits_for_update: false,
            is_update_ready: false,
            update_problem: None,
            popup: Popup::default(),
            tray: shell::Tray::new(window, instance, WM_TRAY)?,
        }));
        with_app(|app| {
            let t = app.texts();
            // Up to 1.6.0, Windows+V was a setting of its own.
            let had_win_v = shell::is_win_v_free() && !app.config.shortcuts().contains(&"Win+V");
            if had_win_v {
                app.config.open_shortcut = "Win+V".into();
            }
            let mut messages = Vec::new();
            if was_updated {
                messages.push(with(t.updated, update::CURRENT));
            }
            messages.extend(app.register_shortcuts());
            if let Some(Problem::CopyUsed(e) | Problem::Lost(e)) = &problem {
                let used = if app.lost_limit { t.defaults_used } else { t.copy_used };
                let failed = with(&with(t.read_failed, "cesvy.ini"), app.reason(e));
                messages.push(format!("{failed} {used}"));
            }
            if let Some(folder) = &aside {
                messages.push(with(t.history_unreadable, folder.display()));
            }
            if app.history.is_locked() {
                app.tray.set_tip(t.password_unlock);
            } else {
                messages.extend(app.on_history_read(&unreadable));
            }
            if is_first_run || had_win_v || problem.is_some() {
                app.save();
            }
            if !messages.is_empty() {
                app.notify(&messages.join("\n"));
            }
            if app.history.is_locked() || is_first_run {
                app.open_popup(is_first_run.then(SettingsPage::for_setup));
            }
        });
        AddClipboardFormatListener(window)?;
        SetTimer(Some(window), UPDATE_TIMER, update::FIRST_LOOK_MS, None);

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
