//! Loads what the preview shows, on a thread of its own, because some files take a while.
//! It uses only what comes with Windows: its PDF reader, its thumbnails and its icons.

use crate::clipboard::{PNG, Part, TEXT, from_utf16};
use crate::code::{self, Span};
use crate::history::Kind;
use crate::images::{self, Picture};
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::FileAccessMode;
use windows::Storage::Streams::{IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Win32::Foundation::{FILETIME, PROPERTYKEY, SIZE, SYSTEMTIME};
use windows::Win32::Globalization::{
    DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
};
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Shell::Common::PERCEIVED_TYPE_AUDIO;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, Interface, PCWSTR, Result};

/// How much of a text is shown, in characters.
const MAX_TEXT: usize = 20_000;
const MAX_LINES_IN_FOLDER: usize = 200;
const PDF_DPI: f32 = 120.0;

pub struct Request {
    pub id: u64,
    pub kind: Kind,
    /// The paths of the files.
    pub text: String,
    /// Or why they could not be read.
    pub parts: std::result::Result<Vec<Part>, String>,
    /// From 0, for PDF files.
    pub page: u32,
    /// The size to show an image in, in pixels.
    pub width: u32,
    pub height: u32,
}

pub enum Body {
    Text {
        text: String,
        spans: Vec<Span>,
        fixed_width: bool,
    },
    Picture(Picture),
    /// Why there is no preview. Empty when Windows does not say, as for a damaged PDF file.
    Failed(String),
    Missing,
}

pub struct Preview {
    pub id: u64,
    pub body: Body,
    pub page: u32,
    pub pages: u32,
    pub file: Option<FileInfo>,
    /// Such as the length of a song or the number of pages.
    pub details: Vec<String>,
    /// The file to play, when it is a sound.
    pub sound: Option<PathBuf>,
}

pub struct FileInfo {
    pub path: PathBuf,
    /// As Windows counts time: see `date_text`.
    pub created: u64,
    pub modified: u64,
}

pub fn load(request: &Request) -> Preview {
    let mut preview = Preview {
        id: request.id,
        body: Body::Missing,
        page: request.page,
        pages: 1,
        file: None,
        details: Vec::new(),
        sound: None,
    };
    let parts = match &request.parts {
        Ok(parts) => parts,
        Err(reason) => {
            preview.body = Body::Failed(reason.clone());
            return preview;
        }
    };
    let part = |name| parts.iter().find(|(n, _)| n == name).map(|(_, bytes)| bytes);
    match request.kind {
        Kind::Text | Kind::Link => {
            if let Some(bytes) = part(TEXT) {
                preview.body = plain_text(from_utf16(bytes).chars().take(MAX_TEXT).collect());
            }
        }
        Kind::Image => {
            let picture = part(PNG).map(|png| {
                let image = images::open(png)?;
                images::picture(&images::fit(&image, request.width, request.height)?)
            });
            preview.body = match picture {
                Some(Ok(picture)) => Body::Picture(picture),
                Some(Err(e)) => Body::Failed(e.to_string()),
                None => Body::Missing,
            };
        }
        Kind::Files if request.text.contains('\n') => {
            preview.body = plain_text(request.text.clone());
        }
        Kind::Files => {
            let path = Path::new(&request.text);
            if let Err(e) = load_file(path, request, &mut preview)
                && !matches!(path.try_exists(), Ok(false))
            {
                let is_known = !e.message().is_empty();
                preview.body = Body::Failed(if is_known { e.to_string() } else { String::new() });
            }
        }
    }
    preview
}

fn plain_text(text: String) -> Body {
    Body::Text { text, spans: Vec::new(), fixed_width: false }
}

