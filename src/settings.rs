//! The settings, shown in the same window as the history.
//!
//! To add one, add a [`Setting`], put it in `PARTS`, name it in `label` and say what its buttons do
//! below.

use crate::config::{Config, KEEP_DAYS, LIMITS, MB_LIMITS, MODES, POSITIONS, SIZES};
use crate::draw::{Align, Canvas, Rect};
use crate::i18n::{LANGUAGES, Language, with};
use crate::ignored::AppList;
use crate::keyboard::is_held;
use crate::password::Purpose;
use crate::popup::{Target, icon};
use crate::shell::Choice;
use crate::theme::{self, THEMES};
use crate::{App, CAPTURE_SHORTCUT, WM_RESTART_FAILED, keyboard, shell, shortcuts, update};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const SETTINGS_SIZE: (f32, f32) = (440.0, 480.0);
const ROW: f32 = 40.0;
/// The text at the bottom.
pub const NOTE: f32 = 72.0;
const MODIFIER_KEYS: [VIRTUAL_KEY; 5] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN];
const SIZE_STEPS: &[usize] = &[75, 90, 100, 110, 125, 150, 175, 200];
const LIMIT_STEPS: &[usize] = &[25, 50, 100, 200, 500, 1000, 2000, 5000, 10_000];
const MB_STEPS: &[usize] = &[1, 2, 5, 10, 25, 64, 100, 250, 500];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    Theme,
    Mode,
    Size,
    Position,
    Language,
    Startup,
    AutoUpdate,
    Version,
    Limit,
    KeepDays,
    TextLimit,
    ImageLimit,
    Ignored,
    Clear,
    OpenShortcut,
    SequenceShortcut,
    PauseShortcut,
    PlainPaste,
    Password,
    ExportFiles,
    ExportProtected,
    Import,
}
use Setting::*;

/// In the order of the texts in `i18n`.
const PARTS: [&[Setting]; 4] = [
    &[Theme, Mode, Size, Position, Language, Startup, AutoUpdate, Version],
    &[Limit, KeepDays, TextLimit, ImageLimit, Ignored, Clear],
    &[OpenShortcut, SequenceShortcut, PauseShortcut, PlainPaste],
    &[Password, ExportFiles, ExportProtected, Import],
];
const GENERAL_PART: usize = 0;
const DATA_PART: usize = 3;

const SETUP: [&[Setting]; 3] = [
    &[Language, Theme, Mode, Size, Position],
    &[Limit, KeepDays, TextLimit, ImageLimit],
    &[Password, OpenShortcut, Startup, AutoUpdate],
];

#[derive(Default)]
pub struct SettingsPage {
    /// The first time that Cesvy opens, with the parts of `SETUP`.
    is_setup: bool,
    part: usize,
    selected: usize,
    /// The number that is typed, as a new limit or to confirm that the history is cleared.
    typing: Option<(Setting, String)>,
    /// The shortcut that waits for its new keys.
    capturing: Option<Setting>,
    /// The new keys, which need to be pressed again because the taskbar will restart.
    confirming_keys: Option<String>,
    /// This was pressed once and needs to be pressed again.
    confirming: Option<Setting>,
    note: Option<String>,
    pub apps: Option<AppList>,
}

impl SettingsPage {
    pub fn for_setup() -> Self {
        SettingsPage { is_setup: true, ..Default::default() }
    }

    fn parts(&self) -> &'static [&'static [Setting]] {
        if self.is_setup { &SETUP } else { &PARTS }
    }
}

fn label(t: &Language, setting: Setting) -> &'static str {
    match setting {
        Theme => t.theme,
        Mode => t.mode,
        Size => t.size,
        Position => t.position,
        Limit => t.limit,
        KeepDays => t.keep_days,
        TextLimit => t.text_limit,
        ImageLimit => t.image_limit,
        Ignored => t.ignored,
        OpenShortcut => t.open_shortcut,
        SequenceShortcut => t.sequence_shortcut,
        PauseShortcut => t.pause_shortcut,
        PlainPaste => t.plain_paste,
        Startup => t.startup,
        AutoUpdate => t.auto_update,
        Version => t.version,
        Language => t.language,
        Clear => t.clear,
        Password => t.password,
        ExportFiles => t.export_files,
        ExportProtected => t.export_protected,
        Import => t.import,
    }
}

