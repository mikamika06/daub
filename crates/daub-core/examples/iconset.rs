use daub_core::icon::app_icon;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "Daub.iconset".into()));
    std::fs::create_dir_all(&dir).expect("create the iconset folder");
    for base in [16, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let px = base * scale;
            let path = dir.join(format!("icon_{base}x{base}{suffix}.png"));
            daub_core::io::save(&app_icon(px), &path).expect("write an icon size");
        }
    }
    println!("{}", dir.display());
}
