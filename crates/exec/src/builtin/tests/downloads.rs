use std::path::PathBuf;

use super::*;

const LEFT: &str = "download-Ab3xY9";

/// A root with a cache that holds the folder [`LEFT`] of an interrupted
/// download, and one process with `open` open.
fn root(open: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let cache = root.path().join("var/cache/pacman/pkg");
    fs::create_dir_all(cache.join(LEFT)).unwrap();
    fs::write(cache.join(LEFT).join("gimp.pkg.tar.zst.part"), "half").unwrap();
    fs::create_dir_all(root.path().join("var/lib/pacman")).unwrap();

    let files: Vec<PathBuf> = open.iter().map(|file| root.path().join(file)).collect();
    let files: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    process(&root.path().join("proc"), "777", &files);

    (root, cache)
}

fn run(root: &Path) -> (Outcome, String) {
    run_builtin(root, &RootBuiltin::RemovePartialDownloads)
}

#[test]
fn only_the_folders_of_downloads_go() {
    let (root, cache) = root(&["var/log/pacman.log"]);
    let outside = root.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("kept"), "").unwrap();
    symlink(&outside, cache.join("download-Link12")).unwrap();
    symlink(outside.join("kept"), cache.join(LEFT).join("link")).unwrap();
    fs::write(cache.join("download-File12"), "").unwrap();
    for name in [
        "download-short",
        "download-toolong",
        "download-a.b_c1",
        "other-Ab3xY9",
    ] {
        fs::create_dir_all(cache.join(name)).unwrap();
    }

    let (outcome, said) = run(root.path());

    assert_eq!(outcome, Outcome::Succeeded, "{said}");
    assert!(!cache.join(LEFT).exists());
    assert!(outside.join("kept").exists());
    let mut left: Vec<String> = fs::read_dir(&cache)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();

    left.sort();
    assert_eq!(
        left,
        [
            "download-File12",
            "download-Link12",
            "download-a.b_c1",
            "download-short",
            "download-toolong",
            "other-Ab3xY9",
        ]
    );
}

#[test]
fn a_held_lock_keeps_every_folder() {
    let (root, cache) = root(&["var/lib/pacman/db.lck"]);
    fs::write(root.path().join("var/lib/pacman/db.lck"), "").unwrap();

    let (outcome, said) = run(root.path());

    assert_eq!(outcome, Outcome::Skipped);
    assert!(said.contains("process 777"), "{said}");
    assert!(cache.join(LEFT).join("gimp.pkg.tar.zst.part").exists());
}

#[test]
fn a_running_download_without_the_lock_keeps_every_folder() {
    let part = format!("var/cache/pacman/pkg/{LEFT}/gimp.pkg.tar.zst.part");
    let (root, cache) = root(&[&part]);

    let (outcome, said) = run(root.path());

    assert_eq!(outcome, Outcome::Skipped);
    assert!(said.contains("process 777"), "{said}");
    assert!(cache.join(LEFT).exists());
}

#[test]
fn a_process_whose_open_files_cannot_be_read_keeps_every_folder() {
    let (root, cache) = root(&[]);
    fs::write(root.path().join("proc/777/fd/0"), "").unwrap();

    let (outcome, said) = run(root.path());

    assert_failed(outcome);
    assert!(
        said.contains("cannot tell whether a download runs"),
        "{said}"
    );
    assert!(cache.join(LEFT).exists());
}

#[test]
fn a_folder_that_holds_another_folder_stays_and_is_named() {
    let (root, cache) = root(&[]);
    fs::create_dir_all(cache.join(LEFT).join("deeper")).unwrap();
    fs::write(cache.join(LEFT).join("deeper/kept"), "").unwrap();
    fs::create_dir_all(cache.join("download-Second")).unwrap();

    let (outcome, said) = run(root.path());

    assert_failed(outcome);
    assert!(said.contains(LEFT), "{said}");
    assert!(cache.join(LEFT).join("deeper/kept").exists());
    assert!(!cache.join("download-Second").exists());
}

#[test]
fn without_a_leftover_or_a_cache_there_is_nothing_to_do() {
    let (root, cache) = root(&[]);
    fs::remove_dir_all(cache.join(LEFT)).unwrap();
    assert_eq!(run(root.path()).0, Outcome::Skipped);

    fs::remove_dir(&cache).unwrap();
    assert_eq!(run(root.path()).0, Outcome::Skipped);
}

#[test]
fn a_cache_behind_a_link_is_left_alone_with_a_note() {
    let (root, cache) = root(&[]);
    let elsewhere = root.path().join("elsewhere");
    fs::rename(&cache, &elsewhere).unwrap();
    symlink(&elsewhere, &cache).unwrap();

    let (outcome, said) = run(root.path());

    assert_eq!(outcome, Outcome::Skipped);
    assert!(said.contains("link"), "{said}");
    assert!(elsewhere.join(LEFT).exists());
}