fn shortcut(config: &mut Config, setting: Setting) -> &mut String {
    match setting {
        OpenShortcut => &mut config.open_shortcut,
        SequenceShortcut => &mut config.sequence_shortcut,
        _ => &mut config.pause_shortcut,
    }
}

/// A setting that is a number, with the values of its buttons and the ones that can be typed.
fn number(
    config: &mut Config,
    setting: Setting,
) -> Option<(&mut usize, &'static [usize], std::ops::RangeInclusive<usize>)> {
    match setting {
        Size => Some((&mut config.size, SIZE_STEPS, SIZES)),
        Limit => Some((&mut config.limit, LIMIT_STEPS, LIMITS)),
        TextLimit => Some((&mut config.text_mb, MB_STEPS, MB_LIMITS)),
        ImageLimit => Some((&mut config.image_mb, MB_STEPS, MB_LIMITS)),
        _ => None,
    }
}

/// The place after or before this one, going around at the ends.
pub fn step(place: usize, by: i32, count: usize) -> usize {
    (place as i32 + by).rem_euclid(count as i32) as usize
}

impl App {
    /// Ends whatever was being typed, pressed or confirmed.
    fn reset_settings_page(&mut self) {
        let Some(page) = &mut self.popup.settings else {
            return;
        };
        let was_capturing = page.capturing.is_some();
        *page = SettingsPage {
            is_setup: page.is_setup,
            part: page.part,
            selected: page.selected,
            ..Default::default()
        };
        if was_capturing {
            self.register_shortcuts();
        }
    }

    pub fn is_capturing(&self) -> bool {
        self.popup.settings.as_ref().is_some_and(|page| page.capturing.is_some())
    }

    pub fn is_in_setup(&self) -> bool {
        self.popup.settings.as_ref().is_some_and(|page| page.is_setup)
    }

    pub fn set_note(&mut self, note: Option<String>) {
        if let Some(page) = &mut self.popup.settings {
            page.note = note;
        }
    }

    fn finish_limit(&mut self) {
        let typing = self.popup.settings.as_mut().map(|page| &mut page.typing);
        let typed = typing.and_then(|typing| typing.take_if(|(setting, _)| *setting != Clear));
        if let Some((setting, text)) = typed
            && let Ok(typed) = text.parse::<usize>()
            && let Some((limit, _, limits)) = number(&mut self.config, setting)
        {
            *limit = typed.clamp(*limits.start(), *limits.end());
            self.save();
            self.rescale();
        }
    }

    /// Clears the history if the number of items was typed. Clicks alone never do it.
    fn finish_clear(&mut self) {
        let typed = self.popup.settings.as_mut().and_then(|page| page.typing.take());
        if typed != Some((Clear, self.history.unpinned().to_string())) {
            self.press_setting(Clear);
            return;
        }
        self.reset_settings_page();
        let result = self.history.clear();
        self.report(result, self.texts().delete_failed);
        self.queue.retain(|id| self.history.get(*id).is_some());
        self.update_list();
    }

    pub fn click_setting(&mut self, target: Target) {
        if let (Some(page), Target::Step(setting, _) | Target::Press(setting)) =
            (&mut self.popup.settings, target)
        {
            let place = page.parts()[page.part].iter().position(|other| *other == setting);
            page.selected = place.unwrap_or(0);
        }
        match target {
            Target::Theme(index) => {
                self.finish_limit();
                self.reset_settings_page();
                self.config.theme = THEMES[index].name.into();
                self.save();
                self.resize();
            }
            Target::Step(setting, by) => self.step_setting(setting, by),
            Target::Press(setting) => self.press_setting(setting),
            Target::Part(part) => self.show_part(part),
            Target::App(index) => self.toggle_app(index),
            _ => {}
        }
    }

