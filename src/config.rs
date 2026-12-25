//! Settings, kept in a small text file beside the program, and in a copy of it.

use crate::files;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// How many days items are kept, in the order of the texts in `i18n`. Zero is forever.
pub const KEEP_DAYS: [u64; 5] = [1, 7, 30, 90, 0];
/// Percent of the usual size.
pub const SIZES: std::ops::RangeInclusive<usize> = 75..=200;
pub const LIMITS: std::ops::RangeInclusive<usize> = 1..=10_000;
/// The largest text or image, in megabytes. A 32-bit program has at most 2 GB of memory, and
/// keeping an item takes several copies of it.
pub const MB_LIMITS: std::ops::RangeInclusive<usize> =
    1..=if cfg!(target_pointer_width = "32") { 64 } else { 500 };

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
    /// Of everything that is drawn, in percent.
    pub size: usize,
    pub position: Position,
    /// Where the window was last dragged to, in pixels of the screen.
    pub last_x: i32,
    pub last_y: i32,
    /// How many items the history keeps, besides the pinned ones.
    pub limit: usize,
    /// Larger ones are not kept.
    pub text_mb: usize,
    pub image_mb: usize,
    /// One of `KEEP_DAYS`.
    pub keep_days: u64,
    /// The programs whose copies are not kept, without ".exe".
    pub ignored: Vec<String>,
    /// Enter pastes without formatting, and Shift+Enter with it.
    pub plain_paste: bool,
    /// Installs new versions without asking.
    pub auto_update: bool,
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
            size: 100,
            position: Position::Mouse,
            last_x: 100,
            last_y: 100,
            limit: 200,
            text_mb: 64,
            image_mb: 64,
            keep_days: 0,
            ignored: Vec::new(),
            plain_paste: false,
            auto_update: true,
            open_shortcut: "Ctrl+Alt+V".into(),
            sequence_shortcut: "Ctrl+Alt+B".into(),
            pause_shortcut: String::new(),
            language: "auto".into(),
        }
    }
}

/// Why the settings file could not be used, and what took its place.
pub enum Problem {
    /// The last settings that were saved, from their copy.
    CopyUsed(Error),
    /// What could be read of the file, and the defaults for the rest.
    Lost(Error),
}

fn copy_path(path: &Path) -> PathBuf {
    path.with_extension("copy.ini")
}

impl Config {
    pub fn load(path: &Path) -> (Self, Option<Problem>) {
        let read = |path: &Path| std::fs::read_to_string(path).map(|text| Self::parse(&text));
        let damaged = || Error::from(ErrorKind::InvalidData);
        let (config, error) = match read(path) {
            Ok((config, true)) => return (config, None),
            Err(e) if e.kind() == ErrorKind::NotFound => return (Self::default(), None),
            Ok((config, false)) => (config, damaged()),
            Err(e) => (Self::default(), e),
        };
        match read(&copy_path(path)) {
            Ok((copy, true)) => (copy, Some(Problem::CopyUsed(error))),
            _ => (config, Some(Problem::Lost(error))),
        }
    }

    pub fn shortcuts(&self) -> [&str; 3] {
        [&self.open_shortcut, &self.sequence_shortcut, &self.pause_shortcut]
    }

