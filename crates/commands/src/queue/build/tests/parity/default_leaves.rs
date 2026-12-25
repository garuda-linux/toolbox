//! A kernel's removal beside its queued default entry, where only the
//! systemd-boot menu tells that the two belong together.

use core::cell::Cell;
use std::sync::Arc;

use toolbox_core::ChangeSet;
use toolbox_core::features::packages::aur::AurNames;
use toolbox_plan::testing::sdboot::LOADER_CONF;
use toolbox_services::unprobed::UnprobedReads;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::boot::CurrentLoader;

use super::pages::{add_on, lts_runs, uki_named};
use crate::change::Refused;
use crate::queue::{added, ready, restore};
use crate::testing::FakeSystem;

const DEFAULT: [&str; 3] = ["kernels", "default", "linux-garuda"];
const REMOVALS: [[&str; 3]; 2] = [
    ["kernels", "remove", "linux-garuda"],
    ["packages", "remove", "linux-garuda"],
];

/// The menu of a system, and how often it was asked for.
struct Menu {
    live: FakeSystem,
    unread: bool,
    asked: Cell<usize>,
}

impl Menu {
    fn of(image: &str) -> Self {
        Self {
            live: uki_named(image, LOADER_CONF),
            unread: false,
            asked: Cell::new(0),
        }
    }

    /// `words` as `queue add` takes them.
    fn add(&self, words: &[&str], changes: &mut ChangeSet) -> Result<(), Refused> {
        added::beside_queue(&lts_runs(), self, changes, |snapshot, changes| {
            add_on(&self.live, words, snapshot, changes)
        })
    }
}

impl UnprobedReads for Menu {
    fn locks(&self) -> Option<AccountLockFlags> {
        None
    }

    fn aur_names(&self) -> Option<Arc<AurNames>> {
        None
    }

    fn loader(&self) -> Option<CurrentLoader> {
        self.asked.set(self.asked.get() + 1);
        let menu = self.live.menu.as_ref().filter(|_| !self.unread)?;
        Some(CurrentLoader::from(menu))
    }
}

/// Garuda's image under the name the preset of `mkinitcpio` 42.2 proposes,
/// which holds no release.
fn preset() -> Menu {
    Menu::of("arch-linux-garuda.efi")
}

#[test]
fn either_order_is_refused() {
    for removal in &REMOVALS {
        for (first, second) in [(&DEFAULT, removal), (removal, &DEFAULT)] {
            let mut changes = ChangeSet::default();
            preset().add(first, &mut changes).unwrap();
            let refused = preset().add(second, &mut changes).unwrap_err();

            assert!(
                matches!(refused, Refused::Rule(_)),
                "{second:?}: {refused:?}"
            );
        }
    }
}

/// Both changes as `changes.json` holds them, queued while nothing read the
/// menu.
fn both() -> ChangeSet {
    let live = preset().live;
    let mut changes = ChangeSet::default();
    for words in [DEFAULT, REMOVALS[0]] {
        add_on(&live, &words, &lts_runs(), &mut changes).unwrap();
    }

    restore(&changes.to_saved(), &lts_runs()).unwrap()
}

#[test]
fn an_apply_of_a_restored_queue_with_both_keeps_the_kernel() {
    let menu = preset();
    let checked = ready::checked(both(), &lts_runs(), &menu).unwrap();

    assert!(!checked.changes.holds("packages"), "{checked:?}");
    assert!(checked.changes.holds("loader-settings"), "{checked:?}");
    let words: Vec<_> = checked.rejected.iter().map(ready::rejected_words).collect();
    assert!(words[0].contains("linux-garuda"), "{words:?}");
    assert_eq!(menu.asked.get(), 1);
}

#[test]
fn an_unread_menu_blocks_neither_the_removal_nor_the_run() {
    let menu = Menu {
        unread: true,
        ..preset()
    };

    let mut changes = ChangeSet::default();
    add_on(&menu.live, &DEFAULT, &lts_runs(), &mut changes).unwrap();
    menu.add(&REMOVALS[0], &mut changes).unwrap();
    let checked = ready::checked(changes, &lts_runs(), &menu).unwrap();

    assert!(checked.changes.holds("packages"), "{checked:?}");
    assert_eq!(menu.asked.get(), 2);
}

/// The helper may ask for a password, so only a queue the menu can tell
/// more about reads it.
#[test]
fn nothing_else_reads_the_menu() {
    let menu = preset();
    let mut alone = ChangeSet::default();
    menu.add(&REMOVALS[0], &mut alone).unwrap();
    ready::checked(alone, &lts_runs(), &menu).unwrap();

    let mut default = ChangeSet::default();
    menu.add(&DEFAULT, &mut default).unwrap();
    ready::checked(default, &lts_runs(), &menu).unwrap();

    let mut other = both();
    menu.add(&["packages", "install", "firefox"], &mut other)
        .unwrap();

    let named = Menu::of("garuda-7.3.1-1-garuda.efi");
    let mut by_name = ChangeSet::default();
    named.add(&DEFAULT, &mut by_name).unwrap();
    named.add(&REMOVALS[0], &mut by_name).unwrap_err();

    assert_eq!((menu.asked.get(), named.asked.get()), (0, 0));
}
