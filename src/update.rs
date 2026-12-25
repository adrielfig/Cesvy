//! Asks GitHub for the newest version. Cesvy only goes online for this, when the user presses the
//! button.

use crate::i18n::with;
use crate::{App, NEWEST_VERSION, WM_UPDATE};
use windows::Foundation::Uri;
use windows::Web::Http::HttpClient;
use windows::Win32::Foundation::{ERROR_INVALID_DATA, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};
use windows::core::{Error, HSTRING, PCWSTR, Result, h, w};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NEWEST: &HSTRING = h!("https://api.github.com/repos/adrielfig/Cesvy/releases/latest");
const DOWNLOADS: PCWSTR = w!("https://github.com/adrielfig/Cesvy/releases/latest");

pub type Version = [u32; 3];

fn parse(version: &str) -> Option<Version> {
    let numbers: Option<Vec<_>> = version.split('.').map(|number| number.parse().ok()).collect();
    numbers?.try_into().ok()
}

/// The answer of GitHub is JSON, and only the name of the version matters.
fn version_in(release: &str) -> Option<Version> {
    let (_, name) = release.split_once(r#""tag_name":"v"#)?;
    parse(name.split_once('"')?.0)
}

fn ask_newest() -> Result<Version> {
    let client = HttpClient::new()?;
    // GitHub refuses programs that do not say their name.
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(h!("Cesvy"))?;
    let release = client.GetStringAsync(&Uri::CreateUri(NEWEST)?)?.join()?;
    version_in(&release.to_string_lossy()).ok_or_else(|| Error::from(ERROR_INVALID_DATA))
}

impl App {
    pub fn is_outdated(&self) -> bool {
        self.newest_version > parse(CURRENT)
    }

    /// Looks for a newer version, or opens the page to download the one that was found.
    pub fn update(&mut self) {
        if self.is_outdated() {
            self.close_popup();
            let open = w!("open");
            let result = unsafe { ShellExecuteW(None, open, DOWNLOADS, None, None, SW_SHOWNORMAL) };
            // Up to 32 it is an error.
            if result.0 as usize <= 32 {
                self.notify(&with(self.texts().update_failed, Error::from_thread()));
            }
            return;
        }
        self.set_note(Some(self.texts().working.into()));
        let window = self.window.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            *NEWEST_VERSION.lock().unwrap() = Some(ask_newest());
            let window = Some(HWND(window as *mut _));
            let _ = PostMessageW(window, WM_UPDATE, WPARAM(0), LPARAM(0));
            CoUninitialize();
        });
    }

    pub fn on_newest_version(&mut self, newest: Result<Version>) {
        let t = self.texts();
        let text = match newest {
            Err(e) => with(t.update_failed, e),
            Ok(newest) => {
                self.newest_version = Some(newest);
                if self.is_outdated() {
                    with(t.update_found, newest.map(|number| number.to_string()).join("."))
                } else {
                    t.up_to_date.into()
                }
            }
        };
        if self.popup.settings.is_some() {
            self.set_note(Some(text));
            self.repaint();
        } else {
            self.notify(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_version_in_the_answer() {
        let answer = r#"{"id":1,"tag_name":"v1.10.0","name":"Cesvy 1.10.0"}"#;
        assert_eq!(version_in(answer), Some([1, 10, 0]));
        assert!(version_in(answer) > parse("1.9.9"));
        for wrong in ["", r#""tag_name":"v1.2""#, r#""tag_name":"v1.2.x""#, r#""tag_name":"v1.2.3"#]
        {
            assert_eq!(version_in(wrong), None, "{wrong}");
        }
        assert!(parse(CURRENT).is_some());
    }
}
