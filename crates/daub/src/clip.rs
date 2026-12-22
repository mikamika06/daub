use daub_core::canvas::Canvas;
use std::borrow::Cow;

pub fn put(c: &Canvas) {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_image(arboard::ImageData { width: c.width() as usize, height: c.height() as usize, bytes: Cow::Borrowed(c.bytes()) });
    }
}

pub fn get() -> Option<Canvas> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let img = cb.get_image().ok()?;
    if img.width == 0 || img.height == 0 || img.bytes.len() != img.width * img.height * 4 {
        return None;
    }
    Some(Canvas::from_rgba_bytes(img.width as i32, img.height as i32, &img.bytes))
}
