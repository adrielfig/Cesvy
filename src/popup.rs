//! The window with the history: what it shows and what the mouse and the keyboard do in it.
//!
//! Painting also notes in `targets` where everything clickable is, and the mouse looks it up there.

use crate::config::{Mode, Position};
use crate::draw::{Canvas, Rect};
use crate::history::{TABS, Tab};
use crate::i18n::with;
use crate::password::{LOCK_SIZE, PasswordPage, Purpose};
use crate::preview::{self, Body, Preview, Request};
use crate::settings::{SETTINGS_SIZE, Setting, SettingsPage};
use crate::theme;
use crate::{
    App, LOADED_PREVIEW, PASTE_AFTER_MS, PASTE_TIMER, WM_PREVIEW, WM_SOUND_FAILED, clipboard,
    free_memory,
};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, HSTRING, implement};

/// The room around the window for its shadow.
pub const SHADOW: f32 = 16.0;
pub const TOP_BAR: f32 = 44.0;
pub const PANE: f32 = 440.0;
const WHEEL_STEP: f32 = 90.0;

/// Symbols of the font "Segoe MDL2 Assets".
pub mod icon {
    pub const BACK: char = '\u{e72b}';
    pub const CLOSE: char = '\u{e8bb}';
    pub const DELETE: char = '\u{e74d}';
    pub const FILES: char = '\u{e8b7}';
    pub const IMAGE: char = '\u{e8b9}';
    pub const LOCK: char = '\u{e72e}';
    pub const LINK: char = '\u{e71b}';
    pub const NEXT: char = '\u{e76c}';
    pub const PAUSE: char = '\u{e769}';
    pub const PASTE: char = '\u{e77f}';
    pub const PIN: char = '\u{e718}';
    pub const PLAY: char = '\u{e768}';
    pub const PREVIOUS: char = '\u{e76b}';
    pub const QUEUE: char = '\u{e8fd}';
    pub const SEARCH: char = '\u{e721}';
    pub const SETTINGS: char = '\u{e713}';
    pub const STOP: char = '\u{e71a}';
    pub const TEXT: char = '\u{e8d2}';
    pub const ALL: char = '\u{e8a9}';
}

/// How each size of the window looks.
pub struct Look {
    pub width: f32,
    pub height: f32,
    pub row: f32,
    /// A second line with the app and the time, and a picture or a symbol at the left.
    pub detailed: bool,
    pub top_bar: bool,
    pub tabs: bool,
    pub footer: bool,
    /// The preview is always open.
    pub pane: bool,
}

pub fn look(mode: Mode) -> Look {
    let full = Look {
        width: 400.0,
        height: 600.0,
        row: 56.0,
        detailed: true,
        top_bar: true,
        tabs: true,
        footer: true,
        pane: true,
    };
    match mode {
        Mode::Full => full,
        Mode::Normal => Look { height: 540.0, pane: false, ..full },
        Mode::Compact => Look {
            width: 340.0,
            height: 420.0,
            row: 34.0,
            detailed: false,
            tabs: false,
            footer: false,
            pane: false,
            ..full
        },
        Mode::Minimal => Look {
            width: 300.0,
            height: 340.0,
            row: 28.0,
            detailed: false,
            top_bar: false,
            tabs: false,
            footer: false,
            pane: false,
        },
    }
}

/// Something that can be clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Row(usize),
    Pin(usize),
    Queue(usize),
    Delete(usize),
    Tab(Tab),
    Collect,
    /// Only there while paused.
    Resume,
    Settings,
    Back,
    Close,
    /// The preview, which only scrolls.
    Pane,
    Sound,
    Theme(usize),
    Step(Setting, i32),
    Press(Setting),
    /// A part of the settings.
    Part(usize),
    /// A program in the list of those to ignore.
    App(usize),
    /// The button after the password.
    Confirm,
}

/// A preview ready to be drawn.
pub struct Shown {
    pub preview: Preview,
    pub paragraph: Option<IDWriteTextLayout>,
    pub picture: Option<ID2D1Bitmap>,
    pub height: f32,
}

