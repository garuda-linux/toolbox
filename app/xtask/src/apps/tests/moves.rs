//! On the shipped Documents catalog.

use super::super::moves::{firsts, gate, moves};
use super::super::tasks::{Writing, shipped};
use super::super::{CATEGORIES, Lists, TARGET_DIR};
use super::app;
use crate::root;

fn shipped_firsts() -> super::super::moves::Firsts {
    firsts(&shipped(&root().join(TARGET_DIR)).unwrap())
}

fn documents(apps: Vec<super::super::App>) -> Lists {
    Lists::new(vec![(CATEGORIES[0], apps)])
}

#[test]
fn an_app_the_wiki_lists_with_another_first_package_is_a_move() {
    // The wiki names abiword-gtk2 first, the shipped catalog has abiword.
    let lists = documents(vec![
        app("AbiWord", &["abiword-gtk2"]),
        app("Acme", &["plan9port"]),
    ]);

    assert_eq!(
        moves(&shipped_firsts(), &lists),
        ["first package moved: documents: \"AbiWord\" from abiword to abiword-gtk2"]
    );
}

#[test]
fn a_new_app_and_an_unchanged_one_are_no_move() {
    let lists = documents(vec![
        app("AbiWord", &["abiword"]),
        app("Not shipped yet", &["not-shipped"]),
    ]);

    assert_eq!(moves(&shipped_firsts(), &lists), Vec::<String>::new());
}

/// The wiki lists `MkDocs` and its Material theme under one title.
#[test]
fn a_second_app_under_a_shipped_title_is_no_move() {
    let lists = documents(vec![
        app("AbiWord", &["another-abiword"]),
        app("AbiWord", &["abiword"]),
    ]);

    assert_eq!(moves(&shipped_firsts(), &lists), Vec::<String>::new());
}

/// Two apps of one title are written with their package behind it.
#[test]
fn a_move_is_seen_under_a_title_two_apps_share() {
    let title = "first package moved: documents: \"MkDocs\"";
    let lists = documents(vec![
        app("MkDocs", &["mkdocs-git"]),
        app("MkDocs", &["mkdocs-material"]),
    ]);

    assert_eq!(
        moves(&shipped_firsts(), &lists),
        [format!("{title} from mkdocs to mkdocs-git")]
    );

    let newly_shared = documents(vec![
        app("AbiWord", &["abiword-gtk2"]),
        app("AbiWord", &["abiword-qt"]),
    ]);

    assert_eq!(moves(&shipped_firsts(), &newly_shared).len(), 2);
}

#[test]
fn a_write_with_moves_needs_their_acceptance() {
    let found = ["first package moved: documents: \"AbiWord\"".to_owned()];

    assert_eq!(
        gate(&found, Writing::DryRun),
        Ok(()),
        "a dry run only lists them"
    );
    assert_eq!(gate(&found, Writing::WriteAcceptingMoves), Ok(()));
    assert_eq!(gate(&[], Writing::Write), Ok(()));

    let refused = gate(&found, Writing::Write).unwrap_err();

    assert_eq!(refused.len(), 2);
    assert!(refused[1].contains("--accept-moves"));
}