    fn show_part(&mut self, part: usize) {
        self.finish_limit();
        self.reset_settings_page();
        match &mut self.popup.settings {
            Some(page) if part < page.parts().len() => (page.part, page.selected) = (part, 0),
            // The button of the last step of the setup.
            _ => self.close_popup(),
        }
    }

    /// Goes back from the list of programs, or else to the history.
    pub fn leave_settings(&mut self) {
        match &mut self.popup.settings {
            Some(page) if page.apps.is_some() => page.apps = None,
            Some(page) if page.is_setup && page.part > 0 => {
                let part = page.part - 1;
                self.show_part(part);
            }
            _ => self.show_settings(false),
        }
    }

    fn step_setting(&mut self, setting: Setting, by: i32) {
        self.finish_limit();
        self.reset_settings_page();
        let config = &mut self.config;
        match setting {
            Theme => {
                let place = step(theme::index(&config.theme), by, THEMES.len());
                config.theme = THEMES[place].name.into();
            }
            Mode => config.mode = MODES[step(config.mode as usize, by, MODES.len())].0,
            Position => {
                let place = step(config.position as usize, by, POSITIONS.len());
                config.position = POSITIONS[place].0;
            }
            Size | Limit | TextLimit | ImageLimit => {
                if let Some((limit, steps, limits)) = number(config, setting) {
                    let next = if by > 0 {
                        steps.iter().find(|step| **step > *limit)
                    } else {
                        steps.iter().rev().find(|step| **step < *limit)
                    };
                    *limit = next.copied().unwrap_or(*limit).min(*limits.end());
                }
            }
            Language => {
                // The first place is "auto".
                let place = LANGUAGES.iter().position(|l| l.code == config.language);
                let place = step(place.map_or(0, |i| i + 1), by, LANGUAGES.len() + 1);
                let code = if place == 0 { "auto" } else { LANGUAGES[place - 1].code };
                config.language = code.into();
            }
            KeepDays => {
                let place = KEEP_DAYS.iter().position(|days| *days == config.keep_days);
                let last = KEEP_DAYS.len() as i32 - 1;
                let place = (place.unwrap_or(0) as i32 + by).clamp(0, last);
                config.keep_days = KEEP_DAYS[place as usize];
                let old = self.history.older_than(config.keep_days).len();
                self.set_note((old > 0).then(|| with(self.texts().keep_days_note, old)));
            }
            _ => return,
        }
        self.save();
        self.rescale();
    }

    fn press_setting(&mut self, setting: Setting) {
        self.finish_limit();
        let confirming = self.popup.settings.as_ref().and_then(|page| page.confirming);
        let was_confirming = confirming == Some(setting);
        self.reset_settings_page();
        let t = self.texts();
        let Some(page) = &mut self.popup.settings else {
            return;
        };
        match setting {
            Size | Limit | TextLimit | ImageLimit => page.typing = Some((setting, String::new())),
            OpenShortcut | SequenceShortcut | PauseShortcut => {
                page.capturing = Some(setting);
                self.unregister_shortcuts(); // to be able to press the current one
                // Windows does not tell a window about Windows+V, except as a shortcut.
                let (window, v) = (Some(self.window), keyboard::STAND_IN_FOR_V);
                keyboard::hook_win_v(true, v);
                let _ = unsafe { RegisterHotKey(window, CAPTURE_SHORTCUT, MOD_WIN, v.0 as u32) };
            }
            Clear => match self.history.unpinned() {
                0 => page.note = Some(t.nothing_to_clear.into()),
                count => {
                    page.typing = Some((Clear, String::new()));
                    page.note = Some(with(&with(t.clear_confirm, count), count));
                }
            },
            ExportFiles | ExportProtected | Import if self.is_working => {
                page.note = Some(t.working.into());
            }
            ExportFiles if !was_confirming => {
                page.confirming = Some(ExportFiles);
                page.note = Some(t.export_confirm.into());
            }
            ExportFiles => self.choose_file(Choice::ExportFolder, None),
            ExportProtected => self.ask_password(Purpose::Export),
            Import => self.choose_file(Choice::OpenExport, None),
            Password if self.history.has_password() => self.ask_password(Purpose::Current),
            Password => self.ask_password(Purpose::New),
            Version => self.press_update(),
            Startup => {
                if let Err(e) = shell::set_start_with_windows(!shell::starts_with_windows()) {
                    page.note = Some(with(t.registry_failed, e));
                }
            }
            Ignored => {
                let list = self.list_apps();
                if let Some(page) = &mut self.popup.settings {
                    page.apps = Some(list);
                }
            }
            PlainPaste => {
                self.config.plain_paste = !self.config.plain_paste;
                self.save();
            }
            AutoUpdate => {
                self.config.auto_update = !self.config.auto_update;
                self.save();
            }
            Theme | Mode | Position | Language | KeepDays => self.step_setting(setting, 1),
        }
    }

