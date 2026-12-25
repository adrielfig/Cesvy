//! Draws the history and the preview.

use crate::App;
use crate::draw::{Align, Canvas, Rect, rect};
use crate::history::{Item, Kind, TABS, Tab};
use crate::i18n::with;
use crate::images;
use crate::popup::{Look, PANE, SHADOW, TOP_BAR, Target, icon, look};
use crate::preview::{self, Body, Preview, size_text};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

impl App {
    pub fn paint(&mut self) {
        // Taken out while painting, which also changes the rest.
        let Some(canvas) = self.popup.canvas.take() else {
            return;
        };
        if canvas.begin().is_ok() {
            self.popup.targets.clear();
            self.popup.handle = Rect::default();
            let pane = if self.has_pane() { PANE } else { 0.0 };
            let width = self.popup_size().0 + pane;
            let mut area = rect(SHADOW, SHADOW, width, self.popup.height);
            let window = area;
            let theme = canvas.theme;

            canvas.shadow(window, SHADOW);
            canvas.fill(window, theme.radius, theme.background);
            if self.popup.settings.is_some() {
                self.paint_settings(&canvas, area);
            } else {
                if pane > 0.0 {
                    let pane = if self.popup.pane_on_left {
                        area.take_left(PANE)
                    } else {
                        area.take_right(PANE)
                    };
                    self.paint_pane(&canvas, pane);
                }
                self.paint_history(&canvas, area);
            }
            canvas.outline(window, theme.radius, theme.border, 1.0);

            let pane = if self.popup.pane_on_left { pane } else { 0.0 };
            let pixels = |size: f32| (size * self.popup.scale) as i32;
            let place =
                POINT { x: self.popup.x - pixels(SHADOW + pane), y: self.popup.y - pixels(SHADOW) };
            let _ = canvas.end(self.window, place);
        }
        self.popup.canvas = Some(canvas);
    }

    fn paint_history(&mut self, canvas: &Canvas, mut area: Rect) {
        let look = look(self.config.mode);
        let theme = canvas.theme;
        if look.top_bar {
            let mut bar = area.take_top(TOP_BAR);
            self.popup.handle = bar;
            bar.take_left(12.0);
            bar.take_right(6.0);
            for (symbol, target) in [
                (icon::CLOSE, Target::Close),
                (icon::SETTINGS, Target::Settings),
                (icon::QUEUE, Target::Collect),
            ] {
                let is_on = target == Target::Collect && self.collecting;
                self.button(canvas, bar.take_right(34.0).inset(2.0, 7.0), symbol, target, is_on);
            }
            if !self.queue.is_empty() {
                let count = self.queue.len().to_string();
                let badge = bar.take_right(canvas.text_width(&count, 11.0, true).max(8.0) + 12.0);
                let badge = badge.inset(1.0, 13.0);
                canvas.fill(badge, 9.0, theme.accent);
                canvas.text(&count, badge, 11.0, true, Align::Center, theme.on_accent);
            }
            if look.detailed {
                let logo = bar.take_left(24.0).inset(0.0, 10.0);
                canvas.fill(logo, 7.0, theme.accent);
                canvas.icon(icon::PASTE, logo, 13.0, theme.on_accent);
                bar.take_left(10.0);
                canvas.text("Ferpas", bar, 14.0, true, Align::Left, theme.text);
            } else {
                bar.w -= 6.0;
                self.paint_search(canvas, bar.inset(0.0, 7.0));
            }
        }
        if look.detailed {
            self.paint_search(canvas, area.take_top(36.0).inset(12.0, 1.0));
        } else if !look.top_bar && !self.popup.search.is_empty() {
            self.paint_search(canvas, area.take_top(38.0).inset(6.0, 4.0));
        }
        if look.tabs {
            self.paint_tabs(canvas, area.take_top(44.0).inset(12.0, 8.0));
        }
        if look.footer {
            let footer = area.take_bottom(30.0);
            canvas.fill(Rect { h: 1.0, ..footer }, 0.0, theme.border);
            let hint = self.hint().unwrap_or(self.texts().hint_keys);
            canvas.text(hint, footer.inset(14.0, 0.0), 11.0, false, Align::Left, theme.muted);
        }
        self.paint_list(canvas, area.inset(6.0, if look.tabs { 0.0 } else { 6.0 }), &look);
    }

