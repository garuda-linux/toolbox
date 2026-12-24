use core::time::Duration;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use tokio::runtime::Handle;
use tokio::sync::watch;

use super::spawn;
use crate::waking::Wake;

const WAIT: Duration = Duration::from_secs(10);
/// Longer than a burst takes to settle.
const QUIET: Duration = Duration::from_millis(700);

/// A root with `file` in its `folder`, that folder, and what watches it.
fn watched(folder: &str, file: &str) -> (TempDir, PathBuf, watch::Receiver<()>) {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join(folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(file), "").unwrap();
    let receiver = spawn(&Handle::current(), Wake::none(), root.path());
    (root, folder, receiver)
}

async fn told(receiver: &mut watch::Receiver<()>, within: Duration) -> bool {
    tokio::time::timeout(within, receiver.changed())
        .await
        .is_ok_and(|changed| changed.is_ok())
}

/// shadow writes `passwd+` and renames it over `passwd`.
#[tokio::test(flavor = "multi_thread")]
async fn a_replaced_account_file_is_told_once() {
    let (_root, etc, mut receiver) = watched("etc", "passwd");

    for file in ["passwd", "group"] {
        let new = etc.join(format!("{file}+"));

        fs::write(&new, "").unwrap();
        fs::rename(new, etc.join(file)).unwrap();
    }

    assert!(told(&mut receiver, WAIT).await);
    assert!(!told(&mut receiver, QUIET).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_or_another_file_tells_nothing() {
    let (_root, etc, mut receiver) = watched("etc", "passwd");

    fs::read(etc.join("passwd")).unwrap();
    fs::write(etc.join("hosts"), "").unwrap();

    assert!(!told(&mut receiver, QUIET).await);
}

#[test]
fn a_missing_folder_is_no_reason_to_stop() {
    let root = tempfile::tempdir().unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let receiver = spawn(runtime.handle(), Wake::none(), root.path());

    assert!(!receiver.has_changed().unwrap_or(false));
}

/// An editor writes a new file and renames it over the old one.
#[tokio::test(flavor = "multi_thread")]
async fn an_edit_of_the_grub_settings_is_told() {
    let (_root, folder, mut receiver) = watched("etc/default", "grub");

    fs::write(folder.join("grub.new"), "GRUB_TIMEOUT=9\n").unwrap();
    fs::rename(folder.join("grub.new"), folder.join("grub")).unwrap();

    assert!(told(&mut receiver, WAIT).await);
}