#[derive(Default)]
pub struct Popup {
    pub open: bool,
    /// The app in front before the window opened, which gets what is pasted.
    pub previous: HWND,
    /// The corner of the window on the screen, without the shadow and the preview.
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    /// Less than usual when the screen is small.
    pub height: f32,
    pub canvas: Option<Canvas>,
    pub targets: Vec<(Rect, Target)>,
    pub hover: Option<Target>,
    pub mouse: (i32, i32),
    /// The empty part of the top bar, which moves the window.
    pub handle: Rect,

    pub search: String,
    /// The last thing used was the keyboard, so a space is part of the search.
    pub typing: bool,
    pub half_character: Option<u16>,
    pub tab: Option<Tab>,
    pub items: Vec<u64>,
    pub selected: usize,
    pub scroll: f32,
    pub list: Rect,
    pub thumbs: HashMap<u64, Option<ID2D1Bitmap>>,

    /// The preview was opened with the space key.
    pub peek: bool,
    pub pane_on_left: bool,
    pub pane: Rect,
    pub pane_scroll: f32,
    pub page: u32,
    pub shown: Option<Shown>,
    pub loading: bool,
    pub player: Option<IMFPMediaPlayer>,

    pub settings: Option<SettingsPage>,
    /// Covers everything else, also the settings.
    pub password: Option<PasswordPage>,
}

impl App {
    /// Opens the history or a page of the settings.
    pub fn open_popup(&mut self, page: Option<SettingsPage>) {
        if self.is_in_setup() {
            let _ = unsafe { SetForegroundWindow(self.window) };
            return;
        }
        self.popup.password = None;
        self.popup.settings = page;
        if self.history.is_locked() {
            self.popup.settings = None;
            self.ask_password(Purpose::Unlock);
        }
        if !self.popup.open {
            self.popup.previous = unsafe { GetForegroundWindow() };
            self.popup.open = true;
            self.place_popup();
        }
        self.remove_old();
        self.update_list();
        self.resize();
        unsafe {
            // Only a mouse that moves chooses an item: Enter pastes the newest one.
            let mut mouse = POINT::default();
            let _ = GetCursorPos(&mut mouse);
            let _ = ScreenToClient(self.window, &mut mouse);
            self.popup.mouse = (mouse.x, mouse.y);
            let _ = ShowWindow(self.window, SW_SHOW);
            let _ = SetForegroundWindow(self.window);
        }
    }

    pub fn close_popup(&mut self) {
        if !self.popup.open {
            return;
        }
        if self.is_capturing() {
            self.register_shortcuts();
        }
        if self.is_in_setup() {
            self.notify(&with(self.texts().first_run, &self.config.open_shortcut));
        }
        self.popup.settings = None;
        self.remove_old();
        self.stop_sound();
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
        // The drawings, the pictures and the list go away with it.
        self.popup = Popup { previous: self.popup.previous, ..Popup::default() };
        free_memory();
    }

    pub fn repaint(&self) {
        if self.popup.open {
            let _ = unsafe { InvalidateRect(Some(self.window), None, false) };
        }
    }

    pub fn show_settings(&mut self, show: bool) {
        self.popup.settings = show.then(SettingsPage::default);
        self.popup.hover = None;
        self.remove_old();
        self.update_list();
        self.resize();
    }

    pub fn has_pane(&self) -> bool {
        self.popup.settings.is_none()
            && self.popup.password.is_none()
            && (self.popup.peek || look(self.config.mode).pane)
    }

    pub fn popup_size(&self) -> (f32, f32) {
        let look = look(self.config.mode);
        if self.popup.settings.is_some() {
            SETTINGS_SIZE
        } else if self.popup.password.is_some() {
            LOCK_SIZE
        } else {
            (look.width, look.height)
        }
    }

