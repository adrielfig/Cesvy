//! The items that were copied. Each one is kept in encrypted files, beside the `key` to open them:
//! `.item` with what the list shows, `.clip` with everything that was copied, and `.thumb` with a
//! small version of an image. Only the first of them stays in memory.

use crate::clipboard::{Copied, PNG, Part};
use crate::crypt::{self, Key, StoredKey};
use crate::{files, images};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// How much of a text the list and the search know, in characters.
const TEXT_IN_MEMORY: usize = 2000;
const THUMB_SIZE: u32 = 96;
/// The files of an item. The first one is written last and removed first, so an item that shows up
/// in the list is always whole.
const EXTENSIONS: [&str; 3] = ["item", "clip", "thumb"];
/// Without the key everything is lost, so there are two of it.
const KEY_FILES: [&str; 2] = ["key", "key.copy"];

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

#[derive(Clone)]
pub struct History {
    folder: PathBuf,
    /// `None` until the password is typed.
    key: Option<Key>,
    /// The key as the password protects it, if there is a password.
    locked: Option<Vec<u8>>,
    /// The newest first.
    items: Vec<Item>,
}

impl History {
    /// Also says why some items could not be read. An error means that nothing can be read.
    pub fn load(folder: PathBuf) -> Result<(Self, Vec<Error>)> {
        std::fs::create_dir_all(&folder)?;
        let mut history = History { folder, key: None, locked: None, items: Vec::new() };
        match read_key(&history.folder)? {
            Some(StoredKey::Open(key)) => history.key = Some(key),
            Some(StoredKey::Locked(locked)) => history.locked = Some(locked),
            None => {
                history.key = Some(Key::new()?);
                history.set_password(None)?;
            }
        }
        let errors = history.read_items();
        Ok((history, errors))
    }

    pub fn is_locked(&self) -> bool {
        self.key.is_none()
    }

    pub fn has_password(&self) -> bool {
        self.locked.is_some()
    }

    pub fn is_password(&self, password: &str) -> bool {
        self.locked.as_ref().is_some_and(|locked| crypt::unlock(locked, password).is_ok())
    }

    /// Opens the history with the password, and says why some items could not be read.
    pub fn unlock(&mut self, password: &str) -> Result<Vec<Error>> {
        let locked = self.locked.as_ref().ok_or(ErrorKind::InvalidData)?;
        self.key = Some(crypt::unlock(locked, password)?);
        Ok(self.read_items())
    }

    /// Protects the key with this password, or only with Windows. The items stay as they are.
    pub fn set_password(&mut self, password: Option<&str>) -> Result<()> {
        let stored = self.key()?.store(password)?;
        let locked = match StoredKey::read(&stored)? {
            StoredKey::Locked(locked) => Some(locked),
            StoredKey::Open(_) => None,
        };
        // Once the first is written, it counts: the next start brings the other up to date.
        files::write(&self.folder.join(KEY_FILES[0]), &stored)?;
        self.locked = locked;
        files::write(&self.folder.join(KEY_FILES[1]), &stored)
    }

    fn key(&self) -> Result<&Key> {
        self.key.as_ref().ok_or(ErrorKind::PermissionDenied.into())
    }

