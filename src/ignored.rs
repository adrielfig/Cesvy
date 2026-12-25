//! The page of the settings with the programs to ignore.

use crate::draw::{Align, Canvas, Rect, rect};
use crate::popup::{TOP_BAR, Target};
use crate::settings::{NOTE, paint_switch, step};
use crate::{App, privacy, shell};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const APP_ROW: f32 = 36.0;

#[derive(Default)]
pub struct AppList {
    names: Vec<String>,
    selected: usize,
    scroll: f32,
}

impl App {
    /// The programs that are ignored, that have a window or that something was copied from.
    pub fn list_apps(&self) -> AppList {
        let mut names = self.config.ignored.clone();
        names.sort_by_key(|name| name.to_lowercase());
        let mut others = shell::open_apps();
        others.extend(self.history.apps().cloned());
        others.sort_by_key(|name| name.to_lowercase());
        for name in others {
            // Password managers are always ignored, so there is nothing to choose.
            let is_known = names.iter().any(|other| other.eq_ignore_ascii_case(&name));
            if !is_known && !privacy::is_vault(&name) && name != "Cesvy" {
                names.push(name);
            }
        }
        AppList { names, ..Default::default() }
    }

    fn app_list(&mut self) -> Option<&mut AppList> {
        self.popup.settings.as_mut()?.apps.as_mut()
    }

    fn is_app_ignored(&self, name: &str) -> bool {
        self.config.ignored.iter().any(|other| other.eq_ignore_ascii_case(name))
    }

    pub fn toggle_app(&mut self, index: usize) {
        let Some(list) = self.app_list() else {
            return;
        };
        list.selected = index;
        let Some(name) = list.names.get(index).cloned() else {
            return;
        };
        if self.is_app_ignored(&name) {
            self.config.ignored.retain(|other| !other.eq_ignore_ascii_case(&name));
        } else {
            self.config.ignored.push(name);
        }
        self.save();
    }

    pub fn scroll_apps(&mut self, by: f32) {
        let height = self.popup.height - TOP_BAR - NOTE;
        if let Some(list) = self.app_list() {
            let end = (list.names.len() as f32 * APP_ROW - height).max(0.0);
            list.scroll = (list.scroll + by).clamp(0.0, end);
            self.repaint();
        }
    }

    fn select_app(&mut self, by: i32) {
        let height = self.popup.height - TOP_BAR - NOTE;
        if let Some(list) = self.app_list() {
            list.selected = step(list.selected, by, list.names.len().max(1));
            let top = list.selected as f32 * APP_ROW;
            list.scroll = list.scroll.min(top).max(top + APP_ROW - height);
        }
    }

    pub fn on_apps_key(&mut self, key: VIRTUAL_KEY) -> bool {
        match key {
            VK_ESCAPE => self.leave_settings(),
            VK_UP => self.select_app(-1),
            VK_DOWN => self.select_app(1),
            VK_RETURN | VK_SPACE => {
                if let Some(index) = self.app_list().map(|list| list.selected) {
                    self.toggle_app(index);
                }
            }
            _ => return false,
        }
        self.repaint();
        true
    }

    pub fn paint_apps(&mut self, canvas: &Canvas, area: Rect) {
        let theme = canvas.theme;
        let Some(list) = self.popup.settings.as_ref().and_then(|page| page.apps.as_ref()) else {
            return;
        };
        canvas.clip(area);
        for (i, name) in list.names.iter().enumerate() {
            let y = area.y + i as f32 * APP_ROW - list.scroll;
            if y + APP_ROW <= area.y || y >= area.bottom() {
                continue;
            }
            let row = rect(area.x, y, area.w, APP_ROW).inset(8.0, 1.0);
            if i == list.selected {
                canvas.fill_faint(row, 8.0, theme.hover, 0.6);
            }
            let mut inside = row.inset(10.0, 0.0);
            paint_switch(canvas, inside.take_right(40.0), self.is_app_ignored(name));
            canvas.text(name, inside, 13.5, false, Align::Left, theme.text);
            // What is scrolled out of sight cannot be clicked.
            let top = row.y.max(area.y);
            let seen = Rect { y: top, h: row.bottom().min(area.bottom()) - top, ..row };
            self.popup.targets.push((seen, Target::App(i)));
        }
        canvas.unclip();
    }
}