    /// Chooses where the window opens.
    fn place_popup(&mut self) {
        let mut mouse = POINT::default();
        let _ = unsafe { GetCursorPos(&mut mouse) };
        let is_alone = self.is_in_setup() || self.popup.password.is_some();
        let position = if is_alone { Position::Center } else { self.config.position };
        let near = match position {
            Position::Last => POINT { x: self.config.last_x, y: self.config.last_y },
            _ => mouse,
        };
        let (screen, scale) = screen_at(near);
        self.popup.scale = scale;

        let (width, height) = self.popup_size();
        let pane = if self.has_pane() { PANE } else { 0.0 };
        let (width, height) = (((width + pane) * scale) as i32, (height * scale) as i32);
        let margin = (12.0 * scale) as i32;
        let middle_x = (screen.left + screen.right - width) / 2;
        let middle_y = (screen.top + screen.bottom - height) / 2;
        (self.popup.x, self.popup.y) = match position {
            Position::Mouse | Position::Last => (near.x, near.y),
            Position::Center => (middle_x, middle_y),
            Position::Top => (middle_x, screen.top + margin),
            Position::Bottom => (middle_x, screen.bottom - margin - height),
            Position::Left => (screen.left + margin, middle_y),
            Position::Right => (screen.right - margin - width, middle_y),
        };
    }

    /// Fits the window to what it shows, inside the screen, and draws it.
    pub fn resize(&mut self) {
        let popup = &self.popup;
        let (screen, _) = screen_at(POINT { x: popup.x, y: popup.y });
        let pixels = |size: f32| (size * popup.scale) as i32;
        let (width, height) = self.popup_size();
        let height = height.min((screen.bottom - screen.top) as f32 / popup.scale - 16.0);
        let pane = if self.has_pane() { PANE } else { 0.0 };

        // The list stays where it is, so that the mouse stays over the same item.
        let fits_right = popup.x + pixels(width + pane) <= screen.right;
        let pane_on_left = !fits_right && popup.x - pixels(pane) >= screen.left;
        let right = screen.right - pixels(if pane_on_left { width } else { width + pane });
        let left = screen.left + if pane_on_left { pixels(pane) } else { 0 };
        let x = popup.x.min(right).max(left);
        let y = popup.y.min(screen.bottom - pixels(height)).max(screen.top);

        let size =
            SIZE { cx: pixels(width + pane + 2.0 * SHADOW), cy: pixels(height + 2.0 * SHADOW) };
        let theme = &theme::THEMES[theme::index(&self.config.theme)];
        let canvas = Canvas::new(size, popup.scale, theme, self.texts().code);

        let popup = &mut self.popup;
        (popup.x, popup.y, popup.pane_on_left) = (x, y, pane_on_left);
        popup.height = height;
        popup.canvas = canvas.ok();
        popup.thumbs.clear(); // they belong to the canvas
        if let Some(shown) = popup.shown.take() {
            self.show_preview(shown.preview);
        }
        self.update_preview();
        self.paint();
    }

    pub fn update_list(&mut self) {
        let popup = &mut self.popup;
        let selected = popup.items.get(popup.selected).copied();
        popup.items = self.history.find(popup.tab.unwrap_or(Tab::All), &popup.search);
        let kept = popup.items.iter().position(|id| Some(*id) == selected);
        let last = popup.items.len().saturating_sub(1);
        popup.selected = kept.unwrap_or(popup.selected).min(last);
        if kept.is_none() {
            popup.page = 0;
            popup.pane_scroll = 0.0;
        }
        self.limit_scroll();
        self.update_preview();
        self.repaint();
    }

    pub fn selected(&self) -> Option<u64> {
        self.popup.items.get(self.popup.selected).copied()
    }

    fn select(&mut self, index: usize) {
        if index != self.popup.selected {
            self.popup.selected = index;
            self.popup.page = 0;
            self.popup.pane_scroll = 0.0;
            self.stop_sound();
            self.update_preview();
            self.repaint();
        }
    }

