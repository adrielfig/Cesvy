//! Pressing keys, and Windows+V for those who replaced Explorer with another program.
//!
//! Such a program can take Windows+V with a hook, before it becomes a shortcut, but it lets through
//! the keys that programs press. So Cesvy has a hook that sees V first and presses it again.
//! The hook also catches Windows+V while a shortcut is being chosen, in the case that Windows has it.

use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::{HANDLE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{GetCurrentThreadId, GetThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_RENEW: u32 = WM_APP;

/// Zero while there is no hook.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static TOOK_V: AtomicBool = AtomicBool::new(false);
/// What the hook presses when it takes V.
static PRESSED_INSTEAD: AtomicU16 = AtomicU16::new(VK_V.0);

/// No keyboard has this key, so Windows+V arrives with it even while V is not free.
pub const STAND_IN_FOR_V: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);

/// Now, even if the window was not told yet.
pub fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

/// When the key or the click that the window is handling happened.
pub fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// Presses (true) and releases (false) keys, in this order.
pub fn press(keys: &[(VIRTUAL_KEY, bool)]) {
    let extended = [VK_RMENU, VK_RCONTROL, VK_LWIN, VK_RWIN];
    let inputs: Vec<_> = keys
        .iter()
        .map(|(key, down)| {
            let mut flags = KEYBD_EVENT_FLAGS(0);
            if !down {
                flags |= KEYEVENTF_KEYUP;
            }
            if extended.contains(key) {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            let ki = KEYBDINPUT { wVk: *key, dwFlags: flags, ..Default::default() };
            INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
        })
        .collect();
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

pub fn hook_win_v(on: bool, pressed_instead: VIRTUAL_KEY) {
    PRESSED_INSTEAD.store(pressed_instead.0, Relaxed);
    let thread = HOOK_THREAD.load(Relaxed);
    if on && thread == 0 {
        // A thread of its own, because typing in every app waits for the hook.
        let handle = std::thread::spawn(run_hook);
        let id = unsafe { GetThreadId(HANDLE(handle.as_raw_handle())) };
        HOOK_THREAD.store(id, Relaxed);
    } else if !on
        && thread != 0
        && unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) }.is_ok()
    {
        HOOK_THREAD.store(0, Relaxed);
    }
}

fn run_hook() {
    unsafe {
        let add_hook = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0);
        let mut hook = add_hook();
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message == WM_RENEW {
                let old = std::mem::replace(&mut hook, add_hook());
                let _ = old.and_then(|old| UnhookWindowsHookEx(old));
            }
        }
        let _ = hook.and_then(|hook| UnhookWindowsHookEx(hook));
    }
}

unsafe extern "system" fn on_key(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let event = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
    let is_press = matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let is_real = !event.flags.contains(LLKHF_INJECTED);
    let has_win = is_down(VK_LWIN) || is_down(VK_RWIN);
    match VIRTUAL_KEY(event.vkCode as u16) {
        _ if code != HC_ACTION as i32 => {}
        // The newest hook sees the keys first, and the other program can have renewed its own.
        VK_LWIN | VK_RWIN if is_press && !has_win => unsafe {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_RENEW, WPARAM(0), LPARAM(0));
        },
        VK_V if is_real && !is_press && TOOK_V.swap(false, Relaxed) => return LRESULT(1),
        VK_V if is_real && is_press => {
            let is_alone = ![VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().any(is_down);
            if TOOK_V.load(Relaxed) {
                return LRESULT(1); // held down
            }
            if has_win && is_alone {
                TOOK_V.store(true, Relaxed);
                let key = VIRTUAL_KEY(PRESSED_INSTEAD.load(Relaxed));
                press(&[(key, true), (key, false)]);
                return LRESULT(1);
            }
        }
        _ => {}
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}