    fn restart_taskbar(&self) {
        let window = self.window.0 as isize;
        std::thread::spawn(move || {
            if let Err(e) = shell::restart_explorer() {
                let (window, code) = (HWND(window as *mut _), WPARAM(e.code().0 as usize));
                let _ = unsafe { PostMessageW(Some(window), WM_RESTART_FAILED, code, LPARAM(0)) };
            }
        });
    }

    fn capture_shortcut(&mut self, setting: Setting, key: VIRTUAL_KEY) {
        if MODIFIER_KEYS.contains(&key) {
            return; // the rest of the shortcut is still to come
        }
        let new = if key == VK_BACK && setting != OpenShortcut {
            String::new()
        } else if let Some(new) = shortcuts::pressed(key.0) {
            new
        } else {
            self.set_note(Some(self.texts().shortcut_invalid.into()));
            return;
        };
        let t = self.texts();
        let old = std::mem::replace(shortcut(&mut self.config, setting), new.clone());
        let wants_win_v = self.config.shortcuts().contains(&"Win+V");
        let changes_win_v = wants_win_v != shell::is_win_v_free();
        let restarts = changes_win_v && shell::is_explorer();
        if restarts
            && let Some(page) = &mut self.popup.settings
            && page.confirming_keys.as_ref() != Some(&new)
        {
            page.confirming_keys = Some(new);
            page.note = Some(t.win_v_confirm.into());
            *shortcut(&mut self.config, setting) = old;
            return;
        }
        self.reset_settings_page();
        let mut problem = self.register_shortcuts();
        if restarts && wants_win_v {
            problem = None; // Windows+V is only free once Explorer restarts
        }
        if problem.is_none()
            && changes_win_v
            && let Err(e) = shell::free_win_v(wants_win_v)
        {
            problem = Some(with(t.registry_failed, e));
        }
        if problem.is_some() {
            *shortcut(&mut self.config, setting) = old;
            self.register_shortcuts();
        } else {
            self.save();
            if restarts {
                self.restart_taskbar();
            }
        }
        self.set_note(problem);
    }

    /// When a modifier goes up and the shortcut is still not complete, another program can have
    /// taken the other key.
    pub fn on_key_up(&mut self, key: VIRTUAL_KEY) {
        let note = with(self.texts().shortcut_not_seen, shell::taskbar_app());
        if let Some(page) = &mut self.popup.settings
            && page.capturing.is_some()
            && page.note.is_none()
            && MODIFIER_KEYS.contains(&key)
        {
            page.note = Some(note);
            self.repaint();
        }
    }

    /// Another window came to the front, maybe because of the shortcut that was being pressed.
    pub fn on_focus_lost(&mut self) {
        // The window of Windows to choose a file, or whoever is still setting up.
        if self.choosing.is_some() || self.is_in_setup() {
            return;
        }
        let is_capturing = self.is_capturing();
        self.close_popup();
        if is_capturing && [VK_LWIN, VK_RWIN].into_iter().any(keyboard::is_down) {
            let t = self.texts();
            self.notify(&with(t.shortcut_not_seen, shell::taskbar_app()));
        }
    }

