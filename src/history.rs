//! The items that were copied. Each one is kept in files that only this Windows user can read:
//! `.item` with what the list shows, `.clip` with everything that was copied, and `.thumb` with a
//! small version of an image. Only the first of them stays in memory.

use crate::clipboard::{Copied, PNG, Part};
use crate::images;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Error, ErrorKind, Result};
use std::path::PathBuf;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::core::PCWSTR;

/// How much of a text the list and the search know, in characters.
const TEXT_IN_MEMORY: usize = 2000;
const THUMB_SIZE: u32 = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Link,
    Image,
    Files,
}

const KINDS: [Kind; 4] = [Kind::Text, Kind::Link, Kind::Image, Kind::Files];

/// What the list shows, in the order of the texts in `i18n`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tab {
    All,
    Text,
    Images,
    Files,
    Pinned,
}

pub const TABS: [Tab; 5] = [Tab::All, Tab::Text, Tab::Images, Tab::Files, Tab::Pinned];

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// When it was copied, in milliseconds since 1970. Also the name of its files.
    pub id: u64,
    pub kind: Kind,
    pub pinned: bool,
    /// To notice when the same thing is copied again.
    hash: u64,
    pub bytes: usize,
    pub app: String,
    /// The beginning of the text, the paths of the files or the size of the image.
    pub text: String,
}

impl Item {
    fn to_text(&self) -> String {
        let Item { kind, pinned, hash, bytes, app, text, .. } = self;
        format!("{}\n{}\n{hash}\n{bytes}\n{app}\n{text}", *kind as u8, *pinned as u8)
    }

    fn parse(id: u64, text: &str) -> Option<Self> {
        let mut lines = text.splitn(6, '\n');
        Some(Item {
            id,
            kind: *KINDS.get(lines.next()?.parse::<usize>().ok()?)?,
            pinned: lines.next()? == "1",
            hash: lines.next()?.parse().ok()?,
            bytes: lines.next()?.parse().ok()?,
            app: lines.next()?.into(),
            text: lines.next()?.into(),
        })
    }

    fn matches(&self, tab: Tab, words: &str) -> bool {
        let in_tab = match tab {
            Tab::All => true,
            Tab::Text => matches!(self.kind, Kind::Text | Kind::Link),
            Tab::Images => self.kind == Kind::Image,
            Tab::Files => self.kind == Kind::Files,
            Tab::Pinned => self.pinned,
        };
        in_tab
            && (words.is_empty()
                || self.text.to_lowercase().contains(words)
                || self.app.to_lowercase().contains(words))
    }
}

/// For how long the same copy again counts as an echo of the last one.
const REPEATED_MS: u64 = 2000;

pub struct History {
    folder: PathBuf,
    /// The newest first.
    items: Vec<Item>,
}

