//! The settings, shown in the same window as the history.
//!
//! To add one, add a [`Setting`], name it in `label` and say what its buttons do below.

use crate::config::{LIMITS, MODES, POSITIONS};
use crate::draw::{Align, Canvas, Rect, rect};
use crate::i18n::{LANGUAGES, Language, with};
use crate::popup::{TOP_BAR, Target, icon};
use crate::theme::{self, THEMES};
use crate::{App, WIN_V_SHORTCUT, WM_RESTART_FAILED, keyboard, shell, shortcuts};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const SETTINGS_SIZE: (f32, f32) = (440.0, 560.0);
const ROW: f32 = 45.0;
const MODIFIER_KEYS: [VIRTUAL_KEY; 5] = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN];
const LIMIT_STEPS: [usize; 9] = [25, 50, 100, 200, 500, 1000, 2000, 5000, 10_000];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    Theme,
    Mode,
    Position,
    Limit,
    OpenShortcut,
    SequenceShortcut,
    WinV,
    Startup,
    Language,
    Clear,
}
use Setting::*;

const ALL: [Setting; 10] =
    [Theme, Mode, Position, Limit, OpenShortcut, SequenceShortcut, WinV, Startup, Language, Clear];

#[derive(Default)]
pub struct SettingsPage {
    selected: usize,
    /// The number that is typed, as the new limit or to confirm that the history is cleared.
    typing: Option<(Setting, String)>,
    /// The shortcut that waits for its new keys.
    capturing: Option<Setting>,
    /// Windows+V was pressed once and needs to be pressed again.
    confirming: bool,
    note: Option<String>,
}

impl SettingsPage {
    pub fn is_capturing(&self) -> bool {
        self.capturing.is_some()
    }
}

fn label(t: &Language, setting: Setting) -> &'static str {
    match setting {
        Theme => t.theme,
        Mode => t.mode,
        Position => t.position,
        Limit => t.limit,
        OpenShortcut => t.open_shortcut,
        SequenceShortcut => t.sequence_shortcut,
        WinV => t.win_v,
        Startup => t.startup,
        Language => t.language,
        Clear => t.clear,
    }
}

/// The place after or before this one, going around at the ends.
fn step(place: usize, by: i32, count: usize) -> usize {
    (place as i32 + by).rem_euclid(count as i32) as usize
}

impl App {
    /// Ends whatever was being typed, pressed or confirmed.
    fn reset_settings_page(&mut self) {
        let Some(page) = &mut self.popup.settings else {
            return;
        };
        let was_capturing = page.is_capturing();
        *page = SettingsPage { selected: page.selected, ..Default::default() };
        if was_capturing {
            self.register_shortcuts();
        }
    }

    pub fn is_capturing(&self) -> bool {
        self.popup.settings.as_ref().is_some_and(SettingsPage::is_capturing)
    }

    fn set_note(&mut self, note: Option<String>) {
        if let Some(page) = &mut self.popup.settings {
            page.note = note;
        }
    }

    fn finish_limit(&mut self) {
        let typing = self.popup.settings.as_mut().map(|page| &mut page.typing);
        let typed = typing.and_then(|typing| typing.take_if(|(setting, _)| *setting == Limit));
        if let Some(limit) = typed.and_then(|(_, text)| text.parse::<usize>().ok()) {
            self.config.limit = limit.clamp(*LIMITS.start(), *LIMITS.end());
            self.save();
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
            page.selected = setting as usize;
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
            _ => {}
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
            Limit => {
                let now = config.limit;
                let next = if by > 0 {
                    LIMIT_STEPS.into_iter().find(|limit| *limit > now)
                } else {
                    LIMIT_STEPS.into_iter().rev().find(|limit| *limit < now)
                };
                config.limit = next.unwrap_or(now);
            }
            Language => {
                // The first place is "auto".
                let place = LANGUAGES.iter().position(|l| l.code == config.language);
                let place = step(place.map_or(0, |i| i + 1), by, LANGUAGES.len() + 1);
                let code = if place == 0 { "auto" } else { LANGUAGES[place - 1].code };
                config.language = code.into();
            }
            WinV | Startup | OpenShortcut | SequenceShortcut | Clear => return,
        }
        self.save();
        self.resize();
    }

