//! Rows of symlinked files: a link is edited like any root-owned file and
//! names its target, and a link the helper would refuse says why instead.

use std::collections::BTreeSet;

use toolbox_plan::{ConfigFilePath, FetchRefusal};

use super::super::{Action, Found, Link, Listing, Row, Target, rows, target};
use super::{catalog, key, key_of};
use crate::test_support::entry_id;

fn row(found: Found, id: &str) -> Row {
    let mut listing = Listing::default();

    listing.insert(entry_id(id), found);
    rows(&catalog(), &listing, &BTreeSet::new(), "")
        .into_iter()
        .find(|row| key_of(row) == id)
        .unwrap()
}

#[test]
fn a_link_to_an_editable_file_is_edited_and_names_its_target() {
    let linked = row(
        Found::File {
            link: Some(Link::to(
                &ConfigFilePath::new("/etc/default/grub.real").unwrap(),
            )),
        },
        "grub",
    );

    assert_eq!(
        (
            linked.action,
            linked.admin,
            linked.target.is_some(),
            linked.refusal
        ),
        (Some(Action::Edit), true, true, None)
    );
    assert_eq!(linked.path, "/etc/default/grub");
    assert_eq!(
        linked
            .target
            .as_ref()
            .map(toolbox_text::OutsideText::as_str),
        Some("/etc/default/grub.real")
    );
}

#[test]
fn a_refused_link_offers_nothing_and_carries_the_reason() {
    for reason in [
        FetchRefusal::Outside,
        FetchRefusal::Dangling,
        FetchRefusal::NotRegular,
    ] {
        let linked = row(
            Found::File {
                link: Some(Link::refused("/usr/lib/os-release", reason)),
            },
            "os-release",
        );

        assert_eq!(
            (
                linked.action,
                linked.admin,
                linked.target.is_some(),
                linked.refusal
            ),
            (None, true, true, Some(reason))
        );
        assert_eq!(
            linked
                .target
                .as_ref()
                .map(toolbox_text::OutsideText::as_str),
            Some("/usr/lib/os-release")
        );
    }
}

#[test]
fn a_plain_file_has_no_target() {
    let plain = row(Found::File { link: None }, "grub");

    assert_eq!(
        (plain.action, plain.target, plain.refusal),
        (Some(Action::Edit), None, None)
    );
}

/// The helper decides again when the edit starts, so the key of a link
/// still stands for the path of the catalog.
#[test]
fn the_key_of_a_link_is_the_path_of_the_catalog() {
    let mut listing = Listing::default();

    listing.insert(
        entry_id("os-release"),
        Found::File {
            link: Some(Link::refused("/usr/lib/os-release", FetchRefusal::Outside)),
        },
    );

    assert_eq!(
        target(&catalog(), &listing, &key("os-release")),
        Some(Target::Root(
            ConfigFilePath::new("/etc/os-release").unwrap()
        ))
    );
}