    /// What the button under the mouse does.
    fn hint(&self) -> Option<&'static str> {
        let t = self.texts();
        match self.popup.hover? {
            Target::Collect => Some(t.hint_collect),
            Target::Settings => Some(t.settings),
            Target::Pin(_) => Some(t.hint_pin),
            Target::Queue(_) => Some(t.hint_queue),
            Target::Delete(_) => Some(t.hint_delete),
            _ => None,
        }
    }

    pub fn button(&mut self, canvas: &Canvas, area: Rect, symbol: char, target: Target, on: bool) {
        let theme = canvas.theme;
        let is_hovered = self.popup.hover == Some(target);
        let color = match (on, is_hovered) {
            (true, _) => theme.on_accent,
            (_, true) => theme.text,
            _ => theme.muted,
        };
        if on {
            canvas.fill(area, 7.0, theme.accent);
        } else if is_hovered {
            canvas.fill_faint(area, 7.0, theme.text, 0.12);
        }
        let size = if symbol == icon::CLOSE { 10.0 } else { 14.0 };
        canvas.icon(symbol, area, size, color);
        self.popup.targets.push((area, target));
    }

    fn paint_search(&self, canvas: &Canvas, area: Rect) {
        let theme = canvas.theme;
        canvas.fill(area, 8.0, theme.surface);
        canvas.outline(area, 8.0, theme.border, 1.0);
        let mut area = area.inset(4.0, 0.0);
        canvas.icon(icon::SEARCH, area.take_left(26.0), 13.0, theme.muted);
        area.w -= 6.0;
        let search = &self.popup.search;
        if search.is_empty() {
            // Sizes without a footer show the hints here.
            let hint = self.hint().filter(|_| !look(self.config.mode).footer);
            let text = hint.unwrap_or(self.texts().search);
            canvas.text(text, area, 13.0, false, Align::Left, theme.muted);
            return;
        }
        // The end of a long search is what matters.
        let width = canvas.text_width(search, 13.0, false);
        canvas.clip(area);
        let start = area.x - (width + 3.0 - area.w).max(0.0);
        let line = Rect { x: start, w: width + 1.0, ..area };
        canvas.text(search, line, 13.0, false, Align::Left, theme.text);
        let caret = rect(start + width + 1.0, area.y + area.h / 2.0 - 8.0, 1.5, 16.0);
        canvas.fill(caret, 0.0, theme.accent);
        canvas.unclip();
    }

    fn paint_tabs(&mut self, canvas: &Canvas, mut area: Rect) {
        let theme = canvas.theme;
        let icons = [icon::ALL, icon::TEXT, icon::IMAGE, icon::FILES, icon::PIN];
        for (i, tab) in TABS.into_iter().enumerate() {
            let target = Target::Tab(tab);
            if self.popup.tab.unwrap_or(Tab::All) != tab {
                self.button(canvas, area.take_left(36.0), icons[i], target, false);
                area.take_left(4.0);
                continue;
            }
            // Only the chosen one shows its name.
            let name = self.texts().tabs[i];
            let mut chosen = area.take_left(canvas.text_width(name, 12.5, true) + 44.0);
            canvas.fill(chosen, 14.0, theme.accent);
            chosen.take_left(10.0);
            canvas.icon(icons[i], chosen.take_left(18.0), 13.0, theme.on_accent);
            chosen.take_left(6.0);
            canvas.text(name, chosen, 12.5, true, Align::Left, theme.on_accent);
            area.take_left(4.0);
        }
    }

    fn paint_list(&mut self, canvas: &Canvas, area: Rect, look: &Look) {
        let theme = canvas.theme;
        self.popup.list = area;
        if self.popup.items.is_empty() {
            let t = self.texts();
            let is_new =
                self.popup.search.is_empty() && self.popup.tab.is_none_or(|t| t == Tab::All);
            let text = if is_new { t.empty } else { t.nothing_found };
            let middle = rect(area.x, area.y + area.h / 2.0 - 40.0, area.w, 40.0);
            canvas.icon(icon::PASTE, middle, 30.0, theme.border);
            let below = Rect { y: middle.bottom() + 4.0, h: 24.0, ..middle };
            canvas.text(text, below, 13.0, false, Align::Center, theme.muted);
            return;
        }
        canvas.clip(area);
        let targets_before = self.popup.targets.len();
        let first = (self.popup.scroll / look.row) as usize;
        let last = ((self.popup.scroll + area.h) / look.row).ceil() as usize;
        for index in first..last.min(self.popup.items.len()) {
            let y = area.y + index as f32 * look.row - self.popup.scroll;
            self.paint_row(canvas, rect(area.x, y, area.w, look.row), index, look);
        }
        canvas.unclip();
        // What is scrolled out of sight cannot be clicked.
        for (target, _) in &mut self.popup.targets[targets_before..] {
            let bottom = target.bottom().min(area.bottom());
            target.y = target.y.max(area.y);
            target.h = bottom - target.y;
        }

        let total = self.popup.items.len() as f32 * look.row;
        if total > area.h {
            let height = (area.h * area.h / total).max(24.0);
            let y = area.y + self.popup.scroll / (total - area.h) * (area.h - height);
            canvas.fill(rect(area.right() + 1.0, y, 3.0, height), 1.5, theme.border);
        }
    }

    fn paint_row(&mut self, canvas: &Canvas, area: Rect, index: usize, look: &Look) {
        let theme = canvas.theme;
        let Some(item) = self.history.get(self.popup.items[index]).cloned() else {
            return;
        };
        let is_selected = index == self.popup.selected;
        let mut area = area.inset(0.0, 1.0);
        if is_selected {
            canvas.fill(area, 8.0, theme.hover);
        }
        self.popup.targets.push((area, Target::Row(index)));
        area = area.inset(8.0, 0.0);

        if is_selected {
            for (symbol, target) in [
                (icon::DELETE, Target::Delete(index)),
                (icon::PIN, Target::Pin(index)),
                (icon::QUEUE, Target::Queue(index)),
            ] {
                let side = (look.row - 4.0).min(28.0);
                let button = area.take_right(side);
                let button = button.inset(0.0, (button.h - side) / 2.0);
                let is_on = target == Target::Pin(index) && item.pinned;
                self.button(canvas, button, symbol, target, is_on);
                area.take_right(2.0);
            }
        } else if item.pinned {
            canvas.icon(icon::PIN, area.take_right(20.0), 12.0, theme.accent);
        }
        if let Some(place) = self.queue.iter().position(|id| *id == item.id) {
            let badge = area.take_right(24.0);
            let badge = badge.inset(2.0, (badge.h - 18.0) / 2.0);
            canvas.fill(badge, 9.0, theme.accent);
            let place = (place + 1).to_string();
            canvas.text(&place, badge, 11.0, true, Align::Center, theme.on_accent);
        }
        area.take_right(4.0);

        let symbol = match item.kind {
            Kind::Text => icon::TEXT,
            Kind::Link => icon::LINK,
            Kind::Image => icon::IMAGE,
            Kind::Files => icon::FILES,
        };
        let title = self.title(&item);
        if !look.detailed {
            canvas.icon(symbol, area.take_left(18.0), 12.0, theme.muted);
            area.take_left(8.0);
            canvas.text(&title, area, 13.0, false, Align::Left, theme.text);
            return;
        }
        let tile = area.take_left(38.0).inset(0.0, (area.h - 38.0) / 2.0);
        match self.thumb(canvas, &item) {
            Some(thumb) => {
                let _ = canvas.thumb(&thumb, tile, 7.0);
            }
            None => {
                canvas.fill(tile, 7.0, theme.surface);
                canvas.icon(symbol, tile, 16.0, theme.accent);
            }
        }
        area.take_left(10.0);
        let mut lines = area.inset(0.0, 8.0);
        canvas.text(&title, lines.take_top(20.0), 13.5, false, Align::Left, theme.text);
        let origin = [item.app.as_str(), &self.age(&item)].join(" · ");
        let origin = origin.trim_start_matches(" · ");
        canvas.text(origin, lines, 11.5, false, Align::Left, theme.muted);
    }

    fn thumb(&mut self, canvas: &Canvas, item: &Item) -> Option<ID2D1Bitmap> {
        if item.kind != Kind::Image {
            return None;
        }
        let load = || {
            let image = images::open(&self.history.thumb(item.id).ok()?).ok()?;
            canvas.load(&images::picture(&image).ok()?).ok()
        };
        self.popup.thumbs.entry(item.id).or_insert_with(load).clone()
    }

    /// One line that tells the item from the others.
    fn title(&self, item: &Item) -> String {
        match item.kind {
            Kind::Image => format!("{} {}", self.texts().image, item.text),
            Kind::Files if item.text.contains('\n') => {
                with(self.texts().files, item.text.lines().count())
            }
            Kind::Files => item.text.rsplit('\\').next().unwrap_or_default().to_string(),
            Kind::Text | Kind::Link => {
                let words: Vec<_> = item.text.split_whitespace().take(40).collect();
                words.join(" ").chars().take(200).collect()
            }
        }
    }

    fn age(&self, item: &Item) -> String {
        let t = self.texts();
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_millis() as u64);
        match now.saturating_sub(item.id) / 60_000 {
            0 => t.now.to_string(),
            minutes @ 1..60 => with(t.minutes, minutes),
            minutes @ 60..1440 => with(t.hours, minutes / 60),
            minutes => with(t.days, minutes / 1440),
        }
    }

    /// What is known about the item, in the bottom fifth of the preview or a little more.
    fn paint_details(&self, canvas: &Canvas, area: &mut Rect, item: &Item, preview: &Preview) {
        const LINE: f32 = 18.0;
        let t = self.texts();
        let theme = canvas.theme;
        let date = |time| preview::date_text(time, t.code);
        // From the milliseconds since 1970 to what Windows counts.
        let stored = date((item.id + 11_644_473_600_000) * 10_000);

        let mut wide = Vec::new();
        let mut size = preview.details.join(" · ");
        if let Some(file) = &preview.file {
            let name = file.path.file_name().map(|name| name.display().to_string());
            let folder = file.path.parent().map(|folder| folder.display().to_string());
            wide.push((t.file_name, name.unwrap_or_default()));
            wide.push((t.file_path, folder.unwrap_or_default()));
        } else if item.kind != Kind::Files {
            size = size_text(item.bytes as u64);
        }
        let mut pairs = vec![(t.size, size), (t.origin, item.app.clone())];
        if let Some(file) = &preview.file {
            pairs.extend([(t.created, date(file.created)), (t.modified, date(file.modified))]);
        }
        pairs.extend([(t.stored, stored), (t.stored_for, self.age(item))]);
        pairs.retain(|(_, value)| !value.is_empty());

        // Long names and paths take as many lines as they need.
        let labels = wide.iter().map(|(label, _)| canvas.text_width(label, 11.5, false));
        let indent = labels.fold(0.0, f32::max) + 10.0;
        let width = area.w - 24.0;
        let wide: Vec<_> = wide
            .iter()
            .filter_map(|(label, value)| {
                let paragraph = canvas.paragraph(value, &[], false, 11.5, width - indent).ok()?;
                Some((label, paragraph.0, paragraph.1.max(LINE)))
            })
            .collect();
        let lines = pairs.len().div_ceil(2) as f32 * LINE;
        let content = wide.iter().map(|(.., height)| height).sum::<f32>() + lines;
        let card = area.take_bottom((content + 20.0).max(area.h * 0.2).min(area.h * 0.5));
        canvas.fill(card, 9.0, theme.surface);
        canvas.outline(card, 9.0, theme.border, 1.0);

        let mut inside = card.inset(12.0, 10.0);
        canvas.clip(inside);
        for (label, paragraph, height) in wide {
            let line = inside.take_top(height);
            let label_area = Rect { h: LINE, ..line };
            canvas.text(label, label_area, 11.5, false, Align::Left, theme.muted);
            canvas.put_paragraph(&paragraph, line.x + indent, line.y + 1.0);
        }
        for pair in pairs.chunks(2) {
            let mut line = inside.take_top(LINE);
            let half = line.w / 2.0;
            for (label, value) in pair {
                let mut cell = line.take_left(half);
                canvas.text(label, cell, 11.5, false, Align::Left, theme.muted);
                cell.take_left(canvas.text_width(label, 11.5, false) + 8.0);
                cell.w -= 6.0;
                canvas.text(value, cell, 11.5, false, Align::Left, theme.text);
            }
        }
        canvas.unclip();
    }

    fn paint_pane(&mut self, canvas: &Canvas, area: Rect) {
        let theme = canvas.theme;
        self.popup.targets.push((area, Target::Pane));
        let edge = if self.popup.pane_on_left { area.right() } else { area.x };
        canvas.fill(rect(edge, area.y, 1.0, area.h), 0.0, theme.border);
        let item = self.selected().and_then(|id| self.history.get(id)).cloned();
        let (Some(item), Some(shown)) = (item, self.popup.shown.take()) else {
            return;
        };
        if shown.preview.id != item.id {
            self.popup.shown = Some(shown); // the right one is still loading
            return;
        }
        let mut area = area.inset(16.0, 14.0);
        self.paint_details(canvas, &mut area, &item, &shown.preview);
        area.take_bottom(12.0);
        self.popup.pane = area;

        canvas.clip(area);
        let y = area.y - self.popup.pane_scroll;
        if let Some(paragraph) = &shown.paragraph {
            canvas.put_paragraph(paragraph, area.x, y);
        } else if let (Some(picture), Body::Picture(size)) = (&shown.picture, &shown.preview.body) {
            let width = shown.height * size.width as f32 / size.height as f32;
            // A small picture goes in the middle.
            let y = y + ((area.h - shown.height) / 2.0).max(0.0);
            let x = area.x + (area.w - width) / 2.0;
            canvas.picture(picture, rect(x, y, width, shown.height));
        } else {
            let text = self.texts().missing;
            canvas.text(text, area, 13.0, false, Align::Center, theme.muted);
        }
        canvas.unclip();

        if shown.preview.sound.is_some() {
            let symbol = if self.is_playing() { icon::STOP } else { icon::PLAY };
            let (x, y) = (area.x + area.w / 2.0, area.bottom() - 34.0);
            canvas.circle(x, y, 24.0, theme.accent);
            let button = rect(x - 24.0, y - 24.0, 48.0, 48.0);
            canvas.icon(symbol, button, 18.0, theme.on_accent);
            self.popup.targets.push((button, Target::Sound));
        }
        self.popup.shown = Some(shown);
    }
}