impl History {
    /// Also says why some items could not be read.
    pub fn load(folder: PathBuf) -> (Self, Vec<Error>) {
        let (mut items, mut errors) = (Vec::new(), Vec::new());
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let id = path.file_stem().and_then(|name| name.to_str()?.parse().ok());
            let Some(id) = id.filter(|_| path.extension().is_some_and(|e| e == "item")) else {
                continue;
            };
            let item = read(path).and_then(|bytes| {
                let text = String::from_utf8(bytes).map_err(|_| ErrorKind::InvalidData)?;
                Item::parse(id, &text).ok_or(ErrorKind::InvalidData.into())
            });
            match item {
                Ok(item) => items.push(item),
                Err(e) => errors.push(e),
            }
        }
        items.sort_by_key(|item: &Item| std::cmp::Reverse(item.id));
        (History { folder, items }, errors)
    }

    fn file(&self, id: u64, extension: &str) -> PathBuf {
        self.folder.join(format!("{id}.{extension}"))
    }

    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// The items to show, with the pinned ones first.
    pub fn find(&self, tab: Tab, search: &str) -> Vec<u64> {
        let words = search.trim().to_lowercase();
        let mut found: Vec<_> = self.items.iter().filter(|i| i.matches(tab, &words)).collect();
        found.sort_by_key(|item| !item.pinned);
        found.into_iter().map(|item| item.id).collect()
    }

    /// Keeps a copy and says its id. What was already there moves to the top.
    pub fn add(&mut self, copied: Copied, limit: usize) -> Result<u64> {
        let mut hasher = DefaultHasher::new();
        copied.kind.hash_with(&copied, &mut hasher);
        let hash = hasher.finish();
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_millis() as u64);
        // Many apps announce the same copy more than once.
        let is_repeated = |item: &&Item| item.hash == hash && now < item.id + REPEATED_MS;
        if let Some(newest) = self.items.first().filter(is_repeated) {
            return Ok(newest.id);
        }
        let old = self.items.iter().find(|item| item.hash == hash).cloned();

        let newest = self.items.first().map_or(0, |item| item.id);
        let item = Item {
            id: now.max(newest + 1),
            kind: copied.kind,
            pinned: old.as_ref().is_some_and(|item| item.pinned),
            hash,
            bytes: copied.parts.iter().map(|(_, bytes)| bytes.len()).sum(),
            app: copied.app,
            text: copied.text.chars().take(TEXT_IN_MEMORY).collect(),
        };

        std::fs::create_dir_all(&self.folder)?;
        write(self.file(item.id, "clip"), &join(&copied.parts))?;
        if let Some((_, png)) = copied.parts.iter().find(|(name, _)| name == PNG) {
            let small = images::open(png)
                .and_then(|image| images::fit(&image, THUMB_SIZE, THUMB_SIZE))
                .and_then(|image| images::to_png(&image))?;
            write(self.file(item.id, "thumb"), &small)?;
        }
        write(self.file(item.id, "item"), item.to_text().as_bytes())?;

        let id = item.id;
        self.items.insert(0, item);
        if let Some(old) = old {
            self.remove(old.id)?;
        }
        self.trim(limit)?;
        Ok(id)
    }

    /// Everything that was copied, to paste it or show it.
    pub fn parts(&self, id: u64) -> Result<Vec<Part>> {
        read(self.file(id, "clip")).map(|bytes| split(&bytes))
    }

    pub fn thumb(&self, id: u64) -> Result<Vec<u8>> {
        read(self.file(id, "thumb"))
    }

    pub fn toggle_pin(&mut self, id: u64) -> Result<()> {
        let path = self.file(id, "item");
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
            item.pinned = !item.pinned;
            write(path, item.to_text().as_bytes())?;
        }
        Ok(())
    }

    pub fn remove(&mut self, id: u64) -> Result<()> {
        for extension in ["clip", "thumb", "item"] {
            match std::fs::remove_file(self.file(id, extension)) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        self.items.retain(|item| item.id != id);
        Ok(())
    }

    /// The items copied before this many days, besides the pinned ones. Zero days is forever.
    pub fn older_than(&self, days: u64) -> Vec<u64> {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_millis() as u64);
        let first = if days == 0 { 0 } else { now.saturating_sub(days * 24 * 60 * 60 * 1000) };
        let old = self.items.iter().filter(|item| !item.pinned && item.id < first);
        old.map(|item| item.id).collect()
    }

    /// The programs that the items came from.
    pub fn apps(&self) -> impl Iterator<Item = &String> {
        self.items.iter().map(|item| &item.app).filter(|app| !app.is_empty())
    }

    /// How many items `clear` would remove.
    pub fn unpinned(&self) -> usize {
        self.items.iter().filter(|item| !item.pinned).count()
    }

    /// Removes everything that is not pinned.
    pub fn clear(&mut self) -> Result<()> {
        self.trim(0)
    }

    /// Removes the oldest items over the limit, which does not count the pinned ones.
    fn trim(&mut self, limit: usize) -> Result<()> {
        let ids = self.items.iter().filter(|item| !item.pinned).map(|item| item.id);
        for id in ids.skip(limit).collect::<Vec<_>>() {
            self.remove(id)?;
        }
        Ok(())
    }
}

impl Kind {
    /// The other formats of a text can change from copy to copy, so they do not count.
    fn hash_with(self, copied: &Copied, hasher: &mut DefaultHasher) {
        match self {
            Kind::Image => copied.parts.hash(hasher),
            _ => copied.text.hash(hasher),
        }
    }
}

fn join(parts: &[Part]) -> Vec<u8> {
    let mut joined = Vec::new();
    for (name, bytes) in parts {
        for field in [name.as_bytes(), bytes] {
            joined.extend((field.len() as u32).to_le_bytes());
            joined.extend(field);
        }
    }
    joined
}