    pub fn on_settings_key(&mut self, key: VIRTUAL_KEY) -> bool {
        let Some(page) = &mut self.popup.settings else {
            return false;
        };
        if page.apps.is_some() {
            return self.on_apps_key(key);
        }
        let settings = page.parts()[page.part];
        let setting = settings[page.selected];
        if let Some(setting) = page.capturing
            && key != VK_ESCAPE
        {
            self.capture_shortcut(setting, key);
            self.repaint();
            return true;
        }
        match key {
            VK_ESCAPE if page.capturing.is_some() || page.typing.is_some() => {
                self.reset_settings_page();
            }
            VK_ESCAPE if page.is_setup => self.close_popup(),
            VK_ESCAPE => self.show_settings(false),
            VK_RETURN if matches!(page.typing, Some((Clear, _))) => self.finish_clear(),
            VK_RETURN if page.typing.is_some() => self.finish_limit(),
            VK_UP => page.selected = step(page.selected, -1, settings.len()),
            VK_DOWN => page.selected = step(page.selected, 1, settings.len()),
            VK_TAB => {
                let by = if is_held(VK_SHIFT) { -1 } else { 1 };
                let part = step(page.part, by, page.parts().len());
                self.show_part(part);
            }
            VK_LEFT => self.step_setting(setting, -1),
            VK_RIGHT => self.step_setting(setting, 1),
            VK_RETURN | VK_SPACE => self.press_setting(setting),
            _ => return false,
        }
        self.repaint();
        true
    }

    pub fn on_settings_char(&mut self, c: char) {
        let typing = self.popup.settings.as_mut().and_then(|page| page.typing.as_mut());
        if let Some((_, number)) = typing {
            if c == '\u{8}' {
                number.pop();
            } else if c.is_ascii_digit() && number.len() < 5 {
                number.push(c);
            }
            self.repaint();
        }
    }

    pub fn paint_settings(&mut self, canvas: &Canvas, mut area: Rect) {
        let t = self.texts();
        let theme = canvas.theme;
        let is_first =
            matches!(&self.popup.settings, Some(page) if page.is_setup && page.part == 0);
        let mut bar = self.page_bar(canvas, &mut area, !is_first);
        bar.take_left(8.0);
        let Some(page) = &self.popup.settings else {
            return;
        };
        let title = match page.apps {
            Some(_) => t.ignored,
            None if page.is_setup => t.setup_title,
            None => t.settings,
        };
        canvas.text(title, bar, 14.0, true, Align::Left, theme.text);

        let usual_note = match page.capturing {
            _ if page.apps.is_some() => t.ignored_note,
            Some(SequenceShortcut | PauseShortcut) => t.capture_note,
            _ if page.is_setup => "",
            _ if page.part == DATA_PART => t.data_note,
            _ => match &self.update_problem {
                Some(problem) if page.part == GENERAL_PART => problem,
                _ => t.privacy_note,
            },
        };
        let note = page.note.as_deref().unwrap_or(usual_note);
        let note = canvas.paragraph(note, &[], false, 13.0, area.w - 36.0);
        let steps = area.take_bottom(if page.is_setup { 56.0 } else { 0.0 });
        let bottom = area.take_bottom(NOTE);
        if let Ok((paragraph, height)) = note {
            let y = bottom.y + (bottom.h - height) / 2.0 - 2.0;
            canvas.put_paragraph(&paragraph, bottom.x + 18.0, y);
        }
        if page.apps.is_some() {
            self.paint_apps(canvas, area);
            return;
        }

        let (part, selected) = (page.part, page.selected);
        let settings = page.parts()[part];
        if page.is_setup {
            self.paint_setup(canvas, area.take_top(56.0), steps, part);
        } else {
            self.paint_parts(canvas, area.take_top(44.0), part);
        }
        for (i, setting) in settings.iter().enumerate() {
            let row = area.take_top(ROW).inset(8.0, 1.0);
            if i == selected {
                canvas.fill_faint(row, 8.0, theme.hover, 0.6);
            }
            self.paint_setting(canvas, row.inset(10.0, 0.0), *setting);
        }
    }

