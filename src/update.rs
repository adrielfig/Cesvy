//! Newer versions, which come from GitHub. Cesvy looks for them once a day or when the user presses
//! the button, and goes online for nothing else.

use crate::i18n::with;
use crate::{App, UPDATE_ANSWER, UPDATE_TIMER, WM_UPDATE, files, free_memory};
use std::fs::{remove_file, rename};
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::time::Duration;
use windows::Foundation::Uri;
use windows::Storage::Streams::DataReader;
use windows::Web::Http::HttpClient;
use windows::Win32::Foundation::{ERROR_INVALID_DATA, HWND, LPARAM, WPARAM};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetTimer, WM_CLOSE};
use windows::core::{Error, HSTRING, Result, h};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NEWEST: &str = "https://api.github.com/repos/adrielfig/Cesvy/releases/latest";
const DOWNLOADS: &str = "https://github.com/adrielfig/Cesvy/releases/download";
/// The file of each release that is made for the same processor as this one.
const PROGRAM: &str = if cfg!(target_arch = "x86_64") {
    "Cesvy.exe"
} else if cfg!(target_arch = "x86") {
    "Cesvy-x86.exe"
} else {
    "Cesvy-arm64.exe"
};

/// Tells the new version to wait until the old one is closed.
pub const UPDATED: &str = "--updated";

/// Not right at the start, when Windows is busy and may still be offline.
pub const FIRST_LOOK_MS: u32 = 60 * 1000;
const LOOK_EVERY_MS: u32 = 24 * 60 * 60 * 1000;
/// How often to see if Cesvy is no longer in use, to open the new version.
const RESTART_EVERY_MS: u32 = 10 * 60 * 1000;

type Version = [u32; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    version: Version,
    /// The SHA-256 of the program.
    hash: String,
}

impl Release {
    fn name(&self) -> String {
        self.version.map(|number| number.to_string()).join(".")
    }
}

pub enum Answer {
    Newest(Result<Release>),
    Installed(io::Result<()>),
}

fn parse(version: &str) -> Option<Version> {
    let numbers: Option<Vec<_>> = version.split('.').map(|number| number.parse().ok()).collect();
    numbers?.try_into().ok()
}

