mod initramfs;
mod ukis;

use std::fs;
use std::path::Path;

fn install(root: &Path, path: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "").unwrap();
}
