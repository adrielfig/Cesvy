//! Keeps passwords and sign-in codes out of the history. They can still be pasted with Ctrl+V.
//! On purpose, there is no setting for this.

/// Where a copy came from.
#[derive(Default)]
pub struct Source {
    pub app: String,
    /// The app in front at that moment. Some copy with the help of another program.
    pub front: String,
    pub window_title: String,
    /// The page or extension, which browsers based on Chromium tell.
    pub url: Option<String>,
    /// The app itself asked clipboard managers not to keep it.
    pub marked_private: bool,
}

/// Parts of the names of password managers and authenticators, as they appear in the name of the
/// program, in the title of the window or in the address of the site.
const VAULTS: &[&str] = &[
    "1password",
    "2fas",
    "authenticator",
    "authme",
    "authy",
    "bitwarden",
    "buttercup",
    "credentialui",
    "dashlane",
    "enpass",
    "ente auth",
    "ente_auth",
    "enteauth",
    "keepass",
    "keeperpassword",
    "keeper password",
    "keepersecurity",
    "keeweb",
    "keyguard",
    "lastpass",
    "logmeonce",
    "nordpass",
    "padloc",
    "passky",
    "password depot",
    "passbolt",
    "password manager",
    "passwords.google",
    "password safe",
    "passwordsafe",
    "passwork",
    "pass.proton.me",
    "proton pass",
    "protonpass",
    "psono",
    "pwsafe",
    "remembear",
    "roboform",
    "safeincloud",
    "sticky password",
    "stpass",
    "vaultwarden",
    "winauth",
    "yubico",
    "zoho vault",
];

const BROWSERS: [&str; 14] = [
    "arc",
    "brave",
    "browser",
    "chrome",
    "chromium",
    "firefox",
    "floorp",
    "librewolf",
    "msedge",
    "opera",
    "thorium",
    "vivaldi",
    "waterfox",
    "zen",
];

const BROWSER_PAGES: [&str; 5] = ["brave", "chrome", "edge", "opera", "vivaldi"];

/// The whole window of Vivaldi counts as an extension, from the address bar to the settings, which
/// show the saved passwords.
const VIVALDI_WINDOW: &str = "chrome-extension://mpognobbkildjkofajifpdfhcoklimli/";

/// Whether this names a password manager or an authenticator.
pub fn is_vault(name: &str) -> bool {
    let name = name.to_lowercase();
    VAULTS.iter().any(|vault| name.contains(vault))
}

pub fn is_ignored(source: &Source, ignored: &[String]) -> bool {
    let is_from = |name: &String| {
        [&source.app, &source.front].into_iter().any(|app| app.eq_ignore_ascii_case(name))
    };
    ignored.iter().any(is_from)
}

pub fn is_private(source: &Source, text: &str) -> bool {
    if source.marked_private
        || [&source.app, &source.front, &source.window_title].into_iter().any(|name| is_vault(name))
    {
        return true;
    }
    match &source.url {
        Some(url) if url.starts_with(VIVALDI_WINDOW) => !text.is_empty() && !is_link(text),
        Some(url) => {
            let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
            // Extensions can be password managers, and nothing tells which ones are. The pages of
            // the browser itself include the passwords it saves.
            scheme.ends_with("extension")
                || BROWSER_PAGES.contains(&scheme)
                || is_vault(rest.split('/').next().unwrap_or(rest))
        }
        None => {
            let app = source.app.to_lowercase();
            BROWSERS.contains(&app.as_str()) && looks_like_secret(text)
        }
    }
}

pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    ["http://", "https://"].iter().any(|start| text.starts_with(start))
        && !text.contains(char::is_whitespace)
}

