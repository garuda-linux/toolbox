use core::sync::atomic::{AtomicUsize, Ordering};
use std::path::Path;
use std::sync::Arc;

use toolbox_aur::{Answer, Cache, Transport};
use toolbox_https::{ClientError, RequestError, SystemClock, Validators};
use toolbox_plan::PackageName;
use toolbox_state::aur::{AurIndex, AurPackage};

use super::{names, of_copy, remembered};

/// Counts the requests, each refused.
struct Asked(AtomicUsize);

impl Transport for Asked {
    fn get(&self, _url: &str, _validators: &Validators) -> Result<Answer, RequestError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(RequestError::NoAnswer(Arc::new(ClientError::Io(
            std::io::Error::other("offline"),
        ))))
    }
}

fn package(name: &str) -> AurPackage {
    AurPackage {
        name: PackageName::new(name).unwrap(),
        version: toolbox_text::plain("1.0-1"),
        description: toolbox_text::plain(""),
        url: None,
        votes: 0,
        popularity: 0.0,
        out_of_date: None,
        maintainer: None,
        first_submitted: None,
        last_modified: None,
        depends: Vec::new(),
        make_depends: Vec::new(),
        opt_depends: Vec::new(),
        provides: Vec::new(),
        conflicts: Vec::new(),
        licenses: Vec::new(),
        keywords: Vec::new(),
    }
}

/// A cache on `folder` that counts its requests, each refused.
fn offline(folder: &Path) -> (Cache, Arc<Asked>) {
    let asked = Arc::new(Asked(AtomicUsize::new(0)));
    let aur = Cache::new(
        folder.to_owned(),
        Arc::<Asked>::clone(&asked),
        Arc::new(SystemClock),
    );

    (aur, asked)
}

#[test]
fn the_names_come_from_the_copy_on_disk() {
    let folder = tempfile::tempdir().unwrap();
    let index = AurIndex {
        packages: vec![package("paru"), package("yay-bin")],
        downloaded: jiff::Timestamp::constant(1_736_467_200, 0),
        stale: false,
    };

    let copy = serde_json::to_vec(&index).unwrap();
    std::fs::write(folder.path().join("index.json"), copy).unwrap();
    let (aur, asked) = offline(folder.path());

    assert_eq!(names(&aur), ["paru", "yay-bin"]);
    assert_eq!(asked.0.load(Ordering::SeqCst), 0);
}

#[test]
fn the_names_are_read_once_while_the_copy_stays() {
    let dir = tempfile::tempdir().unwrap();
    let reads = AtomicUsize::new(0);
    let read = || {
        reads.fetch_add(1, Ordering::SeqCst);
        vec!["paru".to_owned()]
    };

    assert_eq!(remembered(Some(dir.path()), || Some(7), read), ["paru"]);
    assert_eq!(remembered(Some(dir.path()), || Some(7), read), ["paru"]);
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    remembered(Some(dir.path()), || Some(8), read);
    assert_eq!(reads.load(Ordering::SeqCst), 2);
}

#[test]
fn names_read_while_the_copy_changed_are_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let stamps = AtomicUsize::new(0);
    let stamp = || match stamps.fetch_add(1, Ordering::SeqCst) {
        0 => None,
        _ => Some(9),
    };

    remembered(Some(dir.path()), stamp, Vec::new);

    assert_eq!(
        super::super::cache::read_stamped(dir.path(), toolbox_cli::complete::Names::AurPackages, 9),
        None
    );
}

/// A shell waits on a Tab, so it never waits on a download.
#[test]
fn without_a_copy_a_tab_gives_no_names_and_downloads_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let (aur, asked) = offline(folder.path());

    assert_eq!(of_copy(&aur), Vec::<String>::new());
    assert_eq!(asked.0.load(Ordering::SeqCst), 0);
}

/// The copy can go between the look at its time and the read. The read
/// then answers nothing instead of downloading.
#[test]
fn a_copy_gone_before_the_read_downloads_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let (aur, asked) = offline(folder.path());

    assert_eq!(names(&aur), Vec::<String>::new());
    assert_eq!(asked.0.load(Ordering::SeqCst), 0);
}
