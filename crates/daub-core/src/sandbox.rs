use crate::actions::Action;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Root {
    dir: PathBuf,
}

pub fn home_dir() -> Option<PathBuf> {
    let order = if cfg!(windows) { ["USERPROFILE", "HOME"] } else { ["HOME", "USERPROFILE"] };
    order.iter().filter_map(|k| std::env::var_os(k)).find(|h| !h.is_empty()).map(PathBuf::from)
}

pub fn default_agent_dir() -> PathBuf {
    match home_dir() {
        Some(h) => h.join("Pictures").join("Daub"),
        None => std::env::temp_dir().join("Daub"),
    }
}

pub fn expand_home(p: &str) -> PathBuf {
    if p == "~" {
        return home_dir().unwrap_or_else(|| PathBuf::from(p));
    }
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        if let Some(h) = home_dir() {
            return h.join(rest);
        }
    }
    PathBuf::from(p)
}

impl Root {
    pub fn new(dir: impl AsRef<Path>) -> Root {
        let d = expand_home(&dir.as_ref().to_string_lossy());
        let dir = if d.is_absolute() { d } else { std::env::current_dir().map(|c| c.join(&d)).unwrap_or(d) };
        Root { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn real_dir(&self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("cannot create the picture folder {}: {e}", self.dir.display()))?;
        self.dir.canonicalize().map_err(|e| format!("cannot use the picture folder {}: {e}", self.dir.display()))
    }

    fn outside(&self, p: &str) -> String {
        format!("{p} is outside the folder Daub may use for agents ({}). Use a path inside it, or start Daub with --root DIR to choose another folder.", self.dir.display())
    }

    fn joined(&self, p: &str, real: &Path) -> Result<PathBuf, String> {
        let p = p.trim();
        if p.is_empty() {
            return Err("the path is empty".into());
        }
        let raw = expand_home(p);
        if raw.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(format!("{p}: paths with .. are not allowed"));
        }
        Ok(if raw.is_absolute() { raw } else { real.join(raw) })
    }

    pub fn open_path(&self, p: &str) -> Result<PathBuf, String> {
        let real = self.real_dir()?;
        let full = self.joined(p, &real)?;
        let resolved = full.canonicalize().map_err(|e| format!("{}: {e}", full.display()))?;
        if !resolved.starts_with(&real) {
            return Err(self.outside(p));
        }
        if !resolved.is_file() {
            return Err(format!("{} is not a file", full.display()));
        }
        Ok(resolved)
    }

    pub fn save_path(&self, p: &str) -> Result<PathBuf, String> {
        let real = self.real_dir()?;
        let full = self.joined(p, &real)?;
        let name = match full.components().next_back() {
            Some(Component::Normal(n)) => n.to_os_string(),
            _ => return Err(format!("{p}: the path needs a file name")),
        };
        let parent = full.parent().ok_or_else(|| format!("{p}: the path needs a folder"))?;
        let real_parent = parent.canonicalize().map_err(|e| format!("folder {}: {e}", parent.display()))?;
        if !real_parent.starts_with(&real) {
            return Err(self.outside(p));
        }
        let target = real_parent.join(&name);
        match std::fs::symlink_metadata(&target) {
            Ok(m) if m.file_type().is_symlink() => {
                let to = target.canonicalize().map_err(|_| self.outside(p))?;
                if !to.starts_with(&real) {
                    return Err(self.outside(p));
                }
                if to.is_dir() {
                    return Err(format!("{} is a folder", full.display()));
                }
                Ok(to)
            }
            Ok(m) if m.is_dir() => Err(format!("{} is a folder", full.display())),
            _ => Ok(target),
        }
    }

    pub fn confine(&self, a: Action) -> Result<Action, String> {
        Ok(match a {
            Action::Save { path } => Action::Save { path: self.save_path(&path)?.to_string_lossy().into_owned() },
            Action::Open { path } => Action::Open { path: self.open_path(&path)?.to_string_lossy().into_owned() },
            other => other,
        })
    }
}
