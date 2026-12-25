//! Writing files that survive a power cut.

use std::fs::{File, remove_file, rename};
use std::io::{Result, Write};
use std::path::Path;

/// The ending of a file that is still being written.
pub const UNFINISHED: &str = "new";

/// Writes a file, or puts it in place of the old one. If the power goes out in the middle, the old
/// one is still whole.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let unfinished = path.with_added_extension(UNFINISHED);
    let result = File::create(&unfinished)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all() // without this, it could be renamed before its content is on the disk
        })
        .and_then(|()| rename(&unfinished, path));
    if result.is_err() {
        let _ = remove_file(unfinished);
    }
    result
}