fn split(mut joined: &[u8]) -> Vec<Part> {
    let mut field = || {
        let (length, rest) = joined.split_first_chunk()?;
        let (field, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
        joined = rest;
        Some(field.to_vec())
    };
    std::iter::from_fn(|| Some((String::from_utf8(field()?).ok()?, field()?))).collect()
}

/// Writes a file that only this Windows user can read.
fn write(path: PathBuf, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, crypt(bytes, true)?)
}

fn read(path: PathBuf) -> Result<Vec<u8>> {
    crypt(&std::fs::read(path)?, false)
}

fn crypt(bytes: &[u8], protect: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut _ };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe {
        if protect {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, flags, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, flags, &mut output)
        }
        .map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::TEXT;

    fn text(text: &str) -> Copied {
        let bytes = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let parts = vec![(TEXT.to_string(), bytes)];
        Copied { app: "notepad".into(), kind: Kind::Text, text: text.into(), parts }
    }

    fn texts(history: &History) -> Vec<&str> {
        let ids = history.find(Tab::All, "");
        ids.into_iter().map(|id| history.get(id).unwrap().text.as_str()).collect()
    }

    /// An empty history in a folder of its own, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("cesvy-test-{}-{name}", std::process::id());
            Folder(std::env::temp_dir().join(name))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn survives_a_restart_and_is_encrypted() {
        let folder = Folder::new("restart");
        let mut history = History::load(folder.0.clone()).0;
        let id = history.add(text("first\nsecond line, é 😀"), 10).unwrap();
        history.toggle_pin(id).unwrap();
        history.add(text("other"), 10).unwrap();

        let loaded = History::load(folder.0.clone()).0;
        assert_eq!(loaded.items, history.items);
        assert_eq!(texts(&loaded), ["first\nsecond line, é 😀", "other"]);
        assert_eq!(loaded.parts(id).unwrap(), text("first\nsecond line, é 😀").parts);
        for entry in std::fs::read_dir(&folder.0).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            let bytes: Vec<u8> = bytes.into_iter().filter(|byte| *byte != 0).collect();
            assert!(!bytes.windows(6).any(|part| part == b"second"));
        }
    }

    #[test]
    fn copying_again_moves_to_the_top() {
        let folder = Folder::new("again");
        let mut history = History::load(folder.0.clone()).0;
        for word in ["a", "b", "a", "a"] {
            history.add(text(word), 10).unwrap();
        }
        assert_eq!(texts(&history), ["a", "b"]);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 4);
    }

    #[test]
    fn the_limit_spares_pinned_items() {
        let folder = Folder::new("limit");
        let mut history = History::load(folder.0.clone()).0;
        let first = history.add(text("pinned"), 2).unwrap();
        history.toggle_pin(first).unwrap();
        for word in ["a", "b", "c"] {
            history.add(text(word), 2).unwrap();
        }
        assert_eq!(texts(&history), ["pinned", "c", "b"]);
        history.clear().unwrap();
        assert_eq!(texts(&history), ["pinned"]);
    }

    #[test]
    fn old_items_are_found_except_the_pinned_ones() {
        let folder = Folder::new("old");
        let mut history = History::load(folder.0.clone()).0;
        for word in ["pinned", "old", "new"] {
            history.add(text(word), 10).unwrap();
        }
        for item in &mut history.items[1..] {
            item.id -= 2 * 24 * 60 * 60 * 1000;
            item.pinned = item.text == "pinned";
        }
        assert_eq!(history.older_than(1), [history.items[1].id]);
        assert!(history.older_than(7).is_empty());
        assert!(history.older_than(0).is_empty());

        history.items.remove(0);
        history.add(text("old"), 10).unwrap();
        assert!(history.older_than(1).is_empty(), "copying again makes it new");
    }

    #[test]
    fn finds_by_tab_text_and_app() {
        let folder = Folder::new("find");
        let mut history = History::load(folder.0.clone()).0;
        history.add(text("Olá Mundo"), 10).unwrap();
        history.add(text("other"), 10).unwrap();
        assert_eq!(history.find(Tab::Text, " olá ").len(), 1);
        assert_eq!(history.find(Tab::All, "NOTEPAD").len(), 2);
        assert!(history.find(Tab::Images, "").is_empty());
    }
}