/// The answer of GitHub is JSON, where each file of the release has its name before its hash.
fn read_release(json: &str) -> Option<Release> {
    let (_, version) = json.split_once(r#""tag_name":"v"#)?;
    let (_, file) = json.split_once(&format!(r#""name":"{PROGRAM}""#))?;
    let (_, hash) = file.split_once(r#""digest":"sha256:"#)?;
    let hash = hash.split_once('"')?.0.to_string();
    Some(Release { version: parse(version.split_once('"')?.0)?, hash })
}

fn client() -> Result<HttpClient> {
    let client = HttpClient::new()?;
    // GitHub refuses programs that do not say their name.
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(h!("Cesvy"))?;
    Ok(client)
}

fn find_newest() -> Result<Release> {
    let address = Uri::CreateUri(&HSTRING::from(NEWEST))?;
    let json = client()?.GetStringAsync(&address)?.join()?;
    read_release(&json.to_string_lossy()).ok_or_else(|| Error::from(ERROR_INVALID_DATA))
}

fn download(release: &Release) -> Result<Vec<u8>> {
    let address = format!("{DOWNLOADS}/v{}/{PROGRAM}", release.name());
    let address = Uri::CreateUri(&HSTRING::from(address))?;
    let buffer = client()?.GetBufferAsync(&address)?.join()?;
    let mut bytes = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn hash(bytes: &[u8]) -> Result<String> {
    let mut hash = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash).ok()? };
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Where the version before the update stays until it is closed. Not a name that someone would give
/// to a copy of their own, because it is deleted.
fn old_program() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_extension("before-update.exe"))
}

/// Windows does not write over a program that is running, but lets it change its name.
fn install(release: &Release) -> io::Result<()> {
    let bytes = download(release)?;
    if hash(&bytes)? != release.hash {
        return Err(ErrorKind::InvalidData.into());
    }
    let (program, old) = (std::env::current_exe()?, old_program()?);
    let new = program.with_extension("update.exe");
    files::write(&new, &bytes)?;
    rename(&program, &old)?;
    rename(&new, &program).inspect_err(|_| {
        let _ = rename(&old, &program);
    })
}

/// Says whether this is the first time that a new version opens.
pub fn remove_old(waits: bool) -> bool {
    let Ok(old) = old_program() else {
        return false;
    };
    for _ in 0..if waits { 100 } else { 0 } {
        if remove_file(&old).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    remove_file(old).is_ok()
}

impl App {
    pub fn is_outdated(&self) -> bool {
        self.newest.as_ref().map(|newest| newest.version) > parse(CURRENT)
    }

    /// Looks for a newer version, or installs the one that was found.
    pub fn press_update(&mut self) {
        if self.is_update_ready {
            self.open_new_version();
            return;
        }
        self.set_note(Some(self.texts().working.into()));
        self.waits_for_update = true;
        self.start_update(self.newest.clone().filter(|_| self.is_outdated()));
    }

    pub fn on_update_timer(&mut self) {
        // Opening again ends the pause and the queue, and asks for the password.
        let is_in_use = self.popup.open
            || self.is_working
            || self.paused
            || self.collecting
            || !self.queue.is_empty()
            || self.history.has_password();
        if self.config.auto_update && self.is_update_ready && !is_in_use {
            self.open_new_version();
        } else if self.config.auto_update && !self.is_update_ready {
            self.start_update(None);
        }
        let next = if self.is_update_ready { RESTART_EVERY_MS } else { LOOK_EVERY_MS };
        unsafe { SetTimer(Some(self.window), UPDATE_TIMER, next, None) };
    }

    /// Installs a version, or looks for the newest one, on a thread of its own.
    fn start_update(&mut self, release: Option<Release>) {
        if self.is_updating {
            return;
        }
        self.is_updating = true;
        let window = self.window.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let answer = match release {
                Some(release) => Answer::Installed(install(&release)),
                None => Answer::Newest(find_newest()),
            };
            *UPDATE_ANSWER.lock().unwrap() = Some(answer);
            let window = Some(HWND(window as *mut _));
            let _ = PostMessageW(window, WM_UPDATE, WPARAM(0), LPARAM(0));
            CoUninitialize();
        });
    }

    pub fn on_update_answer(&mut self, answer: Answer) {
        self.is_updating = false;
        let user_waits = std::mem::take(&mut self.waits_for_update);
        let t = self.texts();
        let text = match answer {
            Answer::Newest(Ok(newest)) => {
                let name = newest.name();
                self.newest = Some(newest);
                self.update_problem = None;
                if !self.is_outdated() {
                    t.up_to_date.into()
                } else if user_waits {
                    with(t.update_found, name)
                } else {
                    self.start_update(self.newest.clone());
                    return;
                }
            }
            Answer::Newest(Err(e)) => {
                let problem = with(t.update_failed, e);
                self.update_problem = Some(problem.clone());
                problem
            }
            Answer::Installed(Ok(())) => {
                self.is_update_ready = true;
                if user_waits {
                    self.open_new_version();
                } else {
                    self.on_update_timer();
                }
                return;
            }
            Answer::Installed(Err(e)) => {
                self.on_install_failed(&e);
                return;
            }
        };
        if user_waits && self.popup.settings.is_some() {
            self.set_note(Some(text));
        } else if user_waits {
            self.notify(&text);
        }
        self.repaint();
        if !self.popup.open {
            free_memory(); // going online takes a lot of it for a moment
        }
    }

    fn on_install_failed(&mut self, e: &io::Error) {
        let name = self.newest.as_ref().map(Release::name).unwrap_or_default();
        self.set_note(None);
        self.notify(&with(&with(self.texts().install_failed, name), self.reason(e)));
        self.repaint();
    }

    fn open_new_version(&mut self) {
        if self.is_working {
            self.set_note(Some(self.texts().working.into()));
            return;
        }
        let args = std::env::args_os().skip(1).filter(|arg| arg != UPDATED);
        let opened = std::env::current_exe().and_then(|program| {
            let result = std::process::Command::new(&program).args(args).arg(UPDATED).spawn();
            if result.is_err() {
                rename(old_program()?, program)?;
            }
            result
        });
        match opened {
            Ok(_) => {
                let window = Some(self.window);
                let _ = unsafe { PostMessageW(window, WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            Err(e) => {
                self.is_update_ready = false;
                self.on_install_failed(&e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_release_in_the_answer() {
        let json = format!(
            r#"{{"tag_name":"v1.10.0","name":"Cesvy 1.10.0","assets":[
            {{"name":"Other.exe","digest":"sha256:aa"}},
            {{"name":"{PROGRAM}","uploader":{{"login":"x"}},"digest":"sha256:0f1e"}}]}}"#
        );
        let release = Release { version: [1, 10, 0], hash: "0f1e".into() };
        assert_eq!(read_release(&json), Some(release));
        assert!(parse("1.10.0") > parse("1.9.9") && parse(CURRENT).is_some());
        for (from, to) in [("v1.10.0", "v1.10"), ("v1.10.0", "v1.x.0"), ("sha256:0f1e", "md5:0")] {
            assert_eq!(read_release(&json.replace(from, to)), None, "{to}");
        }
        assert_eq!(read_release(""), None);
    }

    #[test]
    fn hashes_like_everyone_else() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(hash(b"abc").unwrap(), abc);
    }
}
