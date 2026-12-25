//! Loads what the preview shows, on a thread of its own, because some files take a while.
//! It uses only what comes with Windows: its PDF reader, its thumbnails and its icons.

use crate::clipboard::{HTML, PNG, Part, RICH_TEXT, TEXT, from_utf16};
use crate::code::{self, Span};
use crate::history::Kind;
use crate::i18n::Language;
use crate::images::{self, Picture};
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Foundation::Size;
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
/// How much of a text file is read to count its lines and words, in bytes.
const MAX_COUNTED: u64 = 8 * 1024 * 1024;
const MAX_LINES_IN_FOLDER: usize = 200;
const PDF_DPI: f32 = 120.0;

pub struct Request {
    pub id: u64,
    pub language: &'static Language,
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
    pub details: Vec<Detail>,
    /// The file to play, when it is a sound.
    pub sound: Option<PathBuf>,
}

/// Something to know about the item, such as its size, with what it is called.
pub type Detail = (&'static str, String);

pub fn load(request: &Request) -> Preview {
    let t = request.language;
    let mut preview = Preview {
        id: request.id,
        body: Body::Missing,
        page: request.page,
        pages: 1,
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
    let size = size_text(parts.iter().map(|(_, bytes)| bytes.len() as u64).sum());
    let details = &mut preview.details;
    match request.kind {
        Kind::Text | Kind::Link => {
            let text = part(TEXT).map(|bytes| from_utf16(bytes)).unwrap_or_default();
            let mut kind = if request.kind == Kind::Link { t.link } else { t.tabs[1] }.to_string();
            for (name, short) in [(HTML, " + HTML"), (RICH_TEXT, " + RTF")] {
                if part(name).is_some() {
                    kind += short;
                }
            }
            details.extend([(t.kind, kind), (t.size, size)]);
            if request.kind == Kind::Link {
                details.push((t.site, site(&text).to_string()));
            } else {
                details.extend(text_details(&text, t));
            }
            preview.body = plain_text(text.chars().take(MAX_TEXT).collect());
        }
        Kind::Image => {
            details.extend([(t.kind, t.image.to_string()), (t.size, size)]);
            let picture = part(PNG).map(|png| {
                let image = images::open(png)?;
                let (width, height) = images::size(&image)?;
                details.push((t.dimensions, format!("{width} × {height}")));
                images::picture(&images::fit(&image, request.width, request.height)?)
            });
            preview.body = match picture {
                Some(Ok(picture)) => Body::Picture(picture),
                Some(Err(e)) => Body::Failed(e.to_string()),
                None => Body::Missing,
            };
        }
        Kind::Files if request.text.contains('\n') => {
            let found: Vec<_> = request.text.lines().flat_map(std::fs::metadata).collect();
            let (folders, files): (Vec<_>, Vec<_>) = found.iter().partition(|m| m.is_dir());
            if folders.is_empty() {
                details.push((t.size, size_text(files.iter().map(|m| m.len()).sum())));
            }
            details.extend(count_details(folders.len(), files.len(), t));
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

fn site(link: &str) -> &str {
    let rest = link.trim().split_once("://").map_or(link, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // What comes before an "@" is a name, which can look like another site.
    host.rsplit('@').next().unwrap_or_default()
}

fn text_details(text: &str, t: &Language) -> Vec<Detail> {
    let mut details = vec![
        (t.characters, text.chars().filter(|c| *c != '\r').count().to_string()),
        (t.lines, text.lines().count().to_string()),
    ];
    // Chinese and Japanese do not put spaces between words.
    if !text.contains(|c| ('\u{3040}'..='\u{9fff}').contains(&c)) {
        details.push((t.words, text.split_whitespace().count().to_string()));
    }
    details
}

fn count_details(folders: usize, files: usize, t: &Language) -> [Detail; 2] {
    [(t.folders, folders.to_string()), (t.tabs[3], files.to_string())]
}

fn plain_text(text: String) -> Body {
    Body::Text { text, spans: Vec::new(), fixed_width: false }
}

fn load_file(path: &Path, request: &Request, preview: &mut Preview) -> Result<()> {
    let t = request.language;
    let metadata = std::fs::metadata(path)?;
    let details = &mut preview.details;
    let name = path.file_name().unwrap_or(path.as_os_str());
    details.push((t.file_name, name.display().to_string()));
    details.extend(path.parent().map(|folder| (t.file_path, folder.display().to_string())));
    let dates = [
        (t.created, date_text(metadata.creation_time(), t.code)),
        (t.modified, date_text(metadata.last_write_time(), t.code)),
    ];
    if metadata.is_dir() {
        let (contents, folders, files) = folder_contents(path)?;
        details.extend(count_details(folders, files, t));
        details.extend(dates);
        preview.body = plain_text(contents);
        return Ok(());
    }

    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None)? };
    details.extend(text_property(&item, PKEY_ItemTypeText).map(|kind| (t.kind, kind)));
    details.push((t.size, size_text(metadata.len())));
    details.extend(dates);
    details.extend(properties(&item, t));

    let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if extension == "pdf" {
        let (picture, pages, size) = pdf_page(path, request)?;
        // The size of the page is for 96 dots per inch.
        let [width, height] = [size.Width, size.Height].map(|side| side / 96.0 * 2.54);
        details.push((t.pages, format!("{} / {pages}", request.page + 1)));
        details.push((t.dimensions, format!("{width:.1} × {height:.1} cm")));
        preview.body = Body::Picture(picture);
        preview.pages = pages;
        return Ok(());
    }
    if let Some(text) = read_text(path)? {
        if metadata.len() <= MAX_COUNTED {
            details.extend(text_details(&text, t));
        }
        let fixed_width = !code::is_markdown(&extension);
        let (text, spans) = code::highlight(text.chars().take(MAX_TEXT).collect(), &extension);
        preview.body = Body::Text { text, spans, fixed_width };
        return Ok(());
    }

    let is_sound = unsafe { item.GetInt32(&PKEY_PerceivedType) } == Ok(PERCEIVED_TYPE_AUDIO.0);
    preview.sound = is_sound.then(|| path.to_path_buf());
    // The icon of installers has no larger size, and Windows would put a frame around it.
    let icon_size = if extension == "msi" { 48 } else { 128 };
    preview.body = Body::Picture(thumbnail(&item, request, icon_size)?);
    Ok(())
}

fn text_property(item: &IShellItem2, key: PROPERTYKEY) -> Option<String> {
    unsafe {
        let text = item.GetString(&key).ok()?;
        let result = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        result.filter(|text| !text.trim().is_empty())
    }
}

/// What Windows knows about images, sounds, videos, documents and programs.
fn properties(item: &IShellItem2, t: &Language) -> Vec<Detail> {
    let number = |key: PROPERTYKEY| unsafe { item.GetUInt32(&key) }.ok().filter(|n| *n > 0);
    let mut details = Vec::new();
    if let Some(size) = text_property(item, PKEY_Image_Dimensions) {
        details.push((t.dimensions, size));
    }
    if let (Some(width), Some(height)) =
        (number(PKEY_Video_FrameWidth), number(PKEY_Video_FrameHeight))
    {
        details.push((t.dimensions, format!("{width} × {height}")));
    }
    if let Ok(length) = unsafe { item.GetUInt64(&PKEY_Media_Duration) } {
        details.push((t.length, length_text(length / 10_000_000)));
    }
    if let Some(rate) = number(PKEY_Video_FrameRate) {
        details.push((t.frame_rate, format!("{} fps", (rate as f32 / 10.0).round() / 100.0)));
    }
    if let Some(rate) = number(PKEY_Video_TotalBitrate).or(number(PKEY_Audio_EncodingBitrate)) {
        details.push((t.bit_rate, format!("{} kbps", rate / 1000)));
    }
    if let Some(pages) = number(PKEY_Document_PageCount) {
        details.push((t.pages, pages.to_string()));
    }
    if let Ok(time) = unsafe { item.GetFileTime(&PKEY_Photo_DateTaken) } {
        let time = (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64;
        details.push((t.taken, date_text(time, t.code)));
    }
    for (label, key) in [
        (t.camera, PKEY_Photo_CameraModel),
        (t.title, PKEY_Title),
        (t.artist, PKEY_Music_Artist),
        (t.album, PKEY_Music_AlbumTitle),
        (t.author, PKEY_Author),
        (t.description, PKEY_FileDescription),
        (t.company, PKEY_Company),
        (t.version, PKEY_FileVersion),
    ] {
        let value = text_property(item, key);
        // The author of a song is its artist again.
        let is_new = |value: &String| !details.iter().any(|(_, other)| other == value);
        if let Some(value) = value.filter(is_new) {
            details.push((label, value));
        }
    }
    details
}

/// The beginning of the list, and how many folders and files there are.
fn folder_contents(path: &Path) -> Result<(String, usize, usize)> {
    let mut names: Vec<_> = std::fs::read_dir(path)?
        .flatten()
        .map(|entry| (entry.path().is_file(), entry.file_name()))
        .collect();
    names.sort();
    let files = names.iter().filter(|(is_file, _)| *is_file).count();
    let lines = names.iter().take(MAX_LINES_IN_FOLDER).map(|(is_file, name)| {
        let symbol = if *is_file { "📄" } else { "📁" };
        format!("{symbol} {}", name.display())
    });
    Ok((lines.collect::<Vec<_>>().join("\n"), names.len() - files, files))
}

/// The file, up to a limit, if it is a text of any kind.
fn read_text(path: &Path) -> Result<Option<String>> {
    let mut bytes = Vec::new();
    let mut file = std::fs::File::open(path)?;
    file.by_ref().take(MAX_TEXT as u64).read_to_end(&mut bytes)?;
    let is_utf16 = bytes.starts_with(b"\xff\xfe");
    let is_control = |byte: &u8| *byte < 32 && !b"\t\r\n\x0c\x1b".contains(byte);
    if !is_utf16 && bytes.iter().any(is_control) {
        return Ok(None);
    }
    file.take(MAX_COUNTED).read_to_end(&mut bytes)?;
    if is_utf16 {
        return Ok(Some(from_utf16(&bytes[2..])));
    }
    // The end can cut a character in half.
    let text = String::from_utf8_lossy(&bytes);
    Ok(Some(text.trim_start_matches('\u{feff}').trim_end_matches('\u{fffd}').to_string()))
}

fn pdf_page(path: &Path, request: &Request) -> Result<(Picture, u32, Size)> {
    unsafe {
        let mode = FileAccessMode::Read.0 as u32;
        let file: IRandomAccessStream = CreateRandomAccessStreamOnFile(&HSTRING::from(path), mode)?;
        let document = PdfDocument::LoadFromStreamAsync(&file)?.join()?;
        let pages = document.PageCount()?;
        let page = document.GetPage(request.page.min(pages.saturating_sub(1)))?;
        let options = PdfPageRenderOptions::new()?;
        let size = page.Size()?;
        options.SetDestinationWidth((size.Width * PDF_DPI / 96.0) as u32)?;
        let image = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&image, &options)?.join()?;
        image.Seek(0)?;
        let stream: IStream = CreateStreamOverRandomAccessStream(&image)?;
        // Only the width has to fit, because the preview scrolls.
        let image = images::fit(&images::open_stream(&stream)?, request.width, u32::MAX)?;
        Ok((images::picture(&image)?, pages, size))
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

/// What the clock here showed, from the milliseconds since 1970.
pub fn local_time(id: u64) -> SYSTEMTIME {
    local(windows_time(id))
}

/// From the milliseconds since 1970 to the hundreds of nanoseconds since 1601 that Windows counts.
pub fn windows_time(id: u64) -> u64 {
    (id + 11_644_473_600_000) * 10_000
}

fn local(time: u64) -> SYSTEMTIME {
    let time = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&time, &mut utc);
        let _ = SystemTimeToTzSpecificLocalTime(None, &utc, &mut local);
    }
    local
}

/// A day and time, from what Windows counts.
pub fn date_text(time: u64, language: &str) -> String {
    let local = local(time);
    let (mut date, mut hour) = ([0; 64], [0; 64]);
    let language = HSTRING::from(language);
    unsafe {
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
        1_048_576..1_073_741_824 => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
        _ => format!("{:.1} GB", bytes as f64 / 1_073_741_824.0),
    }
}

fn length_text(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::language;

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
        let path = std::env::temp_dir().join(format!("cesvy-test-{}-{name}", std::process::id()));
        std::fs::write(&path, contents).unwrap();
        let preview = load(&Request {
            id: 1,
            language: language("en"),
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
    fn details_of_a_text_file() {
        let details = load_file("b.txt", b"one two\r\nthree").details;
        for detail in [("Characters", "13"), ("Lines", "2"), ("Words", "3"), ("Size", "14 B")] {
            assert!(details.contains(&(detail.0, detail.1.into())), "{details:?}");
        }
    }

    #[test]
    fn the_site_of_a_link_is_where_it_really_goes() {
        assert_eq!(site("https://example.com/a?b"), "example.com");
        assert_eq!(site("https://bank.com@example.com#c"), "example.com");
    }

    #[test]
    fn dates_follow_the_language() {
        let noon = 133_485_840_000_000_000; // January 1st, 2024
        assert!(date_text(noon, "pt-BR").contains("/2024 "));
        assert!(date_text(noon, "de").contains(".2024 "));
    }
}
