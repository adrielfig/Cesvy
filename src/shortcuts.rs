//! Keyboard shortcuts as text, such as "Ctrl+Alt+V".

use windows::Win32::UI::Input::KeyboardAndMouse::*;

const MODIFIERS: [(&str, HOT_KEY_MODIFIERS, &[VIRTUAL_KEY]); 4] = [
    ("Win", MOD_WIN, &[VK_LWIN, VK_RWIN]),
    ("Ctrl", MOD_CONTROL, &[VK_CONTROL]),
    ("Alt", MOD_ALT, &[VK_MENU]),
    ("Shift", MOD_SHIFT, &[VK_SHIFT]),
];

const NAMED_KEYS: [(&str, VIRTUAL_KEY); 8] = [
    ("Space", VK_SPACE),
    ("Insert", VK_INSERT),
    ("Home", VK_HOME),
    ("End", VK_END),
    ("PageUp", VK_PRIOR),
    ("PageDown", VK_NEXT),
    ("Pause", VK_PAUSE),
    ("PrintScreen", VK_SNAPSHOT),
];

fn key_name(key: u16) -> Option<String> {
    match key {
        0x30..=0x39 | 0x41..=0x5a => Some((key as u8 as char).to_string()),
        0x70..=0x87 => Some(format!("F{}", key - 0x6f)),
        _ => NAMED_KEYS.iter().find(|(_, k)| k.0 == key).map(|(name, _)| name.to_string()),
    }
}

/// The modifiers and the key, as Windows wants them.
pub fn parse(shortcut: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = HOT_KEY_MODIFIERS(0);
    let (before, key) = shortcut.rsplit_once('+').unwrap_or(("", shortcut));
    for name in before.split('+').filter(|name| !name.is_empty()) {
        modifiers |= MODIFIERS.iter().find(|(n, ..)| *n == name)?.1;
    }
    let key = (1..=0xfe).find(|k| key_name(*k).as_deref() == Some(key))?;
    let is_function_key = (VK_F1.0..=VK_F24.0).contains(&key);
    // Without this, a shortcut could take a letter away from every app.
    let is_safe = is_function_key || (modifiers.0 & !MOD_SHIFT.0) != 0;
    is_safe.then_some((modifiers, key as u32))
}

/// The shortcut being pressed, if it can be one.
pub fn pressed(key: u16) -> Option<String> {
    let is_held = |key: &VIRTUAL_KEY| unsafe { GetKeyState(key.0 as i32) } < 0;
    let mut shortcut = String::new();
    for (name, _, keys) in MODIFIERS {
        if keys.iter().any(is_held) {
            shortcut += name;
            shortcut += "+";
        }
    }
    shortcut += &key_name(key)?;
    parse(&shortcut).map(|_| shortcut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_shortcuts() {
        let control_alt = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0);
        assert_eq!(parse("Ctrl+Alt+V"), Some((control_alt, 0x56)));
        assert_eq!(parse("Win+PageUp"), Some((MOD_WIN, 0x21)));
        assert_eq!(parse("F24"), Some((HOT_KEY_MODIFIERS(0), 0x87)));
    }

    #[test]
    fn refuses_what_would_get_in_the_way() {
        for shortcut in ["", "V", "Shift+V", "Ctrl+", "Ctrl+Nothing", "Hyper+V"] {
            assert_eq!(parse(shortcut), None, "{shortcut}");
        }
    }
}
