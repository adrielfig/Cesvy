//! Draws the window. Direct2D draws with the processor into a bitmap, which costs far less memory
//! than using the graphics card, and Windows shows the bitmap with its transparent corners.

use crate::code::{Span, Token};
use crate::images::Picture;
use crate::theme::Theme;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::Vector2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    /// Smaller by this much on the left and right, and on the top and bottom.
    pub fn inset(&self, x: f32, y: f32) -> Rect {
        rect(self.x + x, self.y + y, self.w - 2.0 * x, self.h - 2.0 * y)
    }

    /// Cuts a piece from the top, and keeps the rest.
    pub fn take_top(&mut self, height: f32) -> Rect {
        let top = Rect { h: height, ..*self };
        self.y += height;
        self.h -= height;
        top
    }

    pub fn take_bottom(&mut self, height: f32) -> Rect {
        self.h -= height;
        rect(self.x, self.bottom(), self.w, height)
    }

    pub fn take_left(&mut self, width: f32) -> Rect {
        let left = Rect { w: width, ..*self };
        self.x += width;
        self.w -= width;
        left
    }

    pub fn take_right(&mut self, width: f32) -> Rect {
        self.w -= width;
        rect(self.right(), self.y, width, self.h)
    }

    fn to_d2d(self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() }
    }

    fn rounded(self, radius: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT { rect: self.to_d2d(), radiusX: radius, radiusY: radius }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
}

pub struct Canvas {
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    writer: IDWriteFactory,
    dc: HDC,
    bitmap: HBITMAP,
    size: SIZE,
    /// Tells Chinese, Japanese and Korean apart, which draw the same characters differently.
    language: HSTRING,
    pub theme: &'static Theme,
}

fn color(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| (rgb >> shift & 0xff) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: alpha }
}

const PIXELS: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
};