    fn press_setting(&mut self, setting: Setting) {
        self.finish_limit();
        let was_confirming = self.popup.settings.as_ref().is_some_and(|page| page.confirming);
        self.reset_settings_page();
        let t = self.texts();
        let Some(page) = &mut self.popup.settings else {
            return;
        };
        match setting {
            Limit => page.typing = Some((Limit, String::new())),
            OpenShortcut | SequenceShortcut => {
                page.capturing = Some(setting);
                self.unregister_shortcuts(); // to be able to press the current one
                keyboard::hook_win_v(!shell::is_explorer());
                // Windows does not tell a window about these keys, except as a shortcut.
                let (window, v) = (Some(self.window), VK_V.0 as u32);
                let _ = unsafe { RegisterHotKey(window, WIN_V_SHORTCUT, MOD_WIN, v) };
            }
            Clear => match self.history.unpinned() {
                0 => page.note = Some(t.nothing_to_clear.into()),
                count => {
                    page.typing = Some((Clear, String::new()));
                    page.note = Some(with(&with(t.clear_confirm, count), count));
                }
            },
            WinV if !was_confirming && shell::is_explorer() => {
                page.confirming = true;
                page.note = Some(t.win_v_confirm.into());
            }
            WinV => {
                if let Err(e) = shell::set_takes_win_v(!shell::takes_win_v()) {
                    page.note = Some(with(t.registry_failed, e));
                    return;
                }
                let problem = self.register_shortcuts();
                if !shell::is_explorer() {
                    self.set_note(problem);
                    return;
                }
                // Until Explorer restarts, Windows+V is not free, which is no problem.
                let window = self.window.0 as isize;
                std::thread::spawn(move || {
                    if let Err(e) = shell::restart_explorer() {
                        let (window, code) = (HWND(window as *mut _), WPARAM(e.code().0 as usize));
                        let _ = unsafe {
                            PostMessageW(Some(window), WM_RESTART_FAILED, code, LPARAM(0))
                        };
                    }
                });
            }
            Startup => {
                if let Err(e) = shell::set_start_with_windows(!shell::starts_with_windows()) {
                    page.note = Some(with(t.registry_failed, e));
                }
            }
            Theme | Mode | Position | Language => self.step_setting(setting, 1),
        }
    }

    fn capture_shortcut(&mut self, setting: Setting, key: VIRTUAL_KEY) {
        if MODIFIER_KEYS.contains(&key) {
            return; // the rest of the shortcut is still to come
        }
        let t = self.texts();
        let old = (self.config.open_shortcut.clone(), self.config.sequence_shortcut.clone());
        let Some(new) = shortcuts::pressed(key.0) else {
            self.set_note(Some(t.shortcut_invalid.into()));
            return;
        };
        if setting == OpenShortcut {
            self.config.open_shortcut = new;
        } else {
            self.config.sequence_shortcut = new;
        }
        self.reset_settings_page();
        let problem = self.register_shortcuts();
        if problem.is_none() {
            self.save();
        } else {
            (self.config.open_shortcut, self.config.sequence_shortcut) = old;
            self.register_shortcuts();
        }
        self.set_note(problem);
    }

    /// When a modifier goes up and the shortcut is still not complete, another program can have
    /// taken the other key.
    pub fn on_key_up(&mut self, key: VIRTUAL_KEY) {
        let note = with(self.texts().shortcut_not_seen, shell::taskbar_app());
        if let Some(page) = &mut self.popup.settings
            && page.is_capturing()
            && page.note.is_none()
            && MODIFIER_KEYS.contains(&key)
        {
            page.note = Some(note);
            self.repaint();
        }
    }

    /// Another window came to the front, maybe because of the shortcut that was being pressed.
    pub fn on_focus_lost(&mut self) {
        let is_capturing = self.is_capturing();
        self.close_popup();
        if is_capturing && [VK_LWIN, VK_RWIN].into_iter().any(keyboard::is_down) {
            let t = self.texts();
            if keyboard::is_down(VK_V) && shell::is_explorer() {
                self.notify(t.win_v_taken);
            } else {
                self.notify(&with(t.shortcut_not_seen, shell::taskbar_app()));
            }
        }
    }

    pub fn on_settings_key(&mut self, key: VIRTUAL_KEY) -> bool {
        let Some(page) = &mut self.popup.settings else {
            return false;
        };
        let setting = ALL[page.selected];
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
            VK_ESCAPE => self.show_settings(false),
            VK_RETURN if matches!(page.typing, Some((Clear, _))) => self.finish_clear(),
            VK_RETURN if page.typing.is_some() => self.finish_limit(),
            VK_UP => page.selected = step(page.selected, -1, ALL.len()),
            VK_DOWN => page.selected = step(page.selected, 1, ALL.len()),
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
        let mut bar = area.take_top(TOP_BAR);
        self.popup.handle = bar;
        bar.take_left(6.0);
        bar.take_right(6.0);
        let close = bar.take_right(34.0).inset(2.0, 7.0);
        self.button(canvas, close, icon::CLOSE, Target::Close, false);
        self.button(canvas, bar.take_left(34.0).inset(2.0, 7.0), icon::BACK, Target::Back, false);
        bar.take_left(8.0);
        canvas.text(t.settings, bar, 14.0, true, Align::Left, theme.text);

        let Some(page) = &self.popup.settings else {
            return;
        };
        let (selected, note) = (page.selected, page.note.as_deref().unwrap_or(t.privacy_note));
        let note = canvas.paragraph(note, &[], false, 13.0, area.w - 36.0);
        for (i, setting) in ALL.into_iter().enumerate() {
            let row = area.take_top(ROW).inset(8.0, 1.0);
            if i == selected {
                canvas.fill_faint(row, 8.0, theme.hover, 0.6);
            }
            self.paint_setting(canvas, row.inset(10.0, 0.0), setting);
        }
        if let Ok((paragraph, height)) = note {
            let y = area.y + (area.h - height) / 2.0 - 2.0;
            canvas.put_paragraph(&paragraph, area.x + 18.0, y);
        }
    }

