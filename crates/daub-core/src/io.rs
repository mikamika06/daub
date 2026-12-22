use crate::canvas::{Canvas, clamp_size};
use image::{ImageFormat, RgbImage, RgbaImage};
use std::io::Cursor;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Bmp,
    Gif,
}

impl Format {
    pub fn from_path(p: &Path) -> Option<Format> {
        let ext = p.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "png" => Some(Format::Png),
            "jpg" | "jpeg" | "jpe" | "jfif" => Some(Format::Jpeg),
            "bmp" | "dib" => Some(Format::Bmp),
            "gif" => Some(Format::Gif),
            _ => None,
        }
    }
}

pub fn decode(bytes: &[u8]) -> Result<Canvas, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as i32, rgba.height() as i32);
    let (cw, ch) = clamp_size(w, h);
    if cw != w || ch != h {
        return Err(format!("image is {w}x{h}, larger than the {cw}x{ch} limit"));
    }
    Ok(Canvas::from_rgba_bytes(w, h, rgba.as_raw()))
}

pub fn load(path: &Path) -> Result<Canvas, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn rgb_image(cv: &Canvas) -> RgbImage {
    let mut v = Vec::with_capacity(cv.pixels().len() * 3);
    for p in cv.pixels() {
        v.extend_from_slice(&p[..3]);
    }
    RgbImage::from_raw(cv.width() as u32, cv.height() as u32, v).unwrap()
}

pub fn encode(cv: &Canvas, f: Format) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    match f {
        Format::Png => {
            rgb_image(cv).write_to(&mut out, ImageFormat::Png).map_err(|e| e.to_string())?;
        }
        Format::Bmp => {
            rgb_image(cv).write_to(&mut out, ImageFormat::Bmp).map_err(|e| e.to_string())?;
        }
        Format::Jpeg => {
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92);
            rgb_image(cv).write_with_encoder(enc).map_err(|e| e.to_string())?;
        }
        Format::Gif => {
            let rgba = RgbaImage::from_raw(cv.width() as u32, cv.height() as u32, cv.bytes().to_vec()).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut out, 10);
            let frame = image::Frame::new(rgba);
            enc.encode_frame(frame).map_err(|e| e.to_string())?;
        }
    }
    Ok(out.into_inner())
}

pub fn encode_png(cv: &Canvas) -> Vec<u8> {
    encode(cv, Format::Png).unwrap_or_default()
}

pub fn save(cv: &Canvas, path: &Path) -> Result<(), String> {
    let f = Format::from_path(path).ok_or_else(|| format!("{}: use a .png, .jpg, .bmp or .gif name", path.display()))?;
    let bytes = encode(cv, f)?;
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
