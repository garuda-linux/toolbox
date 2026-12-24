use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Build, reset_folders, self_test_configs};

fn variable(key: &str) -> Option<OsString> {
    (key == "GARUDA_TOOLBOX_SELFTEST_CONFIGS").then(|| OsString::from("/srv/configs"))
}

#[test]
fn a_development_build_takes_the_self_test_configs() {
    assert_eq!(
        self_test_configs(variable, Build::Development),
        Some(PathBuf::from("/srv/configs"))
    );
}

#[test]
fn a_release_ignores_the_self_test_configs() {
    assert_eq!(self_test_configs(variable, Build::Release), None);
}

/// The self-test's reset reads and writes its own folders, never the
/// user's home.
#[test]
fn the_self_test_resets_settings_in_its_own_folders() {
    let home = Path::new("/home/user");

    assert_eq!(
        reset_folders(self_test_configs(variable, Build::Development), home),
        (
            PathBuf::from("/srv/configs/home"),
            PathBuf::from("/srv/configs/root/etc/skel")
        )
    );
    assert_eq!(
        reset_folders(self_test_configs(variable, Build::Release), home),
        (PathBuf::from("/home/user"), PathBuf::from("/etc/skel"))
    );
}

/// If the snapshot asked the real `pacdiff`, a queued merge of a self-test
/// copy would count as done and leave the queue.
#[cfg(feature = "selftest")]
#[test]
fn the_snapshot_finds_the_copies_the_home_card_shows() -> std::io::Result<()> {
    let configs = tempfile::tempdir()?;
    std::fs::create_dir_all(configs.path().join("root/etc"))?;
    std::fs::write(configs.path().join("root/etc/locale.gen.pacsave"), "")?;

    let folder = configs.path().as_os_str().to_owned();
    let lookup = |key: &str| (key == "GARUDA_TOOLBOX_SELFTEST_CONFIGS").then(|| folder.clone());

    assert_eq!(
        super::snapshot_sources_with(lookup, Build::Development)
            .merges
            .waiting()
            .ok(),
        Some(vec![PathBuf::from("/etc/locale.gen.pacsave")])
    );

    Ok(())
}
