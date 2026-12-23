use std::path::{Path, PathBuf};

const KEEP: usize = 4;

fn store() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/Daub"));
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Daub"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|c| c.join("daub"));
    #[cfg(not(any(unix, windows)))]
    let base: Option<PathBuf> = None;
    base.map(|b| b.join("recent.txt"))
}

fn parse(s: &str) -> Vec<PathBuf> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).take(KEEP).collect()
}

pub fn load() -> Vec<PathBuf> {
    store().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| parse(&s)).unwrap_or_default()
}

fn push(list: &mut Vec<PathBuf>, p: PathBuf) {
    list.retain(|q| q != &p);
    list.insert(0, p);
    list.truncate(KEEP);
}

fn write(list: &[PathBuf]) {
    if let Some(f) = store() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let body: String = list.iter().map(|q| format!("{}\n", q.display())).collect();
        let _ = std::fs::write(f, body);
    }
}

pub fn remember(list: &mut Vec<PathBuf>, p: &Path) {
    push(list, std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()));
    write(list);
}

pub fn forget(list: &mut Vec<PathBuf>, p: &Path) {
    let before = list.len();
    list.retain(|q| q != p);
    if list.len() != before {
        write(list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_duplicates_and_at_most_four() {
        let mut l = Vec::new();
        for n in ["a.png", "b.png", "c.png", "b.png", "d.png", "e.png"] {
            push(&mut l, PathBuf::from(n));
        }
        assert_eq!(l, ["e.png", "d.png", "b.png", "c.png"].map(PathBuf::from));
        assert_eq!(parse("x.png\n\n  y.png  \nz.png\nw.png\nv.png\n"), ["x.png", "y.png", "z.png", "w.png"].map(PathBuf::from));
    }
}