fn load_file(path: &Path, request: &Request, preview: &mut Preview) -> Result<()> {
    let metadata = std::fs::metadata(path)?;
    preview.file = Some(FileInfo {
        path: path.to_path_buf(),
        created: metadata.creation_time(),
        modified: metadata.last_write_time(),
    });
    if metadata.is_dir() {
        preview.body = plain_text(folder_contents(path)?);
        return Ok(());
    }
    preview.details.push(size_text(metadata.len()));

    let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if extension == "pdf" {
        let (picture, pages) = pdf_page(path, request)?;
        preview.body = Body::Picture(picture);
        preview.pages = pages;
        preview.details.push(format!("{} / {pages}", request.page + 1));
        return Ok(());
    }
    if let Some(text) = read_text(path)? {
        let fixed_width = !code::is_markdown(&extension);
        let (text, spans) = code::highlight(text, &extension);
        preview.body = Body::Text { text, spans, fixed_width };
        return Ok(());
    }

    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None)? };
    let property = |key: PROPERTYKEY| unsafe {
        let text = item.GetString(&key).ok()?;
        let result = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        result
    };
    preview.details.extend(property(PKEY_Music_Artist));
    preview.details.extend(property(PKEY_Title));
    preview.details.extend(property(PKEY_Image_Dimensions));
    if let Ok(length) = unsafe { item.GetUInt64(&PKEY_Media_Duration) } {
        let seconds = length / 10_000_000;
        preview.details.push(format!("{}:{:02}", seconds / 60, seconds % 60));
    }
    let is_sound = unsafe { item.GetInt32(&PKEY_PerceivedType) } == Ok(PERCEIVED_TYPE_AUDIO.0);
    preview.sound = is_sound.then(|| path.to_path_buf());
    // The icon of installers has no larger size, and Windows would put a frame around it.
    let icon_size = if extension == "msi" { 48 } else { 128 };
    preview.body = Body::Picture(thumbnail(&item, request, icon_size)?);
    Ok(())
}

fn folder_contents(path: &Path) -> Result<String> {
    let mut names: Vec<_> = std::fs::read_dir(path)?
        .flatten()
        .take(MAX_LINES_IN_FOLDER)
        .map(|entry| {
            let is_file = entry.path().is_file();
            let symbol = if is_file { "📄" } else { "📁" };
            (is_file, format!("{symbol} {}", entry.file_name().display()))
        })
        .collect();
    names.sort();
    Ok(names.into_iter().map(|(_, name)| name).collect::<Vec<_>>().join("\n"))
}

/// The beginning of the file, if it is a text of any kind.
fn read_text(path: &Path) -> Result<Option<String>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(MAX_TEXT as u64).read_to_end(&mut bytes)?;
    if let Some(utf16) = bytes.strip_prefix(b"\xff\xfe") {
        return Ok(Some(from_utf16(utf16)));
    }
    let is_control = |byte: &u8| *byte < 32 && !b"\t\r\n\x0c\x1b".contains(byte);
    if bytes.iter().any(is_control) {
        return Ok(None);
    }
    // The end can cut a character in half.
    let text = String::from_utf8_lossy(&bytes);
    Ok(Some(text.trim_start_matches('\u{feff}').trim_end_matches('\u{fffd}').to_string()))
}

fn pdf_page(path: &Path, request: &Request) -> Result<(Picture, u32)> {
    unsafe {
        let mode = FileAccessMode::Read.0 as u32;
        let file: IRandomAccessStream = CreateRandomAccessStreamOnFile(&HSTRING::from(path), mode)?;
        let document = PdfDocument::LoadFromStreamAsync(&file)?.join()?;
        let pages = document.PageCount()?;
        let page = document.GetPage(request.page.min(pages.saturating_sub(1)))?;
        let options = PdfPageRenderOptions::new()?;
        // The size of the page is for 96 dots per inch.
        options.SetDestinationWidth((page.Size()?.Width * PDF_DPI / 96.0) as u32)?;
        let image = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&image, &options)?.join()?;
        image.Seek(0)?;
        let stream: IStream = CreateStreamOverRandomAccessStream(&image)?;
        // Only the width has to fit, because the preview scrolls.
        let image = images::fit(&images::open_stream(&stream)?, request.width, u32::MAX)?;
        Ok((images::picture(&image)?, pages))
    }
}