/// For browsers that do not tell the page, such as Firefox: a sign-in code, or one word that mixes
/// letters, numbers and symbols like a generated password.
fn looks_like_secret(text: &str) -> bool {
    let text = text.trim();
    let digits = text.replace(' ', "");
    if (6..=8).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if !(8..=128).contains(&text.len()) || text.contains(char::is_whitespace) {
        return false;
    }
    let kinds = [
        text.contains(char::is_lowercase),
        text.contains(char::is_uppercase),
        text.contains(|c: char| c.is_ascii_digit()),
        text.contains(|c: char| c.is_ascii_punctuation()),
    ];
    !text.contains("://") && kinds.into_iter().filter(|kind| *kind).count() >= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(app: &str, title: &str, url: Option<&str>, text: &str) -> bool {
        let source = Source {
            app: app.into(),
            front: String::new(),
            window_title: title.into(),
            url: url.map(String::from),
            marked_private: false,
        };
        is_private(&source, text)
    }

    #[test]
    fn copies_from_password_managers_are_private() {
        for app in [
            "1Password",
            "Bitwarden",
            "KeePassXC",
            "KeePass",
            "Authy Desktop",
            "WinAuth",
            "Dashlane",
            "LastPass",
            "NordPass",
            "Proton Pass",
            "keeperpasswordmanager",
            "Enpass",
            "RoboForm",
            "Yubico Authenticator",
        ] {
            assert!(from(app, "", None, "plain words"), "{app}");
        }
        assert!(from("chrome", "Bitwarden Web Vault - Google Chrome", None, "hi"));
        assert!(from("chrome", "", Some("https://vault.bitwarden.com/#/vault"), "hi"));
        assert!(from("chrome", "", Some("https://my.1password.com/app"), "hi"));
        assert!(from("chrome", "", Some("chrome://password-manager/passwords"), "hi"));
        assert!(from("msedge", "", Some("edge://wallet/passwords"), "hi"));
        for scheme in ["chrome-extension", "extension", "moz-extension"] {
            assert!(from("chrome", "", Some(&format!("{scheme}://nngceckbap/popup.html")), "hi"));
        }
    }

    #[test]
    fn only_addresses_are_kept_from_the_window_of_vivaldi() {
        let window = "chrome-extension://mpognobbkildjkofajifpdfhcoklimli/window.html";
        assert!(!from("vivaldi", "News - Vivaldi", Some(window), "https://example.com/A1?b=c"));
        for text in ["Tr0ub4dor&3", "plain", "https://example.com/ plain"] {
            assert!(from("vivaldi", "Settings - Vivaldi", Some(window), text), "{text}");
        }
        assert!(from("vivaldi", "Bitwarden - Vivaldi", Some(window), "https://example.com/"));
    }

    #[test]
    fn copies_marked_private_are_private() {
        assert!(is_private(&Source { marked_private: true, ..Source::default() }, "hi"));
    }

    #[test]
    fn ignored_programs_count_as_owner_or_in_front() {
        let ignored = ["Bank".to_string()];
        let source = |app: &str, front: &str| Source {
            app: app.into(),
            front: front.into(),
            ..Source::default()
        };
        assert!(is_ignored(&source("bank", ""), &ignored));
        assert!(is_ignored(&source("msedgewebview2", "Bank"), &ignored));
        assert!(!is_ignored(&source("Bankside", "notepad"), &ignored));
    }

    #[test]
    fn ordinary_copies_are_kept() {
        assert!(!from("notepad", "notes.txt", None, "Tr0ub4dor&3"));
        assert!(!from("chrome", "News", Some("https://example.com/authenticator"), "Tr0ub4dor&3"));
        assert!(!from("Beekeeper Studio", "query", None, "select 1"));
        assert!(!from("firefox", "News", None, "a normal sentence, with 3 Words"));
        assert!(!from("firefox", "News", None, "https://example.com/A1?b=c"));
    }

    #[test]
    fn browsers_that_hide_the_page_do_not_leak_secrets() {
        for text in ["482913", "482 913", "x7!Kq9_vLp2", "Tr0ub4dor&3"] {
            assert!(from("firefox", "News", None, text), "{text}");
        }
    }
}
