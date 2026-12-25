//! The page that asks for a password: to open the history, to choose or change the password, and
//! to export and import. It covers the rest of the window.

use crate::backup::Job;
use crate::draw::{Align, Canvas, Rect};
use crate::i18n::Language;
use crate::popup::{TOP_BAR, Target, icon, is_held};
use crate::shell::Choice;
use crate::{App, clipboard};
use std::io::ErrorKind;
use std::path::PathBuf;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const LOCK_SIZE: (f32, f32) = (400.0, 250.0);
const SHORTEST: usize = 8;

pub enum Purpose {
    Unlock,
    /// The current password, before it is changed.
    Current,
    New,
    Export,
    Import(PathBuf),
}

pub struct PasswordPage {
    purpose: Purpose,
    typed: String,
    /// A new password is typed twice.
    first: Option<String>,
    /// What was wrong.
    problem: Option<String>,
}

impl PasswordPage {
    fn explanation(&self, t: &Language, has_password: bool) -> String {
        match self.purpose {
            _ if self.first.is_some() => t.password_repeat.into(),
            Purpose::Unlock => t.password_unlock.into(),
            Purpose::Current => t.password_current.into(),
            Purpose::New if has_password => format!("{}\n{}", t.password_new, t.password_remove),
            Purpose::New => t.password_new.into(),
            Purpose::Export => t.password_export.into(),
            Purpose::Import(_) => t.password_import.into(),
        }
    }
}

impl App {
    pub fn ask_password(&mut self, purpose: Purpose) {
        let (typed, first, problem) = (String::new(), None, None);
        self.popup.password = Some(PasswordPage { purpose, typed, first, problem });
        self.repaint();
    }

    pub fn on_password_key(&mut self, key: VIRTUAL_KEY) -> bool {
        match key {
            VK_ESCAPE => self.leave_password(),
            VK_RETURN => self.finish_password(),
            // For those who keep it in a password manager.
            VK_V if is_held(VK_CONTROL) => {
                let text = clipboard::text(self.window).unwrap_or_default();
                if let Some(page) = &mut self.popup.password {
                    page.typed.extend(text.chars().filter(|c| !c.is_control()));
                }
            }
            _ => return false,
        }
        self.repaint();
        true
    }

    pub fn on_password_char(&mut self, c: char) {
        if let Some(page) = &mut self.popup.password {
            match c {
                '\u{8}' => _ = page.typed.pop(),
                '\u{7f}' => page.typed.clear(), // Ctrl+Backspace
                _ if c.is_control() => {}
                _ => page.typed.push(c),
            }
            self.repaint();
        }
    }

    pub fn leave_password(&mut self) {
        if self.history.is_locked() {
            self.close_popup();
        } else {
            self.popup.password = None;
        }
    }

    pub fn finish_password(&mut self) {
        let t = self.texts();
        let has_password = self.history.has_password();
        let Some(page) = &mut self.popup.password else {
            return;
        };
        let typed = std::mem::take(&mut page.typed);
        page.problem = None;
        if matches!(page.purpose, Purpose::New | Purpose::Export) {
            let is_removing = has_password && typed.is_empty() && page.first.is_none();
            if matches!(page.purpose, Purpose::New) && is_removing {
                self.set_password(None);
                return;
            }
            match page.first.take() {
                None if typed.chars().count() < SHORTEST => {
                    page.problem = Some(t.password_short.into());
                    return;
                }
                None => {
                    page.first = Some(typed);
                    return;
                }
                Some(first) if first != typed => {
                    page.problem = Some(t.password_different.into());
                    return;
                }
                Some(_) => {}
            }
        }
        match &page.purpose {
            Purpose::Unlock => match self.history.unlock(&typed) {
                Ok(errors) => {
                    self.popup.password = None;
                    self.tray.set_tip("Cesvy");
                    if let Some(problem) = self.on_history_read(&errors) {
                        self.notify(&problem);
                    }
                    self.update_list();
                    self.resize();
                }
                Err(e) if e.kind() == ErrorKind::InvalidData => {
                    page.problem = Some(t.password_wrong.into());
                }
                Err(e) => page.problem = Some(e.to_string()),
            },
            Purpose::Current if self.history.is_password(&typed) => {
                self.ask_password(Purpose::New);
            }
            Purpose::Current => page.problem = Some(t.password_wrong.into()),
            Purpose::New => self.set_password(Some(&typed)),
            Purpose::Export => self.choose_file(Choice::SaveExport, Some(typed)),
            Purpose::Import(path) => {
                let job = Job::Import(path.clone(), typed);
                self.start_job(job);
            }
        }
    }

    fn set_password(&mut self, password: Option<&str>) {
        let t = self.texts();
        self.popup.password = None;
        let result = self.history.set_password(password);
        if self.report(result, t.save_failed).is_some() {
            let note = if password.is_some() { t.password_set } else { t.password_removed };
            self.set_note(Some(note.into()));
        }
    }

    pub fn paint_password(&mut self, canvas: &Canvas, mut area: Rect) {
        let t = self.texts();
        let theme = canvas.theme;
        let mut bar = area.take_top(TOP_BAR);
        self.popup.handle = bar;
        bar.take_left(6.0);
        bar.take_right(6.0);
        let close = bar.take_right(34.0).inset(2.0, 7.0);
        self.button(canvas, close, icon::CLOSE, Target::Close, false);
        if self.history.is_locked() {
            canvas.icon(icon::LOCK, bar.take_left(34.0), 14.0, theme.accent);
        } else {
            let back = bar.take_left(34.0).inset(2.0, 7.0);
            self.button(canvas, back, icon::BACK, Target::Back, false);
        }
        bar.take_left(8.0);
        canvas.text(t.password, bar, 14.0, true, Align::Left, theme.text);

        let Some(page) = &self.popup.password else {
            return;
        };
        let mut area = area.inset(24.0, 8.0);
        let explanation = page.explanation(t, self.history.has_password());
        if let Ok((text, height)) = canvas.paragraph(&explanation, &[], false, 13.0, area.w) {
            canvas.put_paragraph(&text, area.x, area.y);
            area.take_top(height + 16.0);
        }
        let mut field = area.take_top(38.0);
        let go = field.take_right(38.0);
        field.w -= 8.0;
        canvas.fill(field, 8.0, theme.surface);
        canvas.outline(field, 8.0, theme.accent, 1.0);
        let inside = field.inset(12.0, 0.0);
        let dot = 10.0;
        let seen = page.typed.chars().count().min(((inside.w - 4.0) / dot) as usize);
        let middle = inside.y + inside.h / 2.0;
        for i in 0..seen {
            canvas.circle(inside.x + 4.0 + i as f32 * dot, middle, 3.0, theme.text);
        }
        let caret = Rect { x: inside.x + seen as f32 * dot, y: middle - 9.0, w: 1.5, h: 18.0 };
        canvas.fill(caret, 0.0, theme.accent);
        if let Some(problem) = &page.problem {
            area.take_top(10.0);
            if let Ok((text, _)) = canvas.paragraph(problem, &[], false, 13.0, area.w) {
                canvas.put_paragraph(&text, area.x, area.y);
            }
        }
        self.button(canvas, go, icon::NEXT, Target::Confirm, true);
    }
}