    /// Moves the selection with the keyboard, and scrolls to it.
    fn move_selection(&mut self, by: isize) {
        let last = self.popup.items.len().saturating_sub(1);
        self.select(self.popup.selected.saturating_add_signed(by).min(last));
        self.popup.typing = false;
        let row = look(self.config.mode).row;
        let top = self.popup.selected as f32 * row;
        let bottom = top + row - self.popup.list.h;
        self.popup.scroll = self.popup.scroll.min(top).max(bottom);
        self.repaint();
    }

    fn limit_scroll(&mut self) {
        let popup = &mut self.popup;
        let height = popup.items.len() as f32 * look(self.config.mode).row;
        popup.scroll = popup.scroll.min(height - popup.list.h).max(0.0);
    }

    fn set_search(&mut self, change: impl FnOnce(&mut String)) {
        change(&mut self.popup.search);
        self.popup.selected = 0;
        self.popup.scroll = 0.0;
        self.popup.items.clear();
        self.update_list();
    }

    fn set_tab(&mut self, tab: Tab) {
        self.popup.tab = Some(tab);
        self.set_search(|_| {});
    }

    // Pasting

    /// Shift does the opposite of the settings.
    fn is_plain_wanted(&self) -> bool {
        self.config.plain_paste != is_held(VK_SHIFT)
    }

    pub fn paste(&mut self, id: u64, plain: bool) {
        if self.copy_item(id, plain) {
            self.close_popup();
            unsafe {
                let _ = SetForegroundWindow(self.popup.previous);
                SetTimer(Some(self.window), PASTE_TIMER, PASTE_AFTER_MS, None);
            }
        }
    }

    pub fn finish_paste(&mut self) {
        // If another app came to the front, the item waits in the clipboard.
        let front = unsafe { GetForegroundWindow() };
        if front == self.popup.previous {
            self.press_paste();
        } else {
            self.notify(&with(self.texts().paste_elsewhere, clipboard::app_name(front)));
        }
    }

    // Preview