impl Canvas {
    /// `scale` is the number of pixels for each unit of the drawing.
    pub fn new(size: SIZE, scale: f32, theme: &'static Theme, language: &str) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: PIXELS,
                dpiX: 96.0 * scale,
                dpiY: 96.0 * scale,
                ..Default::default()
            })?;
            let brush = target.CreateSolidColorBrush(&color(0, 1.0), None)?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.cx,
                    biHeight: -size.cy, // the first row on top
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            let dc = CreateCompatibleDC(None);
            SelectObject(dc, bitmap.into());
            Ok(Canvas {
                target,
                brush,
                writer: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                dc,
                bitmap,
                size,
                language: HSTRING::from(language),
                theme,
            })
        }
    }

    pub fn begin(&self) -> Result<()> {
        unsafe {
            let area = RECT { left: 0, top: 0, right: self.size.cx, bottom: self.size.cy };
            self.target.BindDC(self.dc, &area)?;
            self.target.BeginDraw();
            self.target.Clear(Some(&color(0, 0.0)));
        }
        Ok(())
    }

    /// Shows what was drawn, with the window at this place on the screen.
    pub fn end(&self, window: HWND, place: POINT) -> Result<()> {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            self.target.EndDraw(None, None)?;
            let (source, black) = (POINT::default(), COLORREF(0));
            UpdateLayeredWindow(
                window,
                None,
                Some(&place),
                Some(&self.size),
                Some(self.dc),
                Some(&source),
                black,
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    fn brush(&self, rgb: u32, alpha: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(rgb, alpha)) };
        &self.brush
    }

    pub fn fill(&self, area: Rect, radius: f32, rgb: u32) {
        self.fill_faint(area, radius, rgb, 1.0);
    }

    pub fn fill_faint(&self, area: Rect, radius: f32, rgb: u32, alpha: f32) {
        // A large radius is a pill, and square themes keep square corners.
        let radius = radius.min(self.theme.radius).min(area.h / 2.0);
        unsafe {
            self.target.FillRoundedRectangle(&area.rounded(radius), self.brush(rgb, alpha));
        }
    }

    pub fn outline(&self, area: Rect, radius: f32, rgb: u32, width: f32) {
        let radius = radius.min(self.theme.radius).min(area.h / 2.0);
        let area = area.inset(width / 2.0, width / 2.0).rounded(radius);
        unsafe { self.target.DrawRoundedRectangle(&area, self.brush(rgb, 1.0), width, None) };
    }

    pub fn circle(&self, x: f32, y: f32, radius: f32, rgb: u32) {
        let ellipse = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius };
        unsafe { self.target.FillEllipse(&ellipse, self.brush(rgb, 1.0)) };
    }

    /// Rings around the window, fainter towards the outside.
    pub fn shadow(&self, window: Rect, size: f32) {
        for ring in 0..size as i32 {
            let grow = ring as f32 + 0.5;
            let alpha = 0.16 * (1.0 - grow / size).powi(2);
            let area = window.inset(-grow, -grow).rounded(self.theme.radius + grow);
            unsafe { self.target.DrawRoundedRectangle(&area, self.brush(0, alpha), 1.5, None) };
        }
    }

    pub fn clip(&self, area: Rect) {
        let mode = D2D1_ANTIALIAS_MODE_ALIASED;
        unsafe { self.target.PushAxisAlignedClip(&area.to_d2d(), mode) };
    }

    pub fn unclip(&self) {
        unsafe { self.target.PopAxisAlignedClip() };
    }

    fn format(&self, font: &str, size: f32, bold: bool) -> Result<IDWriteTextFormat> {
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        let font = HSTRING::from(font);
        unsafe {
            self.writer.CreateTextFormat(&font, None, weight, style, stretch, size, &self.language)
        }
    }

    fn line(&self, text: &str, font: &str, size: f32, bold: bool) -> Result<IDWriteTextLayout> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = self.format(font, size, bold)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            self.writer.CreateTextLayout(&text, &format, f32::MAX, 0.0)
        }
    }

    fn put(&self, layout: &IDWriteTextLayout, x: f32, y: f32, rgb: u32) {
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP;
        let at = Vector2 { x, y };
        unsafe { self.target.DrawTextLayout(at, layout, self.brush(rgb, 1.0), options) };
    }

    fn put_line(&self, line: Result<IDWriteTextLayout>, area: Rect, align: Align, rgb: u32) {
        let Ok(layout) = line else {
            return;
        };
        let size = measure(&layout);
        let x = match align {
            Align::Left => area.x,
            Align::Center => (area.x + (area.w - size.0) / 2.0).max(area.x),
        };
        unsafe {
            let _ = layout.SetMaxWidth(area.w.max(0.0));
            let _ = layout.SetMaxHeight(size.1);
            // What does not fit ends in "…".
            if size.0 > area.w
                && let Ok(sign) = self.writer.CreateEllipsisTrimmingSign(&layout)
            {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                };
                let _ = layout.SetTrimming(&trimming, &sign);
            }
        }
        self.put(&layout, x.round(), (area.y + (area.h - size.1) / 2.0).round(), rgb);
    }

    /// One line of text, in the middle of the height of the area.
    pub fn text(&self, text: &str, area: Rect, size: f32, bold: bool, align: Align, rgb: u32) {
        self.put_line(self.line(text, self.theme.font, size, bold), area, align, rgb);
    }

    pub fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        self.line(text, self.theme.font, size, bold).map_or(0.0, |line| measure(&line).0)
    }

    /// A symbol of the icon font of Windows.
    pub fn icon(&self, symbol: char, area: Rect, size: f32, rgb: u32) {
        let line = self.line(symbol.encode_utf8(&mut [0; 4]), "Segoe MDL2 Assets", size, false);
        self.put_line(line, area, Align::Center, rgb);
    }

    /// Several lines, wrapped to the width and with the colors of the code. Also says the height.
    pub fn paragraph(
        &self,
        text: &str,
        spans: &[Span],
        fixed_width: bool,
        size: f32,
        width: f32,
    ) -> Result<(IDWriteTextLayout, f32)> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let font = if fixed_width { "Consolas" } else { self.theme.font };
        unsafe {
            let format = self.format(font, size, false)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
            let layout = self.writer.CreateTextLayout(&text, &format, width, f32::MAX)?;
            let brush = |rgb| self.target.CreateSolidColorBrush(&color(rgb, 1.0), None);
            let muted = brush(self.theme.muted)?;
            let accent = brush(self.theme.accent)?;
            let string = brush(self.theme.string)?;
            let number = brush(self.theme.number)?;
            for span in spans {
                let range = DWRITE_TEXT_RANGE { startPosition: span.start, length: span.length };
                match span.token {
                    Token::Comment => layout.SetDrawingEffect(&muted, range)?,
                    Token::Keyword => layout.SetDrawingEffect(&accent, range)?,
                    Token::String => layout.SetDrawingEffect(&string, range)?,
                    Token::Number => layout.SetDrawingEffect(&number, range)?,
                    Token::Bold => layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range)?,
                    Token::Heading(level) => {
                        layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range)?;
                        layout.SetFontSize(24.0 - level as f32 * 2.0, range)?;
                        layout.SetDrawingEffect(&accent, range)?;
                    }
                    Token::Code => {
                        layout.SetFontFamilyName(w!("Consolas"), range)?;
                        layout.SetDrawingEffect(&string, range)?;
                    }
                }
            }
            let height = measure(&layout).1;
            Ok((layout, height))
        }
    }

    pub fn put_paragraph(&self, paragraph: &IDWriteTextLayout, x: f32, y: f32) {
        self.put(paragraph, x, y, self.theme.text);
    }

    pub fn load(&self, picture: &Picture) -> Result<ID2D1Bitmap> {
        let properties = D2D1_BITMAP_PROPERTIES { pixelFormat: PIXELS, dpiX: 96.0, dpiY: 96.0 };
        let size = D2D_SIZE_U { width: picture.width, height: picture.height };
        let pixels = Some(picture.pixels.as_ptr().cast());
        unsafe { self.target.CreateBitmap(size, pixels, picture.width * 4, &properties) }
    }

    pub fn picture(&self, picture: &ID2D1Bitmap, area: Rect) {
        let mode = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
        unsafe { self.target.DrawBitmap(picture, Some(&area.to_d2d()), 1.0, mode, None) };
    }

    /// Fills the area with the middle of the picture, with rounded corners.
    pub fn thumb(&self, picture: &ID2D1Bitmap, area: Rect, radius: f32) -> Result<()> {
        unsafe {
            let size = picture.GetSize();
            let scale = (area.w / size.width).max(area.h / size.height);
            let brush = self.target.CreateBitmapBrush(picture, None, None)?;
            brush.cast::<ID2D1Brush>()?.SetTransform(&windows_numerics::Matrix3x2 {
                m11: scale,
                m12: 0.0,
                m21: 0.0,
                m22: scale,
                m31: area.x + (area.w - size.width * scale) / 2.0,
                m32: area.y + (area.h - size.height * scale) / 2.0,
            });
            let radius = radius.min(self.theme.radius);
            self.target.FillRoundedRectangle(&area.rounded(radius), &brush);
        }
        Ok(())
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

fn measure(layout: &IDWriteTextLayout) -> (f32, f32) {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    let _ = unsafe { layout.GetMetrics(&mut metrics) };
    (metrics.widthIncludingTrailingWhitespace, metrics.height)
}
