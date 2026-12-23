use daub_core::canvas::Canvas;

pub const MARK: &str = "Daub picture";

pub enum Content {
    Image(Canvas),
    Other,
    Unavailable,
}

pub fn put(_c: &Canvas) -> bool {
    if let Some(w) = web_sys::window().filter(|w| w.is_secure_context()) {
        let _ = w.navigator().clipboard().write_text(MARK);
    }
    false
}

pub fn get() -> Content {
    Content::Unavailable
}