    /// The words above a step of the setup, and what goes on to the next one below it.
    fn paint_setup(&mut self, canvas: &Canvas, top: Rect, bottom: Rect, part: usize) {
        let t = self.texts();
        let theme = canvas.theme;
        let words = canvas.paragraph(t.setup_notes[part], &[], false, 13.0, top.w - 36.0);
        if let Ok((paragraph, _)) = words {
            canvas.put_paragraph(&paragraph, top.x + 18.0, top.y + 8.0);
        }
        let mut bottom = bottom.inset(18.0, 10.0);
        let text = if part + 1 == SETUP.len() { t.setup_start } else { t.setup_next };
        let button = bottom.take_right(canvas.text_width(text, 13.5, true) + 44.0);
        canvas.fill(button, 9.0, theme.accent);
        canvas.text(text, button, 13.5, true, Align::Center, theme.on_accent);
        self.popup.targets.push((button, Target::Part(part + 1)));
        for i in 0..SETUP.len() {
            let x = bottom.x + 6.0 + i as f32 * 16.0;
            let color = if i == part { theme.accent } else { theme.border };
            canvas.circle(x, bottom.y + bottom.h / 2.0, 4.0, color);
        }
    }

    fn paint_parts(&mut self, canvas: &Canvas, area: Rect, part: usize) {
        let t = self.texts();
        let theme = canvas.theme;
        let mut tabs = area.inset(18.0, 7.0);
        for (i, name) in t.parts.into_iter().enumerate() {
            let tab = tabs.take_left(canvas.text_width(name, 12.5, i == part) + 28.0);
            let color = if i == part { theme.on_accent } else { theme.muted };
            if i == part {
                canvas.fill(tab, 14.0, theme.accent);
            } else if self.popup.hover == Some(Target::Part(i)) {
                canvas.fill_faint(tab, 14.0, theme.text, 0.12);
            }
            canvas.text(name, tab, 12.5, i == part, Align::Center, color);
            self.popup.targets.push((tab, Target::Part(i)));
            tabs.take_left(4.0);
        }
    }

    /// What is chosen, or what the button says.
    fn setting_text(&self, page: &SettingsPage, setting: Setting) -> String {
        let (t, config) = (self.texts(), &self.config);
        let typed = match &page.typing {
            Some((typing, number)) if *typing == setting => Some(format!("{number}|")),
            _ => None,
        };
        let number = |value: usize| typed.clone().unwrap_or(value.to_string());
        let shortcut = |keys: &str| match keys {
            _ if page.capturing == Some(setting) => t.press_keys.into(),
            "" => t.no_shortcut.into(),
            keys => keys.to_string(),
        };
        match setting {
            Theme => t.themes[theme::index(&config.theme)].into(),
            Mode => t.modes[config.mode as usize].into(),
            Size => format!("{}%", number(config.size)),
            Position => t.positions[config.position as usize].into(),
            Language => {
                let chosen = LANGUAGES.iter().find(|l| l.code == config.language);
                chosen.map_or(t.language_auto, |l| l.name).into()
            }
            Limit => number(config.limit),
            KeepDays => {
                let place = KEEP_DAYS.iter().position(|days| *days == config.keep_days);
                t.keep_days_names[place.unwrap_or(0)].into()
            }
            TextLimit => format!("{} MB", number(config.text_mb)),
            ImageLimit => format!("{} MB", number(config.image_mb)),
            Clear => typed.unwrap_or(t.clear_button.into()),
            OpenShortcut => shortcut(&config.open_shortcut),
            SequenceShortcut => shortcut(&config.sequence_shortcut),
            PauseShortcut => shortcut(&config.pause_shortcut),
            Password if self.history.has_password() => t.password_change.into(),
            Password => t.password_create.into(),
            Ignored | ExportFiles | ExportProtected | Import => t.choose_button.into(),
            Version if self.is_outdated() => t.install.into(),
            Version => t.check_updates.into(),
            Startup | AutoUpdate | PlainPaste => String::new(),
        }
    }

