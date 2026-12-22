use daub_core::canvas::Canvas;
use std::borrow::Cow;
use std::sync::{Mutex, OnceLock};

pub enum Content {
    Image(Canvas),
    Other,
    Unavailable,
}

fn board() -> &'static Mutex<Option<arboard::Clipboard>> {
    static CB: OnceLock<Mutex<Option<arboard::Clipboard>>> = OnceLock::new();
    CB.get_or_init(|| Mutex::new(arboard::Clipboard::new().ok()))
}

fn with<T>(f: impl FnOnce(&mut arboard::Clipboard) -> T) -> Option<T> {
    let mut g = board().lock().ok()?;
    if g.is_none() {
        *g = arboard::Clipboard::new().ok();
    }
    g.as_mut().map(f)
}

pub fn put(c: &Canvas) -> bool {
    with(|cb| cb.set_image(arboard::ImageData { width: c.width() as usize, height: c.height() as usize, bytes: Cow::Borrowed(c.bytes()) }).is_ok()).unwrap_or(false)
}

pub fn get() -> Content {
    let r = with(|cb| match cb.get_image() {
        Ok(img) if img.width > 0 && img.height > 0 && img.bytes.len() == img.width * img.height * 4 => {
            Content::Image(Canvas::from_rgba_bytes(img.width as i32, img.height as i32, &img.bytes))
        }
        Ok(_) => Content::Other,
        Err(arboard::Error::ContentNotAvailable) => match cb.get_text() {
            Ok(t) if !t.is_empty() => Content::Other,
            _ => Content::Unavailable,
        },
        Err(_) => Content::Unavailable,
    });
    r.unwrap_or(Content::Unavailable)
}
