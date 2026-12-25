//! Exports the history, as usual files or as one file with a password, and imports the second kind.

use crate::clipboard::{FILES, PNG, TEXT, file_paths, from_utf16};
use crate::crypt::{self, Key};
use crate::files;
use crate::history::{History, Item};
use crate::preview::local_time;
use std::fs::File;
use std::io::{BufReader, BufWriter, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};

/// How a file with a password starts. After it come the salt of the password and the items, each
/// with its size before it. An empty item says that the file is whole.
const MARK: &[u8] = b"CesvyExport1";
pub const EXTENSION: &str = "cesvy";

pub enum Job {
    /// To a folder made inside this one.
    Files(PathBuf),
    /// To this file, with this password.
    Protected(PathBuf, String),
    Import(PathBuf, String),
}

pub enum Done {
    Exported(usize, PathBuf),
    /// The ids that the items have in the history.
    Imported(Vec<u64>),
}

/// Takes a while. When it imports, the files of the items are ready for `History::read_items`.
pub fn run(history: &mut History, job: &Job) -> Result<Done> {
    match job {
        Job::Files(folder) => {
            let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_millis() as u64);
            let folder = folder.join(format!("Cesvy {}", time_name(now)));
            Ok(Done::Exported(export_files(history, &folder)?, folder))
        }
        Job::Protected(path, password) => {
            let unfinished = path.with_added_extension(files::UNFINISHED);
            let result = export_protected(history, &unfinished, password)
                .and_then(|count| std::fs::rename(&unfinished, path).map(|()| count));
            if result.is_err() {
                let _ = std::fs::remove_file(&unfinished);
            }
            Ok(Done::Exported(result?, path.clone()))
        }
        Job::Import(path, password) => import(history, path, password).map(Done::Imported),
    }
}

/// A date and time that can be the name of a file.
fn time_name(id: u64) -> String {
    let t = local_time(id);
    let (date, time) = ([t.wYear, t.wMonth, t.wDay], [t.wHour, t.wMinute, t.wSecond]);
    let join = |numbers: [u16; 3]| numbers.map(|number| format!("{number:02}")).join("-");
    format!("{} {}", join(date), join(time))
}

fn export_files(history: &History, folder: &Path) -> Result<usize> {
    std::fs::create_dir(folder)?;
    let mut count = 0;
    for Item { id, app, .. } in history.items() {
        let parts = match history.parts(*id) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue, // deleted in the meantime
            parts => parts?,
        };
        let part = |name| parts.iter().find(|(n, _)| n == name).map(|(_, bytes)| bytes);
        let (extension, content) = if let Some(files) = part(FILES) {
            ("txt", file_paths(files).join("\r\n").into_bytes())
        } else if let Some(text) = part(TEXT) {
            ("txt", from_utf16(text).into_bytes())
        } else if let Some(png) = part(PNG) {
            ("png", png.clone())
        } else {
            continue;
        };
        // The milliseconds keep the names apart.
        let name = format!("{}-{:03} {app}", time_name(*id), id % 1000);
        std::fs::write(folder.join(format!("{}.{extension}", name.trim_end())), content)?;
        count += 1;
    }
    Ok(count)
}

fn export_protected(history: &History, path: &Path, password: &str) -> Result<usize> {
    let salt = crypt::random::<{ crypt::SALT }>()?;
    let key = Key::from_password(password, &salt)?;
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(MARK)?;
    file.write_all(&salt)?;
    let mut count = 0;
    let mut write = |count: usize, content: &[u8]| {
        // The place of each item is its name, so none can be taken out or change places.
        let sealed = key.seal(&count.to_string(), content)?;
        let size = u32::try_from(sealed.len()).map_err(|_| ErrorKind::FileTooLarge)?;
        file.write_all(&size.to_le_bytes())?;
        file.write_all(&sealed)
    };
    for item in history.items() {
        if let Some(packed) = history.pack(item.id)? {
            write(count, &packed)?;
            count += 1;
        }
    }
    write(count, &[])?;
    file.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(count)
}

fn import(history: &mut History, path: &Path, password: &str) -> Result<Vec<u64>> {
    let mut start = [0; MARK.len() + crypt::SALT];
    File::open(path)?.read_exact(&mut start)?;
    let salt = start.strip_prefix(MARK).ok_or(ErrorKind::InvalidData)?;
    let key = Key::from_password(password, salt)?;
    // First everything is checked, so that a damaged file changes nothing.
    read_protected(path, &key, |_| Ok(()))?;
    let mut ids = Vec::new();
    read_protected(path, &key, |packed| {
        ids.push(history.unpack(packed)?);
        Ok(())
    })?;
    Ok(ids)
}

/// Gives each item to `keep`. `InvalidInput` means that the password is wrong.
fn read_protected(path: &Path, key: &Key, mut keep: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let file = File::open(path)?;
    let mut left = file.metadata()?.len();
    let mut file = BufReader::new(file);
    let mut read = |size: usize| {
        // A damaged size could ask for more memory than there is.
        left = left.checked_sub(size as u64).ok_or(ErrorKind::InvalidData)?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size)?;
        bytes.resize(size, 0);
        file.read_exact(&mut bytes).map(|()| bytes)
    };
    read(MARK.len() + crypt::SALT)?;
    for place in 0.. {
        let size = read(4)?.try_into().map_or(0, u32::from_le_bytes);
        let packed = match key.open(&place.to_string(), &read(size as usize)?) {
            Err(e) if place == 0 && e.kind() == ErrorKind::InvalidData => {
                return Err(ErrorKind::InvalidInput.into());
            }
            packed => packed?,
        };
        if packed.is_empty() {
            break;
        }
        keep(&packed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::Copied;
    use crate::history::Kind;

    #[test]
    fn what_is_exported_can_be_imported() {
        let folder = std::env::temp_dir().join(format!("cesvy-test-{}-backup", std::process::id()));
        let load = |name| History::load(folder.join(name)).unwrap().0;
        let mut old = load("old");
        for text in ["one\r\ntwo é 😀", "three"] {
            let bytes = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let parts = vec![(TEXT.to_string(), bytes)];
            let copied = Copied { app: "a".into(), kind: Kind::Text, text: text.into(), parts };
            old.add(copied, 10).unwrap();
        }
        let path = folder.join("export.cesvy");
        let job = Job::Protected(path.clone(), "long enough".into());
        assert!(matches!(run(&mut old, &job), Ok(Done::Exported(2, _))));

        let mut new = load("new");
        let mut import = |password: &str| {
            let done = run(&mut new, &Job::Import(path.clone(), password.into()));
            done.map(|_| new.items().to_vec()).map_err(|e| e.kind())
        };
        assert_eq!(import("wrong"), Err(ErrorKind::InvalidInput));
        let whole = std::fs::read(&path).unwrap();
        for size in [0, 10, 40, whole.len() / 2, whole.len() - 60, whole.len() - 1] {
            std::fs::write(&path, &whole[..size]).unwrap();
            assert!(import("long enough").is_err(), "{size}");
        }
        std::fs::write(&path, &whole).unwrap();
        assert_eq!(import("long enough").unwrap(), old.items());
        assert_eq!(import("long enough").unwrap().len(), 2);

        let Ok(Done::Exported(2, files)) = run(&mut old, &Job::Files(folder.clone())) else {
            panic!("not exported");
        };
        let files = std::fs::read_dir(files).unwrap().map(|file| file.unwrap().path());
        let mut texts: Vec<_> = files.map(|path| std::fs::read_to_string(path).unwrap()).collect();
        texts.sort();
        assert_eq!(texts, ["one\r\ntwo é 😀", "three"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
