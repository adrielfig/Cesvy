//! Settings, kept in a small text file beside the program.

use std::io::{ErrorKind, Result};
use std::path::Path;

/// How many days items are kept, in the order of the texts in `i18n`. Zero is forever.
pub const KEEP_DAYS: [u64; 5] = [1, 7, 30, 90, 0];
pub const LIMITS: std::ops::RangeInclusive<usize> = 1..=10_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Minimal,
    Compact,
    Normal,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Position {
    Mouse,
    Center,
    Top,
    Bottom,
    Left,
    Right,
    Last,
}

/// In the order of the texts in `i18n`, with their names in the settings file.
pub const MODES: [(Mode, &str); 4] = [
    (Mode::Minimal, "minimal"),
    (Mode::Compact, "compact"),
    (Mode::Normal, "normal"),
    (Mode::Full, "full"),
];
pub const POSITIONS: [(Position, &str); 7] = [
    (Position::Mouse, "mouse"),
    (Position::Center, "center"),
    (Position::Top, "top"),
    (Position::Bottom, "bottom"),
    (Position::Left, "left"),
    (Position::Right, "right"),
    (Position::Last, "last"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// A name from `theme::THEMES`.
    pub theme: String,
    pub mode: Mode,
    pub position: Position,
    /// Where the window was last dragged to, in pixels of the screen.
    pub last_x: i32,
    pub last_y: i32,
    /// How many items the history keeps, besides the pinned ones.
    pub limit: usize,
    /// One of `KEEP_DAYS`.
    pub keep_days: u64,
    /// The programs whose copies are not kept, without ".exe".
    pub ignored: Vec<String>,
    /// Enter pastes without formatting, and Shift+Enter with it.
    pub plain_paste: bool,
    pub open_shortcut: String,
    pub sequence_shortcut: String,
    pub pause_shortcut: String,
    /// A code from `i18n`, or "auto" to follow Windows.
    pub language: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: "dark".into(),
            mode: Mode::Normal,
            position: Position::Mouse,
            last_x: 100,
            last_y: 100,
            limit: 200,
            keep_days: 0,
            ignored: Vec::new(),
            plain_paste: false,
            open_shortcut: "Ctrl+Alt+V".into(),
            sequence_shortcut: "Ctrl+Alt+B".into(),
            pause_shortcut: String::new(),
            language: "auto".into(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            result => result.map(|text| Self::parse(&text)),
        }
    }

    /// Settings that are missing or make no sense keep their default.
    fn parse(text: &str) -> Self {
        let mut c = Config::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "theme" => c.theme = value.into(),
                "mode" => c.mode = named(&MODES, value).unwrap_or(c.mode),
                "position" => c.position = named(&POSITIONS, value).unwrap_or(c.position),
                "last_x" => c.last_x = value.parse().unwrap_or(c.last_x),
                "last_y" => c.last_y = value.parse().unwrap_or(c.last_y),
                "limit" => {
                    let limit = value.parse().unwrap_or(c.limit);
                    c.limit = limit.clamp(*LIMITS.start(), *LIMITS.end());
                }
                "keep_days" => {
                    let days = value.parse().ok().filter(|days| KEEP_DAYS.contains(days));
                    c.keep_days = days.unwrap_or(c.keep_days);
                }
                "ignored" => {
                    let names = value.split('|').filter(|name| !name.is_empty());
                    c.ignored = names.map(String::from).collect();
                }
                "plain_paste" => c.plain_paste = value == "true",
                "open_shortcut" => c.open_shortcut = value.into(),
                "sequence_shortcut" => c.sequence_shortcut = value.into(),
                "pause_shortcut" => c.pause_shortcut = value.into(),
                "language" => c.language = value.into(),
                _ => {}
            }
        }
        c
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_text())
    }

    fn to_text(&self) -> String {
        [
            format!("theme={}", self.theme),
            format!("mode={}", MODES[self.mode as usize].1),
            format!("position={}", POSITIONS[self.position as usize].1),
            format!("last_x={}", self.last_x),
            format!("last_y={}", self.last_y),
            format!("limit={}", self.limit),
            format!("keep_days={}", self.keep_days),
            // Windows does not allow this character in names.
            format!("ignored={}", self.ignored.join("|")),
            format!("plain_paste={}", self.plain_paste),
            format!("open_shortcut={}", self.open_shortcut),
            format!("sequence_shortcut={}", self.sequence_shortcut),
            format!("pause_shortcut={}", self.pause_shortcut),
            format!("language={}", self.language),
        ]
        .map(|line| line + "\r\n")
        .concat()
    }
}

fn named<T: Copy>(all: &[(T, &str)], name: &str) -> Option<T> {
    all.iter().find(|(_, n)| *n == name).map(|(value, _)| *value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_loading() {
        let c = Config {
            theme: "ocean".into(),
            mode: Mode::Full,
            position: Position::Last,
            last_x: -1200,
            last_y: 40,
            limit: 1234,
            keep_days: 30,
            ignored: vec!["Bank App".into(), "notepad".into()],
            plain_paste: true,
            open_shortcut: "Win+J".into(),
            sequence_shortcut: "F9".into(),
            pause_shortcut: "Ctrl+F8".into(),
            language: "ja".into(),
        };
        assert_eq!(Config::parse(&c.to_text()), c);
    }

    #[test]
    fn bad_values_keep_the_defaults() {
        let c = Config::parse("limit=0\nmode=huge\nposition=\njunk\nlast_x=a");
        assert_eq!(c, Config { limit: 1, ..Config::default() });
        assert_eq!(Config::parse("limit=99999999").limit, 10_000);
        assert_eq!(Config::parse("keep_days=-3").keep_days, 0);
    }

    #[test]
    fn the_lists_follow_the_order_of_the_options() {
        assert!(MODES.iter().enumerate().all(|(i, (mode, _))| *mode as usize == i));
        assert!(POSITIONS.iter().enumerate().all(|(i, (position, _))| *position as usize == i));
    }
}