/// A frame of a video, the cover of a song, the image itself or, for everything else, the icon.
fn thumbnail(item: &IShellItem2, request: &Request, icon_size: i32) -> Result<Picture> {
    let images: IShellItemImageFactory = item.cast()?;
    let size = SIZE { cx: request.width as i32, cy: request.height as i32 };
    let icon = SIZE { cx: icon_size, cy: icon_size };
    unsafe {
        let bitmap = images
            .GetImage(size, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK)
            .or_else(|_| images.GetImage(icon, SIIGBF_ICONONLY))?;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let read = |alpha| {
            let image = factory.CreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), alpha)?;
            images::picture(&images::fit(&image.cast()?, request.width, request.height)?)
        };
        let mut picture = read(WICBitmapUsePremultipliedAlpha);
        // Some thumbnails leave the alpha empty.
        if picture.as_ref().is_ok_and(|p| p.pixels.iter().skip(3).step_by(4).all(|a| *a == 0)) {
            picture = read(WICBitmapIgnoreAlpha);
        }
        let _ = DeleteObject(bitmap.into());
        picture
    }
}

/// A day and time, from the hundreds of nanoseconds since 1601 that Windows counts.
pub fn date_text(time: u64, language: &str) -> String {
    let time = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let (mut date, mut hour) = ([0; 64], [0; 64]);
    let language = HSTRING::from(language);
    unsafe {
        let _ = FileTimeToSystemTime(&time, &mut utc);
        let _ = SystemTimeToTzSpecificLocalTime(None, &utc, &mut local);
        let (local, none) = (Some(&local as *const _), PCWSTR::null());
        GetDateFormatEx(&language, DATE_SHORTDATE, local, none, Some(&mut date), none);
        GetTimeFormatEx(&language, TIME_NOSECONDS, local, none, Some(&mut hour));
    }
    let text = |buffer: &[u16]| String::from_utf16_lossy(buffer).trim_end_matches('\0').to_string();
    format!("{} {}", text(&date), text(&hour))
}

pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.0} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One empty page of 300 by 600 points.
    fn pdf() -> String {
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>",
            "<</Type/Pages/Kids[3 0 R]/Count 1>>",
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 600]>>",
        ];
        let mut pdf = "%PDF-1.4\n".to_string();
        let mut index = "xref\n0 4\n0000000000 65535 f \n".to_string();
        for (i, object) in objects.iter().enumerate() {
            index += &format!("{:010} 00000 n \n", pdf.len());
            pdf += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
        }
        let start = pdf.len();
        pdf + &index + &format!("trailer\n<</Size 4/Root 1 0 R>>\nstartxref\n{start}\n%%EOF")
    }

    fn load_file(name: &str, contents: &[u8]) -> Preview {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let path = std::env::temp_dir().join(format!("ferpas-test-{}-{name}", std::process::id()));
        std::fs::write(&path, contents).unwrap();
        let preview = load(&Request {
            id: 1,
            kind: Kind::Files,
            text: path.display().to_string(),
            parts: Ok(Vec::new()),
            page: 0,
            width: 200,
            height: 200,
        });
        std::fs::remove_file(path).unwrap();
        preview
    }

    #[test]
    fn a_pdf_becomes_a_picture_as_wide_as_the_preview() {
        let preview = load_file("a.pdf", pdf().as_bytes());
        let Body::Picture(picture) = preview.body else {
            panic!("no picture");
        };
        assert_eq!((picture.width, picture.height, preview.pages), (200, 400, 1));
    }

    #[test]
    fn text_files_are_read_and_others_get_an_icon() {
        let text = |name, contents| match load_file(name, contents).body {
            Body::Text { text, .. } => Some(text),
            Body::Picture(_) => None,
            _ => panic!("{name} has no preview"),
        };
        assert_eq!(text("a.rs", "let é = 1;".as_bytes()).as_deref(), Some("let é = 1;"));
        assert_eq!(text("a.txt", b"\xff\xfeo\0i\0").as_deref(), Some("oi"));
        assert_eq!(text("a.xyz", &[0, 1, 2, 3]), None);
    }

    #[test]
    fn dates_follow_the_language() {
        let noon = 133_485_840_000_000_000; // January 1st, 2024
        assert!(date_text(noon, "pt-BR").contains("/2024 "));
        assert!(date_text(noon, "de").contains(".2024 "));
    }
}