    fn paint_setting(&mut self, canvas: &Canvas, mut row: Rect, setting: Setting) {
        let t = self.texts();
        let theme = canvas.theme;
        let config = &self.config;
        let Some(page) = &self.popup.settings else {
            return;
        };
        let name = |texts: &[&'static str], place: usize| texts[place].to_string();
        let typing = page.typing.as_ref().filter(|(typing, _)| *typing == setting);
        let typed = typing.map(|(_, number)| format!("{number}|"));
        let value = match setting {
            Theme => {
                let chosen = theme::index(&config.theme);
                for (i, other) in THEMES.iter().enumerate().rev() {
                    let place = row.take_right(28.0);
                    let (x, y) = (place.x + 14.0, place.y + place.h / 2.0);
                    canvas.circle(
                        x,
                        y,
                        11.0,
                        if i == chosen { theme.accent } else { theme.border },
                    );
                    canvas.circle(x, y, 9.0, other.background);
                    canvas.circle(x, y, 4.5, other.accent);
                    self.popup.targets.push((place, Target::Theme(i)));
                }
                name(&t.themes, chosen)
            }
            WinV | Startup => {
                let is_on = if setting == WinV {
                    shell::takes_win_v()
                } else {
                    shell::starts_with_windows()
                };
                let switch = row.take_right(40.0);
                let switch = switch.inset(0.0, (switch.h - 22.0) / 2.0);
                canvas.fill(switch, 11.0, if is_on { theme.accent } else { theme.border });
                if setting == WinV && page.confirming {
                    canvas.outline(switch, 11.0, theme.accent, 2.0);
                }
                let x = if is_on { switch.right() - 11.0 } else { switch.x + 11.0 };
                let knob = if is_on { theme.on_accent } else { theme.background };
                canvas.circle(x, switch.y + 11.0, 7.0, knob);
                self.popup.targets.push((switch, Target::Press(setting)));
                String::new()
            }
            OpenShortcut | SequenceShortcut | Clear => {
                let is_active = page.capturing == Some(setting) || typed.is_some();
                let text = match setting {
                    _ if page.capturing == Some(setting) => t.press_keys,
                    OpenShortcut => &config.open_shortcut,
                    SequenceShortcut => &config.sequence_shortcut,
                    _ => typed.as_deref().unwrap_or(t.clear_button),
                };
                let pill = row.take_right(canvas.text_width(text, 12.5, false) + 24.0);
                let pill = pill.inset(0.0, (pill.h - 28.0) / 2.0);
                let (back, front) = if is_active {
                    (theme.accent, theme.on_accent)
                } else {
                    (theme.surface, theme.text)
                };
                canvas.fill(pill, 8.0, back);
                canvas.outline(pill, 8.0, theme.border, 1.0);
                canvas.text(text, pill, 12.5, false, Align::Center, front);
                self.popup.targets.push((pill, Target::Press(setting)));
                String::new()
            }
            Mode | Position | Limit | Language => {
                let is_typing = typed.is_some();
                let text = match setting {
                    Mode => name(&t.modes, config.mode as usize),
                    Position => name(&t.positions, config.position as usize),
                    Limit => typed.unwrap_or(config.limit.to_string()),
                    _ => LANGUAGES
                        .iter()
                        .find(|l| l.code == config.language)
                        .map_or(t.language_auto, |l| l.name)
                        .to_string(),
                };
                let next = row.take_right(28.0).inset(0.0, 8.0);
                let middle = row.take_right(130.0).inset(0.0, 8.0);
                let previous = row.take_right(28.0).inset(0.0, 8.0);
                if setting == Limit {
                    canvas.fill(middle, 7.0, theme.surface);
                    let edge = if is_typing { theme.accent } else { theme.border };
                    canvas.outline(middle, 7.0, edge, 1.0);
                }
                canvas.text(&text, middle, 13.0, false, Align::Center, theme.text);
                self.popup.targets.push((middle, Target::Press(setting)));
                self.button(canvas, previous, icon::PREVIOUS, Target::Step(setting, -1), false);
                self.button(canvas, next, icon::NEXT, Target::Step(setting, 1), false);
                String::new()
            }
        };
        let label = label(t, setting);
        let width = canvas.text_width(label, 13.5, false).min(row.w);
        canvas.text(label, rect(row.x, row.y, row.w, row.h), 13.5, false, Align::Left, theme.text);
        row.take_left(width + 10.0);
        if row.w > 20.0 {
            canvas.text(&value, row, 12.5, false, Align::Left, theme.muted);
        }
    }
}
