//! The changes a switch brought along leave the queue with it, whichever
//! page or catalog took it back.

use toolbox_catalog::{Check, ToggleCatalog, ToggleEntry};
use toolbox_plan::Toggle;

use super::{also, is_met, package_wish, queued, shown_on, unqueue};
use crate::{ChangeSet, Snapshot};

/// Takes back what came with each package entry of `catalogs` that
/// `before` queued and `changes` does not any more: its `also` packages
/// and units, the other side of a swap, and the entries that require it.
/// What another entry that shows on needs stays.
pub fn follow(
    before: &ChangeSet,
    changes: &mut ChangeSet,
    catalogs: &[&ToggleCatalog],
    snapshot: &Snapshot,
) {
    for catalog in catalogs {
        for entry in catalog.entries() {
            let Some(wish) = taken_back(entry, before, changes) else {
                continue;
            };

            for extra in also::of(entry) {
                if extra.wish(changes) != Some(wish) {
                    continue;
                }

                // An entry of another catalog whose own check is `extra`
                // shows on because it is queued, which says nothing about
                // who wants it.
                let held = others_on(catalogs, entry, snapshot, changes).any(|(at, other)| {
                    if core::ptr::eq(at, *catalog) {
                        extra.is_listed_by(other)
                    } else {
                        extra.comes_with(other)
                    }
                });

                if !held {
                    extra.unqueue(changes);
                }
            }

            for partner in partners(catalog, entry, wish, snapshot, changes) {
                unqueue(catalog, partner, snapshot, changes);
            }
        }
    }
}

fn taken_back(entry: &ToggleEntry, before: &ChangeSet, after: &ChangeSet) -> Option<Toggle> {
    let Check::Package(name) = entry.check() else {
        return None;
    };

    package_wish(name, before).filter(|_| package_wish(name, after).is_none())
}

/// The queued entries that make no sense without the change of `entry`.
fn partners<'catalog>(
    catalog: &'catalog ToggleCatalog,
    entry: &ToggleEntry,
    wish: Toggle,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Vec<&'catalog ToggleEntry> {
    catalog
        .entries()
        .filter(|other| {
            let swapped =
                other.conflicts().contains(entry.id()) || entry.conflicts().contains(other.id());

            let requires = wish.is_on() && other.requires().ids().contains(entry.id());

            match queued(other, snapshot, changes) {
                Some(Toggle::On) => {
                    (swapped && !wish.is_on())
                        || (requires && !is_met(catalog, other, snapshot, changes))
                }
                Some(Toggle::Off) => swapped && wish.is_on(),
                None => false,
            }
        })
        .collect()
}

/// The entries that show on, with their catalog. One with the check of
/// `entry` is the same app on another page and left out.
fn others_on<'a>(
    catalogs: &'a [&'a ToggleCatalog],
    entry: &'a ToggleEntry,
    snapshot: &'a Snapshot,
    changes: &'a ChangeSet,
) -> impl Iterator<Item = (&'a ToggleCatalog, &'a ToggleEntry)> {
    catalogs
        .iter()
        .flat_map(|catalog| catalog.entries().map(move |other| (*catalog, other)))
        .filter(move |(_, other)| other.check() != entry.check())
        .filter(move |(_, other)| shown_on(other, snapshot, changes))
}
