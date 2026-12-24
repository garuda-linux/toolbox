//! Rows of symlinked files: a link is edited like any root-owned file and
//! names its target, and a link the helper would refuse says why instead.

use std::collections::BTreeSet;

use toolbox_plan::{ConfigEntryLocation, ConfigFilePath, FetchRefusal};

use super::super::{Action, EntryRow, Found, Link, Listing, rows, target};
use super::{catalog, entry, key};
use crate::test_support::entry_id;

fn row(found: Found, id: &str) -> EntryRow {
    let mut listing = Listing::default();

    listing.insert(entry_id(id), found);
    entry(&rows(&catalog(), &listing, &BTreeSet::new(), ""), id).clone()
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
            linked.action(),
            linked.admin,
            linked.link().is_some(),
            linked.link().and_then(|link| link.refusal)
        ),
        (Some(Action::Edit), true, true, None)
    );
    assert_eq!(linked.path, "/etc/default/grub");
    assert_eq!(
        linked.link().map(|link| link.target.as_str()),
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
                link: Some(Link::refused(
                    "/run/systemd/resolve/stub-resolv.conf",
                    reason,
                )),
            },
            "resolv-config",
        );

        assert_eq!(
            (
                linked.action(),
                linked.admin,
                linked.link().is_some(),
                linked.link().and_then(|link| link.refusal)
            ),
            (None, true, true, Some(reason))
        );
        assert_eq!(
            linked.link().map(|link| link.target.as_str()),
            Some("/run/systemd/resolve/stub-resolv.conf")
        );
    }
}

#[test]
fn a_plain_file_has_no_target() {
    let plain = row(Found::File { link: None }, "grub");

    assert_eq!((plain.action(), plain.link()), (Some(Action::Edit), None));
}

/// The helper decides again when the edit starts, so the key of a link
/// still stands for the path of the catalog.
#[test]
fn the_key_of_a_link_is_the_path_of_the_catalog() {
    let mut listing = Listing::default();

    listing.insert(
        entry_id("resolv-config"),
        Found::File {
            link: Some(Link::refused(
                "/run/systemd/resolve/stub-resolv.conf",
                FetchRefusal::Outside,
            )),
        },
    );

    assert_eq!(
        target(&catalog(), &listing, &key("resolv-config")),
        Some(ConfigEntryLocation::Root(
            ConfigFilePath::new("/etc/resolv.conf").unwrap()
        ))
    );
}
