//! The preview beside the history: loads it, draws it, scrolls it and plays its sound.

use crate::draw::{Align, Canvas, Rect, rect};
use crate::history::Item;
use crate::i18n::with;
use crate::popup::{PANE, Target, icon, look};
use crate::preview::{self, Body, Preview, Request};
use crate::{App, LOADED_PREVIEW, WM_PREVIEW, WM_SOUND_FAILED};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, HSTRING, implement};

/// A preview ready to be drawn.
pub struct Shown {
    pub preview: Preview,
    pub paragraph: Option<IDWriteTextLayout>,
    pub picture: Option<ID2D1Bitmap>,
    pub height: f32,
}

impl App {
    /// Loads the preview of the selected item, one at a time.
    pub fn update_preview(&mut self) {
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

    pub fn show_preview(&mut self, preview: Preview) {
        let Some(canvas) = &self.popup.canvas else {
            return;
        };
        let width = PANE - 32.0;
        let mut shown = Shown { preview, paragraph: None, picture: None, height: 0.0 };
        let paragraph = match &shown.preview.body {
            Body::Text { text, spans, fixed_width } => {
                canvas.paragraph(text, spans, *fixed_width, 13.0, width).ok()
            }
            Body::Failed(reason) => {
                let text = match reason.as_str() {
                    "" => self.texts().damaged.to_string(),
                    reason => with(self.texts().no_preview, reason),
                };
                canvas.paragraph(&text, &[], false, 13.0, width).ok()
            }
            Body::Picture(picture) => {
                let shrink = (width / picture.width as f32).min(1.0 / self.popup.scale);
                shown.height = picture.height as f32 * shrink;
                shown.picture = canvas.load(picture).ok();
                None
            }
            Body::Missing => None,
        };
        if let Some((layout, height)) = paragraph {
            shown.paragraph = Some(layout);
            shown.height = height;
        }
        self.popup.shown = Some(shown);
    }

    pub fn toggle_peek(&mut self) {
        if look(self.config.mode).pane {
            self.toggle_sound();
        } else if self.popup.peek || self.selected().is_some() {
            self.popup.peek = !self.popup.peek;
            self.stop_sound();
            self.resize();
        }
    }

    pub fn stop_sound(&mut self) {
        if let Some(player) = self.popup.player.take() {
            let _ = unsafe { player.Shutdown() };
        }
    }

    pub fn toggle_sound(&mut self) {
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

    pub fn scroll_pane(&mut self, by: f32) {
        let Some(shown) = &self.popup.shown else {
            return;
        };
        let (page, pages) = (shown.preview.page, shown.preview.pages);
        let end = (shown.height - self.popup.pane.h).max(0.0);
        let scroll = self.popup.pane_scroll + by;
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

    /// What is known about the item, in the bottom fifth of the preview or a little more.
    fn paint_details(&self, canvas: &Canvas, area: &mut Rect, item: &Item, preview: &Preview) {
        const LINE: f32 = 18.0;
        let t = self.texts();
        let theme = canvas.theme;
        let stored = preview::date_text(preview::windows_time(item.id), t.code);
        let mut details = preview.details.clone();
        details.extend([(t.origin, item.app.clone()), (t.stored, stored)]);
        details.push((t.stored_for, self.age(item)));
        details.retain(|(_, value)| !value.is_empty());

        let width = area.w - 24.0;
        let text_width = |text: &str| canvas.text_width(text, 11.5, false);
        // What does not fit in half a line takes as many lines as it needs.
        let (wide, pairs): (Vec<_>, Vec<_>) = details.into_iter().partition(|(label, value)| {
            [t.file_name, t.file_path].contains(label)
                || text_width(label) + text_width(value) + 16.0 > width / 2.0
        });
        let indent = wide.iter().map(|(label, _)| text_width(label)).fold(0.0, f32::max) + 10.0;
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

    pub fn paint_pane(&mut self, canvas: &Canvas, area: Rect) {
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
