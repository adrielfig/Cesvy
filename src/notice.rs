//! A small message in the corner of the screen, which leaves by itself or with a click.
//!
//! The messages of the tray icon would not do: programs that replace the taskbar do not show them.

use crate::draw::{Canvas, rect};
use crate::popup::{SHADOW, screen_at};
use crate::theme::Theme;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("CesvyNotice");
const WIDTH: f32 = 360.0;
/// The message takes what it needs from the bottom, and the rest stays transparent.
const MAX_HEIGHT: f32 = 240.0;
const SHOWN_FOR_MS: u32 = 12_000;

pub fn show(text: &str, theme: &'static Theme, size: usize, language: &str) -> Result<()> {
    unsafe {
        if let Ok(old) = FindWindowW(CLASS, None) {
            let _ = DestroyWindow(old);
        }
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        // Does nothing from the second time on.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(notice_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        });

        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let (screen, scale) = screen_at(mouse, size);
        let pixels = |size: f32| (size * scale) as i32;
        let size = SIZE { cx: pixels(WIDTH + 2.0 * SHADOW), cy: pixels(MAX_HEIGHT + 2.0 * SHADOW) };
        let canvas = Canvas::new(size, scale, theme, language)?;
        let (paragraph, height) = canvas.paragraph(text, &[], false, 13.0, WIDTH - 36.0)?;
        let height = (height + 28.0).min(MAX_HEIGHT);
        let area = rect(SHADOW, SHADOW + MAX_HEIGHT - height, WIDTH, height);

        canvas.begin()?;
        canvas.shadow(area, SHADOW);
        canvas.fill(area, theme.radius, theme.background);
        canvas.outline(area, theme.radius, theme.border, 1.0);
        canvas.fill(rect(area.x + 8.0, area.y + 12.0, 3.0, height - 24.0), 1.5, theme.accent);
        canvas.put_paragraph(&paragraph, area.x + 22.0, area.y + 14.0);

        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let name = w!("Cesvy");
        let window = CreateWindowExW(
            style,
            CLASS,
            name,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        let place = POINT { x: screen.right - size.cx, y: screen.bottom - size.cy };
        canvas.end(window, place)?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        SetTimer(Some(window), 1, SHOWN_FOR_MS, None);
    }
    Ok(())
}

unsafe extern "system" fn notice_proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER | WM_LBUTTONUP => {
            let _ = unsafe { DestroyWindow(window) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, msg, wp, lp) },
    }
}