    /// Loads the preview of the selected item, one at a time.
    fn update_preview(&mut self) {
        if !self.has_pane() || self.popup.loading {
            return;
        }
        let Some(item) = self.selected().and_then(|id| self.history.get(id)) else {
            self.popup.shown = None;
            return;
        };
        let (id, page) = (item.id, self.popup.page);
        let is_loaded = |shown: &Shown| shown.preview.id == id && shown.preview.page == page;
        if self.popup.shown.as_ref().is_some_and(is_loaded) {
            return;
        }
        let area = PANE * self.popup.scale;
        let request = Request {
            id,
            language: self.texts(),
            kind: item.kind,
            text: item.text.clone(),
            parts: self.history.parts(id).map_err(|e| self.reason(&e)),
            page,
            width: area as u32,
            height: area as u32,
        };
        self.popup.loading = true;
        let window = self.window.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            *LOADED_PREVIEW.lock().unwrap() = Some(preview::load(&request));
            let window = HWND(window as *mut _);
            let _ = PostMessageW(Some(window), WM_PREVIEW, WPARAM(0), LPARAM(0));
            CoUninitialize();
        });
    }

    pub fn on_preview(&mut self, preview: Preview) {
        self.popup.loading = false;
        if self.selected() == Some(preview.id) && self.popup.page == preview.page {
            self.show_preview(preview);
        }
        self.update_preview(); // the selection can have moved on
        self.repaint();
    }

    fn show_preview(&mut self, preview: Preview) {
        let Some(canvas) = &self.popup.canvas else {
            return;
        };
        let width = PANE - 32.0;
        let mut shown = Shown { preview, paragraph: None, picture: None, height: 0.0 };
        match &shown.preview.body {
            Body::Text { text, spans, fixed_width } => {
                if let Ok((layout, height)) =
                    canvas.paragraph(text, spans, *fixed_width, 13.0, width)
                {
                    shown.paragraph = Some(layout);
                    shown.height = height;
                }
            }
            Body::Picture(picture) => {
                let shrink = (width / picture.width as f32).min(1.0 / self.popup.scale);
                shown.height = picture.height as f32 * shrink;
                shown.picture = canvas.load(picture).ok();
            }
            Body::Failed(reason) => {
                let text = match reason.as_str() {
                    "" => self.texts().damaged.to_string(),
                    reason => with(self.texts().no_preview, reason),
                };
                if let Ok((layout, height)) = canvas.paragraph(&text, &[], false, 13.0, width) {
                    shown.paragraph = Some(layout);
                    shown.height = height;
                }
            }
            Body::Missing => {}
        }
        self.popup.shown = Some(shown);
    }

    fn toggle_peek(&mut self) {
        if look(self.config.mode).pane {
            self.toggle_sound();
        } else if self.popup.peek || self.selected().is_some() {
            self.popup.peek = !self.popup.peek;
            self.stop_sound();
            self.resize();
        }
    }

    fn stop_sound(&mut self) {
        if let Some(player) = self.popup.player.take() {
            let _ = unsafe { player.Shutdown() };
        }
    }

    fn toggle_sound(&mut self) {
        let is_playing = self.is_playing();
        self.stop_sound();
        let sound = self.popup.shown.as_ref().and_then(|shown| shown.preview.sound.as_ref());
        if let Some(path) = sound.filter(|_| !is_playing) {
            let path = HSTRING::from(path.as_os_str());
            let player = Some(&mut self.popup.player as *mut _);
            let events: IMFPMediaPlayerCallback = SoundEvents(self.window.0 as isize).into();
            let options = MFP_OPTION_NONE;
            let result =
                unsafe { MFPCreateMediaPlayer(&path, true, options, &events, None, player) };
            self.report(result, self.texts().sound_failed);
        }
        self.repaint();
    }

    pub fn on_sound_failed(&mut self, e: Error) {
        self.stop_sound();
        self.notify(&with(self.texts().sound_failed, e));
        self.repaint();
    }

    pub fn is_playing(&self) -> bool {
        // A song that is still opening is empty, and one that ended is stopped.
        let state = self.popup.player.as_ref().map(|player| unsafe { player.GetState() });
        matches!(state, Some(Ok(state)) if state != MFP_MEDIAPLAYER_STATE_STOPPED)
    }

    // Mouse

    fn to_drawing(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (x as f32 / self.popup.scale, y as f32 / self.popup.scale)
    }

    fn target_at(&self, place: (i32, i32)) -> Option<Target> {
        let (x, y) = self.to_drawing(place);
        // What was drawn last is on top.
        let found = self.popup.targets.iter().rev().find(|(area, _)| area.contains(x, y));
        found.map(|(_, target)| *target)
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        // Windows also tells about a mouse that did not move, when the window changes.
        if !self.popup.open || self.popup.mouse == (x, y) {
            return;
        }
        self.popup.mouse = (x, y);
        self.popup.typing = false;
        let target = self.target_at((x, y));
        if let Some(
            Target::Row(index) | Target::Pin(index) | Target::Queue(index) | Target::Delete(index),
        ) = target
        {
            self.select(index);
        }
        if target != self.popup.hover {
            self.popup.hover = target;
            self.repaint();
        }
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.window,
            ..Default::default()
        };
        let _ = unsafe { TrackMouseEvent(&mut track) };
    }

    pub fn on_mouse_leave(&mut self) {
        self.popup.hover = None;
        self.popup.mouse = (-1, -1);
        self.repaint();
    }

    pub fn on_click(&mut self) {
        let Some(target) = self.target_at(self.popup.mouse) else {
            return;
        };
        let id = |index: usize| self.popup.items.get(index).copied();
        match target {
            Target::Row(index) => match id(index) {
                Some(id) if is_held(VK_CONTROL) => self.toggle_queue(id),
                Some(id) => self.paste(id, self.is_plain_wanted()),
                None => {}
            },
            Target::Pin(index) => self.pin(id(index)),
            Target::Queue(index) => {
                if let Some(id) = id(index) {
                    self.toggle_queue(id);
                }
            }
            Target::Delete(index) => self.delete(id(index)),
            Target::Tab(tab) => self.set_tab(tab),
            Target::Collect => self.collecting = !self.collecting,
            Target::Settings => self.show_settings(true),
            Target::Resume => self.toggle_pause(),
            Target::Back if self.popup.password.is_some() => self.leave_password(),
            Target::Back => self.leave_settings(),
            Target::Confirm => self.finish_password(),
            Target::Close => self.close_popup(),
            Target::Pane => {}
            Target::Sound => self.toggle_sound(),
            Target::Theme(_)
            | Target::Step(..)
            | Target::Press(_)
            | Target::Part(_)
            | Target::App(_) => self.click_setting(target),
        }
        self.repaint();
    }

    fn pin(&mut self, id: Option<u64>) {
        if let Some(id) = id {
            let result = self.history.toggle_pin(id);
            self.report(result, self.texts().save_failed);
            self.update_list();
        }
    }

    fn delete(&mut self, id: Option<u64>) {
        if let Some(id) = id {
            self.stop_sound();
            let result = self.history.remove(id);
            self.report(result, self.texts().delete_failed);
            self.queue.retain(|id| self.history.get(*id).is_some());
            self.update_list();
        }
    }

    pub fn on_wheel(&mut self, steps: f32) {
        if self.popup.password.is_some() {
            return;
        }
        if self.popup.settings.is_some() {
            self.scroll_apps(-steps * WHEEL_STEP);
            return;
        }
        if self.target_at(self.popup.mouse) != Some(Target::Pane) {
            self.popup.scroll -= steps * WHEEL_STEP;
            self.limit_scroll();
            // The items move under the mouse.
            let mouse = std::mem::take(&mut self.popup.mouse);
            self.paint();
            self.on_mouse_move(mouse.0, mouse.1);
            return;
        }
        let Some(shown) = &self.popup.shown else {
            return;
        };
        let (page, pages) = (shown.preview.page, shown.preview.pages);
        let end = (shown.height - self.popup.pane.h).max(0.0);
        let scroll = self.popup.pane_scroll - steps * WHEEL_STEP;
        if scroll > end && self.popup.pane_scroll >= end && page + 1 < pages {
            self.popup.page = page + 1;
            self.popup.pane_scroll = 0.0;
            self.update_preview();
        } else if scroll < 0.0 && self.popup.pane_scroll <= 0.0 && page > 0 {
            self.popup.page = page - 1;
            self.update_preview();
        } else {
            self.popup.pane_scroll = scroll.clamp(0.0, end);
        }
        self.repaint();
    }

    pub fn is_handle(&self, x: i32, y: i32) -> bool {
        let mut place = POINT { x, y };
        let _ = unsafe { ScreenToClient(self.window, &mut place) };
        let place = (place.x, place.y);
        let (x, y) = self.to_drawing(place);
        self.popup.open && self.popup.handle.contains(x, y) && self.target_at(place).is_none()
    }

    pub fn on_move(&mut self, x: i32, y: i32) {
        if !self.popup.open {
            return;
        }
        let pixels = |size: f32| (size * self.popup.scale) as i32;
        let pane = if self.has_pane() && self.popup.pane_on_left { PANE } else { 0.0 };
        self.popup.x = x + pixels(SHADOW + pane);
        self.popup.y = y + pixels(SHADOW);
        (self.config.last_x, self.config.last_y) = (self.popup.x, self.popup.y);
    }

    // Keyboard

    /// False if the key means nothing here.
    pub fn on_key(&mut self, key: VIRTUAL_KEY) -> bool {
        if !self.popup.open {
            return false;
        }
        if self.popup.password.is_some() {
            return self.on_password_key(key);
        }
        if self.popup.settings.is_some() {
            return self.on_settings_key(key);
        }
        let control = is_held(VK_CONTROL);
        let page = (self.popup.list.h / look(self.config.mode).row).max(1.0) as isize;
        match key {
            VK_ESCAPE if self.popup.peek => self.toggle_peek(),
            VK_ESCAPE if !self.popup.search.is_empty() => self.set_search(String::clear),
            VK_ESCAPE => self.close_popup(),
            VK_UP => self.move_selection(-1),
            VK_DOWN => self.move_selection(1),
            VK_PRIOR => self.move_selection(-page),
            VK_NEXT => self.move_selection(page),
            VK_HOME => self.move_selection(isize::MIN),
            VK_END => self.move_selection(isize::MAX),
            VK_RETURN => match self.selected() {
                Some(id) if control => self.toggle_queue(id),
                Some(id) => self.paste(id, self.is_plain_wanted()),
                None => {}
            },
            VK_DELETE => self.delete(self.selected()),
            VK_SPACE if !self.popup.typing => self.toggle_peek(),
            VK_TAB => {
                let tab = self.popup.tab.unwrap_or(Tab::All) as usize;
                let step = if is_held(VK_SHIFT) { TABS.len() - 1 } else { 1 };
                self.set_tab(TABS[(tab + step) % TABS.len()]);
            }
            VK_P if control => self.pin(self.selected()),
            VK_OEM_COMMA if control => self.show_settings(true),
            VIRTUAL_KEY(0x31..=0x39) if control => {
                if let Some(id) = self.popup.items.get(key.0 as usize - 0x31) {
                    self.paste(*id, self.config.plain_paste);
                }
            }
            _ => return false,
        }
        self.repaint();
        true
    }

    pub fn on_char(&mut self, unit: u16) {
        const BACKSPACE: char = '\u{8}';
        const CONTROL_BACKSPACE: char = '\u{7f}';
        // Emoji and rare characters come in two halves.
        let half = self.popup.half_character.take();
        let Ok(c) = char::decode_utf16(half.into_iter().chain([unit])).next().unwrap() else {
            self.popup.half_character = Some(unit);
            return;
        };
        if self.popup.password.is_some() {
            self.on_password_char(c);
            return;
        }
        if self.popup.settings.is_some() {
            self.on_settings_char(c);
            return;
        }
        match c {
            BACKSPACE => self.set_search(|search| {
                search.pop();
            }),
            CONTROL_BACKSPACE => self.set_search(String::clear),
            ' ' if !self.popup.typing => {}
            _ if c.is_control() => {}
            _ => {
                self.set_search(|search| search.push(c));
                self.popup.typing = true;
            }
        }
        if self.popup.search.is_empty() {
            self.popup.typing = false;
        }
    }

    /// Chinese, Japanese and Korean are written in a small window, which goes below the search.
    pub fn place_ime(&self) {
        let place = ((SHADOW + 40.0) * self.popup.scale) as i32;
        let form = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: POINT { x: place, y: place * 2 },
            ..Default::default()
        };
        unsafe {
            let context = ImmGetContext(self.window);
            let _ = ImmSetCompositionWindow(context, &form);
            let _ = ImmReleaseContext(self.window, context);
        }
    }
}

pub fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// Most problems with a sound only appear once it is opened.
#[implement(IMFPMediaPlayerCallback)]
struct SoundEvents(isize);

impl IMFPMediaPlayerCallback_Impl for SoundEvents_Impl {
    fn OnMediaPlayerEvent(&self, event: *const MFP_EVENT_HEADER) {
        let code = unsafe { (*event).hrEvent };
        if code.is_err() {
            let (window, code) = (HWND(self.0 as *mut _), WPARAM(code.0 as usize));
            let _ = unsafe { PostMessageW(Some(window), WM_SOUND_FAILED, code, LPARAM(0)) };
        }
    }
}

/// The free area of the screen with this point, in pixels, and its scale.
pub fn screen_at(point: POINT) -> (windows::Win32::Foundation::RECT, f32) {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96, 96);
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut info);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    (info.rcWork, dpi as f32 / 96.0)
}
