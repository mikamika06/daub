use daub_core::{Action, Root};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("daub-sandbox-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("root");
    let outside = base.join("outside");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(root.join("in.png"), b"x").unwrap();
    std::fs::write(outside.join("secret.png"), b"x").unwrap();
    (base, root)
}

fn real(p: &Path) -> PathBuf {
    p.canonicalize().unwrap()
}

fn refused(r: Result<PathBuf, String>) -> String {
    match r {
        Ok(p) => panic!("expected a refusal, got {}", p.display()),
        Err(e) => e,
    }
}

#[test]
fn relative_paths_resolve_inside_the_root() {
    let (base, root) = scratch("relative");
    let r = Root::new(&root);
    assert_eq!(r.save_path("pic.png").unwrap(), real(&root).join("pic.png"));
    assert_eq!(r.save_path("sub/pic.png").unwrap(), real(&root).join("sub").join("pic.png"));
    assert_eq!(r.save_path("./pic.png").unwrap(), real(&root).join("pic.png"));
    assert_eq!(r.open_path("in.png").unwrap(), real(&root).join("in.png"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn absolute_paths_inside_the_root_are_allowed() {
    let (base, root) = scratch("absolute-in");
    let r = Root::new(&root);
    let abs = root.join("abs.png");
    assert_eq!(r.save_path(abs.to_str().unwrap()).unwrap(), real(&root).join("abs.png"));
    let abs = root.join("in.png");
    assert_eq!(r.open_path(abs.to_str().unwrap()).unwrap(), real(&root).join("in.png"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn absolute_paths_outside_the_root_are_refused() {
    let (base, root) = scratch("absolute-out");
    let r = Root::new(&root);
    let secret = base.join("outside").join("secret.png");
    assert!(refused(r.open_path(secret.to_str().unwrap())).contains("outside"));
    let fresh = base.join("outside").join("new.png");
    assert!(refused(r.save_path(fresh.to_str().unwrap())).contains("outside"));
    assert!(!fresh.exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn dot_dot_is_refused() {
    let (base, root) = scratch("dotdot");
    let r = Root::new(&root);
    refused(r.save_path("../outside/new.png"));
    refused(r.open_path("../outside/secret.png"));
    refused(r.save_path("sub/../../outside/new.png"));
    refused(r.save_path("sub/../pic.png"));
    let sneaky = format!("{}/../outside/new.png", root.display());
    refused(r.save_path(&sneaky));
    assert!(!base.join("outside").join("new.png").exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn folders_and_empty_names_are_refused() {
    let (base, root) = scratch("names");
    let r = Root::new(&root);
    refused(r.save_path(""));
    refused(r.save_path("   "));
    refused(r.save_path("sub"));
    refused(r.save_path("."));
    refused(r.open_path("sub"));
    refused(r.open_path("missing.png"));
    refused(r.save_path("nowhere/pic.png"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_root_folder_is_created_on_first_use() {
    let base = std::env::temp_dir().join(format!("daub-sandbox-{}-create", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("Pictures").join("Daub");
    let r = Root::new(&root);
    assert!(!root.exists());
    assert_eq!(r.save_path("first.png").unwrap(), real(&root).join("first.png"));
    assert!(root.is_dir());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn confine_rewrites_save_and_open_and_passes_the_rest() {
    let (base, root) = scratch("confine");
    let r = Root::new(&root);
    match r.confine(Action::Save { path: "pic.png".into() }).unwrap() {
        Action::Save { path } => assert_eq!(PathBuf::from(path), real(&root).join("pic.png")),
        _ => panic!("save changed kind"),
    }
    match r.confine(Action::Open { path: "in.png".into() }).unwrap() {
        Action::Open { path } => assert_eq!(PathBuf::from(path), real(&root).join("in.png")),
        _ => panic!("open changed kind"),
    }
    assert!(r.confine(Action::Save { path: "../x.png".into() }).is_err());
    assert!(matches!(r.confine(Action::Undo { steps: None }).unwrap(), Action::Undo { .. }));
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
mod links {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_folder_link_that_leaves_the_root_is_refused() {
        let (base, root) = scratch("dirlink");
        symlink(base.join("outside"), root.join("escape")).unwrap();
        let r = Root::new(&root);
        refused(r.save_path("escape/new.png"));
        refused(r.open_path("escape/secret.png"));
        assert!(!base.join("outside").join("new.png").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_file_link_that_leaves_the_root_is_refused() {
        let (base, root) = scratch("filelink");
        let secret = base.join("outside").join("secret.png");
        symlink(&secret, root.join("innocent.png")).unwrap();
        symlink(base.join("outside").join("not-yet.png"), root.join("dangling.png")).unwrap();
        let r = Root::new(&root);
        refused(r.open_path("innocent.png"));
        refused(r.save_path("innocent.png"));
        refused(r.save_path("dangling.png"));
        assert_eq!(std::fs::read(&secret).unwrap(), b"x");
        assert!(!base.join("outside").join("not-yet.png").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn links_that_stay_inside_the_root_are_followed() {
        let (base, root) = scratch("innerlink");
        symlink(root.join("in.png"), root.join("alias.png")).unwrap();
        symlink(root.join("sub"), root.join("subalias")).unwrap();
        let r = Root::new(&root);
        assert_eq!(r.open_path("alias.png").unwrap(), real(&root).join("in.png"));
        assert_eq!(r.save_path("alias.png").unwrap(), real(&root).join("in.png"));
        assert_eq!(r.save_path("subalias/pic.png").unwrap(), real(&root).join("sub").join("pic.png"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_root_that_is_itself_a_link_still_works() {
        let (base, root) = scratch("rootlink");
        let link = base.join("rootlink");
        symlink(&root, &link).unwrap();
        let r = Root::new(&link);
        assert_eq!(r.save_path("pic.png").unwrap(), real(&root).join("pic.png"));
        refused(r.save_path(base.join("outside").join("x.png").to_str().unwrap()));
        let _ = std::fs::remove_dir_all(&base);
    }
}
