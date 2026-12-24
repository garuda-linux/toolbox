use core::sync::atomic::AtomicBool;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use rustix::process::Uid;
use toolbox_config::Paths;
use toolbox_plan::{GrubMenu, GrubPlatform};
use toolbox_system::pkexec::Refusal;
use toolbox_system::{BootMenuSource, MenuRead};

use super::{Keeping, MAX_BYTES, file_of, ids, keep, read};

/// A used Garuda Mokka install, every UUID masked.
const GRUB_CFG: &str = toolbox_plan::testing::grub::INSTALLED_GRUB_CFG;

struct Answers(MenuRead);

impl BootMenuSource for Answers {
    fn menu(&self, _cancel: &Arc<AtomicBool>) -> MenuRead {
        self.0.clone()
    }
}

fn menu() -> GrubMenu {
    GrubMenu::for_platform(GRUB_CFG, GrubPlatform::Efi)
}

/// The file in a cache folder that does not exist yet.
fn kept_file() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cache").join("boot-entries");
    (dir, file)
}

fn edited(file: &std::path::Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[test]
fn a_kept_menu_comes_back_from_a_file_only_the_user_reads() {
    let (_dir, file) = kept_file();
    let menu = menu();
    let ids = ids(&menu);
    assert!(
        ids.iter().any(|id| id.as_str() == "uefi-firmware"),
        "{ids:?}"
    );

    keep(&file, &menu);

    assert_eq!(read(&file), Some(menu));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn no_file_gives_no_menu() {
    let (_dir, file) = kept_file();

    assert_eq!(read(&file), None);
}

/// The file is the user's to edit, so an id the menu could not have is
/// never offered.
#[test]
fn an_edited_file_with_an_id_no_menu_has_gives_no_menu() {
    let (_dir, file) = kept_file();
    let kept = serde_json::to_string(&menu()).unwrap();

    for broken in ["\\u001b[31mred", "hidden\\u200bid"] {
        edited(&file, &kept.replacen("uefi-firmware", broken, 1));
        assert_eq!(read(&file), None, "{broken}");
    }

    edited(&file, "gnulinux-simple-x\nuefi-firmware\n");
    assert_eq!(read(&file), None);
}

#[test]
fn a_file_past_the_cap_gives_no_menu() {
    let (_dir, file) = kept_file();
    let mut kept = serde_json::to_string(&menu()).unwrap();
    kept.push_str(&" ".repeat(MAX_BYTES));
    edited(&file, &kept);

    assert_eq!(read(&file), None);
}

#[test]
fn root_keeps_no_file() {
    let paths = Paths::from_env(|name| (name == "HOME").then(|| "/home/ada".into()));

    assert_eq!(file_of(&paths, Uid::ROOT), None);
    assert_eq!(
        file_of(&paths, Uid::from_raw(1000)),
        Some(PathBuf::from(
            "/home/ada/.cache/garuda-toolbox/boot-entries"
        ))
    );
}

#[test]
fn a_known_menu_is_kept_and_anything_else_leaves_the_file() {
    let (_dir, file) = kept_file();

    let refused = Keeping::at(
        Answers(MenuRead::Refused(Refusal::Dismissed)),
        Some(file.clone()),
    );

    assert_eq!(
        refused.menu(&Arc::default()),
        MenuRead::Refused(Refusal::Dismissed)
    );
    assert!(!file.exists());

    let known = Keeping::at(Answers(MenuRead::Known(menu())), Some(file.clone()));
    assert_eq!(known.menu(&Arc::default()), MenuRead::Known(menu()));
    assert_eq!(read(&file), Some(menu()));
}