    fn paint_setting(&mut self, canvas: &Canvas, mut row: Rect, setting: Setting) {
        let theme = canvas.theme;
        let Some(page) = &self.popup.settings else {
            return;
        };
        let is_active = page.capturing == Some(setting)
            || page.confirming == Some(setting)
            || matches!(&page.typing, Some((typing, _)) if *typing == setting);
        let text = self.setting_text(page, setting);
        let mut beside_label = String::new();
        match setting {
            Theme => {
                let chosen = theme::index(&self.config.theme);
                for (i, other) in THEMES.iter().enumerate().rev() {
                    let place = row.take_right(28.0);
                    let (x, y) = (place.x + 14.0, place.y + place.h / 2.0);
                    let edge = if i == chosen { theme.accent } else { theme.border };
                    canvas.circle(x, y, 11.0, edge);
                    canvas.circle(x, y, 9.0, other.background);
                    canvas.circle(x, y, 4.5, other.accent);
                    self.popup.targets.push((place, Target::Theme(i)));
                }
                beside_label = text;
            }
            Startup | AutoUpdate | PlainPaste => {
                let is_on = match setting {
                    Startup => shell::starts_with_windows(),
                    AutoUpdate => self.config.auto_update,
                    _ => self.config.plain_paste,
                };
                let switch = paint_switch(canvas, row.take_right(40.0), is_on);
                self.popup.targets.push((switch, Target::Press(setting)));
            }
            OpenShortcut | SequenceShortcut | PauseShortcut | Ignored | Clear | Password
            | ExportFiles | ExportProtected | Import | Version => {
                let button = row.take_right(canvas.text_width(&text, 12.5, false) + 24.0);
                let button = button.inset(0.0, (button.h - 28.0) / 2.0);
                let (back, front) = if is_active {
                    (theme.accent, theme.on_accent)
                } else {
                    (theme.surface, theme.text)
                };
                canvas.fill(button, 8.0, back);
                canvas.outline(button, 8.0, theme.border, 1.0);
                canvas.text(&text, button, 12.5, false, Align::Center, front);
                self.popup.targets.push((button, Target::Press(setting)));
                beside_label = match self.config.ignored.len() {
                    _ if setting == Version => update::CURRENT.into(),
                    count @ 1.. if setting == Ignored => count.to_string(),
                    _ => String::new(),
                };
            }
            Mode | Size | Position | Limit | KeepDays | TextLimit | ImageLimit | Language => {
                let next = row.take_right(28.0).inset(0.0, 8.0);
                let middle = row.take_right(130.0).inset(0.0, 8.0);
                let previous = row.take_right(28.0).inset(0.0, 8.0);
                if matches!(setting, Size | Limit | TextLimit | ImageLimit) {
                    canvas.fill(middle, 7.0, theme.surface);
                    let edge = if is_active { theme.accent } else { theme.border };
                    canvas.outline(middle, 7.0, edge, 1.0);
                }
                canvas.text(&text, middle, 13.0, false, Align::Center, theme.text);
                self.popup.targets.push((middle, Target::Press(setting)));
                self.button(canvas, previous, icon::PREVIOUS, Target::Step(setting, -1), false);
                self.button(canvas, next, icon::NEXT, Target::Step(setting, 1), false);
            }
        }
        let label = label(self.texts(), setting);
        canvas.text(label, row, 13.5, false, Align::Left, theme.text);
        row.take_left(canvas.text_width(label, 13.5, false).min(row.w) + 10.0);
        if row.w > 20.0 {
            canvas.text(&beside_label, row, 12.5, false, Align::Left, theme.muted);
        }
    }
}

/// Says where the switch is.
pub fn paint_switch(canvas: &Canvas, area: Rect, is_on: bool) -> Rect {
    let theme = canvas.theme;
    let switch = area.inset(0.0, (area.h - 22.0) / 2.0);
    canvas.fill(switch, 11.0, if is_on { theme.accent } else { theme.border });
    let x = if is_on { switch.right() - 11.0 } else { switch.x + 11.0 };
    canvas.circle(x, switch.y + 11.0, 7.0, if is_on { theme.on_accent } else { theme.background });
    switch
}
