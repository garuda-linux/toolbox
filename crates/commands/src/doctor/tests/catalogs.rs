use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use toolbox_fs::testing::make_fifo;

use super::super::facts::{BrokenCatalog, Facts, catalogs};
use super::super::{State, checks, needs_fixing};
use super::{find, healthy};

const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/catalog");

fn toml_files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "toml"))
        .collect()
}

/// The TOML files of the shipped folder, its own and those of the apps.
fn shipped() -> TempDir {
    let dir = TempDir::new().unwrap();

    for folder in ["", "apps"] {
        let copy = dir.path().join(folder);
        fs::create_dir_all(&copy).unwrap();

        for file in toml_files(&Path::new(SOURCE).join(folder)) {
            fs::copy(&file, copy.join(file.file_name().unwrap())).unwrap();
        }
    }

    dir
}

fn judged(dir: &TempDir) -> Facts {
    let mut facts = healthy();
    facts.catalogs = catalogs(dir.path().to_owned());
    facts
}

#[test]
fn every_shipped_catalog_file_is_counted() {
    let dir = shipped();
    let facts = judged(&dir);

    assert_eq!(facts.catalogs.broken, []);
    assert_eq!(
        facts.catalogs.loaded,
        toml_files(dir.path()).len() + toml_files(&dir.path().join("apps")).len()
    );
}

#[test]
fn each_file_that_cannot_be_read_is_named() {
    for file in [
        "components.toml",
        "config-files.toml",
        "skel.toml",
        "colour-schemes.toml",
        "apps/games.toml",
    ] {
        let dir = shipped();
        let path = dir.path().join(file);
        fs::remove_file(&path).unwrap();
        make_fifo(&path);

        let found = checks(&judged(&dir));
        let catalogs = find(&found, "catalogs");

        assert_eq!(catalogs.state, State::Problem, "{file}");
        assert_eq!(
            catalogs.text,
            format!(
                "1 of 15 broken: {file}. {}: it is no regular file",
                path.display()
            )
        );
        assert!(needs_fixing(&found));
    }
}

#[test]
fn several_broken_files_are_all_named_with_the_first_reason() {
    let mut facts = healthy();
    facts.catalogs.loaded = 13;
    facts.catalogs.broken = ["skel.toml", "colour-schemes.toml"]
        .map(|file| BrokenCatalog {
            file,
            reason: format!("/catalog/{file}: random bytes"),
        })
        .into();

    assert_eq!(
        find(&checks(&facts), "catalogs").text,
        "2 of 15 broken: skel.toml, colour-schemes.toml. /catalog/skel.toml: random bytes"
    );
}
