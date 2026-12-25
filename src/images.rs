//! Converts between the image formats of the clipboard, and scales images to show them.

use crate::clipboard::MAX_BYTES;
use windows::Win32::Foundation::ERROR_FILE_TOO_LARGE;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Interface, Result};

/// Blue, green, red and alpha, with the colors already multiplied by the alpha.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn memory_stream(bytes: Option<&[u8]>) -> Result<IStream> {
    unsafe { SHCreateMemStream(bytes) }.ok_or_else(Error::from_thread)
}

pub fn size(image: &IWICBitmapSource) -> Result<(u32, u32)> {
    let (mut width, mut height) = (0, 0);
    unsafe { image.GetSize(&mut width, &mut height)? };
    Ok((width, height))
}

pub fn open(bytes: &[u8]) -> Result<IWICBitmapSource> {
    open_stream(&memory_stream(Some(bytes))?)
}

pub fn open_stream(stream: &IStream) -> Result<IWICBitmapSource> {
    unsafe {
        let options = WICDecodeMetadataCacheOnDemand;
        factory()?.CreateDecoderFromStream(stream, std::ptr::null(), options)?.GetFrame(0)?.cast()
    }
}

/// Scales the image down to fit, if it is larger.
pub fn fit(image: &IWICBitmapSource, max_width: u32, max_height: u32) -> Result<IWICBitmapSource> {
    let (width, height) = size(image)?;
    let scale = (max_width as f64 / width as f64).min(max_height as f64 / height as f64);
    if scale >= 1.0 {
        return Ok(image.clone());
    }
    let scaled = |side: u32| ((side as f64 * scale) as u32).max(1);
    unsafe {
        let scaler = factory()?.CreateBitmapScaler()?;
        let mode = WICBitmapInterpolationModeFant;
        scaler.Initialize(image, scaled(width), scaled(height), mode)?;
        scaler.cast()
    }
}

fn pixels(image: &IWICBitmapSource, format: &windows::core::GUID) -> Result<Picture> {
    let (width, height) = size(image)?;
    let bytes = width as u64 * height as u64 * 4;
    if bytes > MAX_BYTES as u64 {
        return Err(ERROR_FILE_TOO_LARGE.into());
    }
    let mut pixels = vec![0; bytes as usize];
    unsafe {
        let converted = factory()?.CreateFormatConverter()?;
        let (dither, palette) = (WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom);
        converted.Initialize(image, format, dither, None, 0.0, palette)?;
        converted.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
    }
    Ok(Picture { width, height, pixels })
}

pub fn picture(image: &IWICBitmapSource) -> Result<Picture> {
    pixels(image, &GUID_WICPixelFormat32bppPBGRA)
}

pub fn to_png(image: &IWICBitmapSource) -> Result<Vec<u8>> {
    unsafe {
        let stream = memory_stream(None)?;
        let encoder = factory()?.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or_else(Error::from_thread)?;
        frame.Initialize(options.as_ref())?;
        frame.WriteSource(image, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;

        let mut stat = STATSTG::default();
        stream.Stat(&mut stat, STATFLAG_NONAME)?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut png = vec![0; stat.cbSize as usize];
        stream.Read(png.as_mut_ptr().cast(), png.len() as u32, None).ok()?;
        Ok(png)
    }
}

/// Opens a CF_DIB, which is a BMP file without its first header.
pub fn open_dib(dib: &[u8]) -> Result<IWICBitmapSource> {
    let number = |at: usize| {
        dib.get(at..at + 4).map_or(0, |bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
    };
    let (header, bits, compression, colors) = (number(0), number(12) >> 16, number(16), number(32));
    let masks = if header == 40 && compression == 3 { 12 } else { 0 };
    let palette = if colors == 0 && bits <= 8 { 1 << bits } else { colors.min(256) };

    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend(b"BM");
    bmp.extend((14 + dib.len() as u32).to_le_bytes());
    bmp.extend([0; 4]);
    bmp.extend((14 + header + masks + palette * 4).to_le_bytes());
    bmp.extend(dib);
    open(&bmp)
}

/// Makes a CF_DIB, for the many programs that cannot paste PNG.
pub fn to_dib(image: &IWICBitmapSource) -> Result<Vec<u8>> {
    let Picture { width, height, pixels } = pixels(image, &GUID_WICPixelFormat32bppBGRA)?;
    let mut dib = Vec::with_capacity(40 + pixels.len());
    for number in [40, width, height, 32 << 16 | 1, 0, pixels.len() as u32, 0, 0, 0, 0] {
        dib.extend(number.to_le_bytes());
    }
    for row in pixels.chunks_exact(width as usize * 4).rev() {
        dib.extend(row);
    }
    Ok(dib)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    #[test]
    fn images_survive_becoming_png_and_back() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut dib = Vec::new();
        for number in [40u32, 3, 2, 32 << 16 | 1, 0, 24, 0, 0, 0, 0] {
            dib.extend(number.to_le_bytes());
        }
        for pixel in 0..6u8 {
            dib.extend([pixel * 40, 255 - pixel, 7, 255]);
        }
        let png = to_png(&open_dib(&dib).unwrap()).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let image = open(&png).unwrap();
        assert_eq!(size(&image).unwrap(), (3, 2));
        assert_eq!(to_dib(&image).unwrap(), dib);
        assert_eq!(size(&fit(&image, 1, 9).unwrap()).unwrap(), (1, 1));
    }
}