    /// Reads the list again, and says why some items could not be read.
    pub fn read_items(&mut self) -> Vec<Error> {
        let (mut items, mut errors, mut rest) = (Vec::new(), Vec::new(), Vec::new());
        if self.is_locked() {
            return errors;
        }
        let entries = match std::fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(e) => return vec![e],
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
            if extension == files::UNFINISHED {
                let _ = std::fs::remove_file(path);
                continue;
            }
            let Some(id) = path.file_stem().and_then(|name| name.to_str()?.parse().ok()) else {
                continue;
            };
            match extension {
                "item" => match self.read_item(id) {
                    Ok(item) => items.push(item),
                    Err(e) => errors.push(e),
                },
                "clip" | "thumb" => rest.push((id, path)),
                _ => {}
            }
        }
        // What is left of an item that was being kept or removed when the power went out.
        for (id, path) in rest {
            if !self.file(id, "item").exists() {
                let _ = std::fs::remove_file(path);
            }
        }
        items.sort_by_key(|item: &Item| std::cmp::Reverse(item.id));
        self.items = items;
        errors
    }

    fn read_item(&self, id: u64) -> Result<Item> {
        let path = self.file(id, "item");
        if crypt::is_old(&std::fs::read(&path)?) {
            // From before 1.5.0. The `.item` goes last, so that it can go on if it is interrupted.
            for extension in EXTENSIONS.into_iter().rev() {
                match std::fs::read(self.file(id, extension)) {
                    Ok(old) if crypt::is_old(&old) => {
                        self.write(id, extension, &crypt::open_old(&old)?)?;
                    }
                    Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
        }
        let text = String::from_utf8(self.read(id, "item")?).map_err(|_| ErrorKind::InvalidData)?;
        Item::parse(id, &text).ok_or(ErrorKind::InvalidData.into())
    }

    fn read(&self, id: u64, extension: &str) -> Result<Vec<u8>> {
        let sealed = std::fs::read(self.file(id, extension))?;
        self.key()?.open(&format!("{id}.{extension}"), &sealed)
    }

    fn write(&self, id: u64, extension: &str, bytes: &[u8]) -> Result<()> {
        let sealed = self.key()?.seal(&format!("{id}.{extension}"), bytes)?;
        files::write(&self.file(id, extension), &sealed)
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
        self.write(item.id, "clip", &join(&copied.parts))?;
        if let Some((_, png)) = copied.parts.iter().find(|(name, _)| name == PNG) {
            let small = images::open(png)
                .and_then(|image| images::fit(&image, THUMB_SIZE, THUMB_SIZE))
                .and_then(|image| images::to_png(&image))?;
            self.write(item.id, "thumb", &small)?;
        }
        self.write(item.id, "item", item.to_text().as_bytes())?;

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
        self.read(id, "clip").map(|bytes| split(&bytes))
    }

    pub fn thumb(&self, id: u64) -> Result<Vec<u8>> {
        self.read(id, "thumb")
    }

    /// The newest first.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The files of an item in one piece, to export it. `None` if it was deleted.
    pub fn pack(&self, id: u64) -> Result<Option<Vec<u8>>> {
        let mut parts = vec![("id".to_string(), id.to_le_bytes().to_vec())];
        for extension in EXTENSIONS {
            match self.read(id, extension) {
                Ok(bytes) => parts.push((extension.to_string(), bytes)),
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ if extension != "thumb" => return Ok(None),
                _ => {}
            }
        }
        Ok(Some(join(&parts)))
    }

    /// Keeps an item from `pack`, unless the same is already here. Says its id here.
    pub fn unpack(&mut self, packed: &[u8]) -> Result<u64> {
        let parts = split(packed);
        let part = |name| parts.iter().find(|(n, _)| n == name).map(|(_, bytes)| &bytes[..]);
        let item = || {
            let id = u64::from_le_bytes(part("id")?.try_into().ok()?);
            Item::parse(id, std::str::from_utf8(part("item")?).ok()?)
        };
        let (Some(mut item), Some(_)) = (item(), part("clip")) else {
            return Err(ErrorKind::InvalidData.into());
        };
        if let Some(same) = self.items.iter().find(|other| other.hash == item.hash) {
            return Ok(same.id);
        }
        while self.get(item.id).is_some() {
            item.id += 1;
        }
        for extension in EXTENSIONS.into_iter().rev() {
            if let Some(bytes) = part(extension) {
                self.write(item.id, extension, bytes)?;
            }
        }
        let id = item.id;
        let place = self.items.partition_point(|other| other.id > id);
        self.items.insert(place, item);
        Ok(id)
    }

    pub fn toggle_pin(&mut self, id: u64) -> Result<()> {
        if let Some(place) = self.items.iter().position(|item| item.id == id) {
            let mut item = self.items[place].clone();
            item.pinned = !item.pinned;
            self.write(id, "item", item.to_text().as_bytes())?;
            self.items[place] = item;
        }
        Ok(())
    }

    pub fn remove(&mut self, id: u64) -> Result<()> {
        for extension in EXTENSIONS {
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
    pub fn trim(&mut self, limit: usize) -> Result<()> {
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

fn read_key(folder: &Path) -> Result<Option<StoredKey>> {
    let files = KEY_FILES.map(|name| std::fs::read(folder.join(name)));
    let mut problem = None;
    for file in &files {
        let error = match file.as_ref().map(|bytes| (bytes, StoredKey::read(bytes))) {
            Ok((good, Ok(key))) => {
                // Repairs the other one, or brings it up to date with the password.
                for (name, file) in KEY_FILES.iter().zip(&files) {
                    if file.as_ref().ok() != Some(good) {
                        files::write(&folder.join(name), good)?;
                    }
                }
                return Ok(Some(key));
            }
            Ok((_, Err(e))) => e,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => Error::new(e.kind(), e.to_string()),
        };
        problem = problem.or(Some(error));
    }
    problem.map_or(Ok(None), Err)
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
        let mut history = History::load(folder.0.clone()).unwrap().0;
        let id = history.add(text("first\nsecond line, é 😀"), 10).unwrap();
        history.toggle_pin(id).unwrap();
        history.add(text("other"), 10).unwrap();

        let loaded = History::load(folder.0.clone()).unwrap().0;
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
        let mut history = History::load(folder.0.clone()).unwrap().0;
        for word in ["a", "b", "a", "a"] {
            history.add(text(word), 10).unwrap();
        }
        assert_eq!(texts(&history), ["a", "b"]);
        let files = std::fs::read_dir(&folder.0).unwrap().count();
        assert_eq!(files, 2 * 2 + KEY_FILES.len());
    }

    #[test]
    fn the_limit_spares_pinned_items() {
        let folder = Folder::new("limit");
        let mut history = History::load(folder.0.clone()).unwrap().0;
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
        let mut history = History::load(folder.0.clone()).unwrap().0;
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
        let mut history = History::load(folder.0.clone()).unwrap().0;
        history.add(text("Olá Mundo"), 10).unwrap();
        history.add(text("other"), 10).unwrap();
        assert_eq!(history.find(Tab::Text, " olá ").len(), 1);
        assert_eq!(history.find(Tab::All, "NOTEPAD").len(), 2);
        assert!(history.find(Tab::Images, "").is_empty());
    }

    #[test]
    fn the_password_keeps_the_history_closed() {
        let folder = Folder::new("password");
        let mut history = History::load(folder.0.clone()).unwrap().0;
        history.add(text("one"), 10).unwrap();
        history.set_password(Some("long enough")).unwrap();
        history.add(text("two"), 10).unwrap();

        let mut loaded = History::load(folder.0.clone()).unwrap().0;
        assert!(loaded.is_locked() && loaded.items.is_empty());
        assert!(loaded.add(text("three"), 10).is_err());
        assert!(loaded.unlock("wrong").is_err() && loaded.is_locked());
        assert!(loaded.unlock("long enough").unwrap().is_empty());
        assert_eq!(texts(&loaded), ["two", "one"]);
        assert!(loaded.is_password("long enough") && !loaded.is_password("wrong"));

        loaded.set_password(None).unwrap();
        assert_eq!(texts(&History::load(folder.0.clone()).unwrap().0), ["two", "one"]);
    }

    #[test]
    fn one_good_key_is_enough() {
        let folder = Folder::new("key");
        let mut history = History::load(folder.0.clone()).unwrap().0;
        history.add(text("a"), 10).unwrap();
        for name in KEY_FILES {
            std::fs::write(folder.0.join(name), "damage").unwrap();
            assert_eq!(texts(&History::load(folder.0.clone()).unwrap().0), ["a"]);
        }
        for name in KEY_FILES {
            std::fs::write(folder.0.join(name), "damage").unwrap();
        }
        let error = History::load(folder.0.clone()).err().unwrap();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn what_a_power_cut_left_goes_away() {
        let folder = Folder::new("cut");
        let mut history = History::load(folder.0.clone()).unwrap().0;
        history.add(text("whole"), 10).unwrap();
        for name in ["5.clip", "5.thumb", "6.clip.new", "7.item.new", "key.new"] {
            std::fs::write(folder.0.join(name), "half").unwrap();
        }
        let (loaded, errors) = History::load(folder.0.clone()).unwrap();
        assert!(texts(&loaded) == ["whole"] && errors.is_empty());
        let files = std::fs::read_dir(&folder.0).unwrap().count();
        assert_eq!(files, 2 + KEY_FILES.len());
    }

    #[test]
    fn unpacking_skips_what_is_already_there() {
        let (from, to) = (Folder::new("from"), Folder::new("to"));
        let mut old = History::load(from.0.clone()).unwrap().0;
        let pinned = old.add(text("pinned"), 10).unwrap();
        old.toggle_pin(pinned).unwrap();
        old.add(text("both"), 10).unwrap();
        let mut new = History::load(to.0.clone()).unwrap().0;
        let both = new.add(text("both"), 10).unwrap();

        let ids: Vec<_> = old.items().iter().map(|item| item.id).collect();
        let packed = ids.iter().map(|id| old.pack(*id).unwrap().unwrap());
        let ids: Vec<_> = packed.map(|packed| new.unpack(&packed).unwrap()).collect();
        assert_eq!(ids, [both, pinned]);
        assert_eq!(new.items().len(), 2);
        let loaded = History::load(to.0.clone()).unwrap().0;
        assert_eq!(loaded.items, new.items);
        assert!(loaded.get(pinned).unwrap().pinned);
        assert_eq!(loaded.parts(pinned).unwrap(), text("pinned").parts);
        assert!(new.unpack(b"junk").is_err());
    }
}