    /// What makes no sense keeps its default. Also says whether everything made sense: a damaged
    /// file has nothing that is known, or has values that Cesvy never writes.
    fn parse(text: &str) -> (Self, bool) {
        let mut c = Config::default();
        let (mut known, mut wrong) = (0, 0);
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            let is_right = match key.trim() {
                "theme" => set(&mut c.theme, Some(value.into())),
                "mode" => set(&mut c.mode, named(&MODES, value)),
                "size" => set(&mut c.size, number(value, SIZES)),
                "position" => set(&mut c.position, named(&POSITIONS, value)),
                "last_x" => set(&mut c.last_x, value.parse().ok()),
                "last_y" => set(&mut c.last_y, value.parse().ok()),
                "limit" => set(&mut c.limit, number(value, LIMITS)),
                "text_mb" => set(&mut c.text_mb, number(value, MB_LIMITS)),
                "image_mb" => set(&mut c.image_mb, number(value, MB_LIMITS)),
                "keep_days" => {
                    let days = value.parse().ok().filter(|days| KEEP_DAYS.contains(days));
                    set(&mut c.keep_days, days)
                }
                "ignored" => {
                    let names = value.split('|').filter(|name| !name.is_empty());
                    set(&mut c.ignored, Some(names.map(String::from).collect()))
                }
                "plain_paste" => set(&mut c.plain_paste, value.parse().ok()),
                "auto_update" => set(&mut c.auto_update, value.parse().ok()),
                "open_shortcut" => set(&mut c.open_shortcut, Some(value.into())),
                "sequence_shortcut" => set(&mut c.sequence_shortcut, Some(value.into())),
                "pause_shortcut" => set(&mut c.pause_shortcut, Some(value.into())),
                "language" => set(&mut c.language, Some(value.into())),
                _ => continue,
            };
            known += 1;
            wrong += !is_right as usize;
        }
        (c, known > 0 && wrong == 0)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        files::write(path, self.to_text().as_bytes())?;
        files::write(&copy_path(path), self.to_text().as_bytes())
    }

    fn to_text(&self) -> String {
        [
            format!("theme={}", self.theme),
            format!("mode={}", MODES[self.mode as usize].1),
            format!("size={}", self.size),
            format!("position={}", POSITIONS[self.position as usize].1),
            format!("last_x={}", self.last_x),
            format!("last_y={}", self.last_y),
            format!("limit={}", self.limit),
            format!("text_mb={}", self.text_mb),
            format!("image_mb={}", self.image_mb),
            format!("keep_days={}", self.keep_days),
            // Windows does not allow this character in names.
            format!("ignored={}", self.ignored.join("|")),
            format!("plain_paste={}", self.plain_paste),
            format!("auto_update={}", self.auto_update),
            format!("open_shortcut={}", self.open_shortcut),
            format!("sequence_shortcut={}", self.sequence_shortcut),
            format!("pause_shortcut={}", self.pause_shortcut),
            format!("language={}", self.language),
        ]
        .map(|line| line + "\r\n")
        .concat()
    }
}

/// Leaves the setting as it is, and says so, if there is no value.
fn set<T>(setting: &mut T, value: Option<T>) -> bool {
    let is_right = value.is_some();
    if let Some(value) = value {
        *setting = value;
    }
    is_right
}

fn number(value: &str, limits: std::ops::RangeInclusive<usize>) -> Option<usize> {
    Some(value.parse::<usize>().ok()?.clamp(*limits.start(), *limits.end()))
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
            size: 125,
            position: Position::Last,
            last_x: -1200,
            last_y: 40,
            limit: 1234,
            text_mb: 5,
            image_mb: 25,
            keep_days: 30,
            ignored: vec!["Bank App".into(), "notepad".into()],
            plain_paste: true,
            auto_update: false,
            open_shortcut: "Win+J".into(),
            sequence_shortcut: "F9".into(),
            pause_shortcut: "Ctrl+F8".into(),
            language: "ja".into(),
        };
        assert_eq!(Config::parse(&c.to_text()), (c, true));
    }

    #[test]
    fn bad_values_keep_the_defaults() {
        let c = Config::parse("limit=0\nmode=huge\nposition=\njunk\nlast_x=a");
        assert_eq!(c, (Config { limit: 1, ..Config::default() }, false));
        assert_eq!(Config::parse("limit=99999999").0.limit, 10_000);
        assert_eq!(Config::parse("text_mb=99999999").0.text_mb, *MB_LIMITS.end());
        assert_eq!(Config::parse("size=0").0.size, *SIZES.start());
        assert_eq!(Config::parse("keep_days=-3").0.keep_days, 0);
        assert!(Config::parse("theme=ocean\nfrom_the_future=1").1);
    }

    #[test]
    fn a_damaged_file_gives_way_to_its_copy() {
        let folder = std::env::temp_dir().join(format!("cesvy-test-{}-ini", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("cesvy.ini");
        assert!(matches!(Config::load(&path), (c, None) if c == Config::default()));

        let saved = Config { limit: 5000, ..Config::default() };
        saved.save(&path).unwrap();
        assert!(matches!(Config::load(&path), (c, None) if c == saved));
        // The last one is what a power cut often leaves.
        for damage in [&b""[..], b"junk", b"limit=5x00", b"\xff\xfe=\x81", &[0; 300]] {
            std::fs::write(&path, damage).unwrap();
            let (config, problem) = Config::load(&path);
            assert!(config == saved && matches!(problem, Some(Problem::CopyUsed(_))));
        }
        std::fs::write(copy_path(&path), "").unwrap();
        std::fs::write(&path, "theme=ocean\nlimit=5x00").unwrap();
        let (config, problem) = Config::load(&path);
        assert!(config.theme == "ocean" && matches!(problem, Some(Problem::Lost(_))));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_lists_follow_the_order_of_the_options() {
        assert!(MODES.iter().enumerate().all(|(i, (mode, _))| *mode as usize == i));
        assert!(POSITIONS.iter().enumerate().all(|(i, (position, _))| *position as usize == i));
    }
}
