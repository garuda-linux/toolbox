use std::sync::Arc;

use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_core::domains::{AurPackages, AurWish, Packages};
use toolbox_core::features::packages::aur::AurNames;
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, ChangeView};
use toolbox_plan::{PackageName, Toggle};
use toolbox_services::unprobed::UnprobedReads;
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::boot::CurrentLoader;
use toolbox_state::parts::InstalledPackages;

use super::super::{Failed, held};
use super::Kept;
use super::show::with_a_refused_change;

/// The AUR's names, or none while its copy cannot be read.
struct Names(Option<AurNames>);

impl UnprobedReads for Names {
    fn locks(&self) -> Option<AccountLockFlags> {
        None
    }

    fn aur_names(&self) -> Option<Arc<AurNames>> {
        self.0.clone().map(Arc::new)
    }

    fn loader(&self) -> Option<CurrentLoader> {
        None
    }
}

/// [`super::super::remove_change`] from the queue of `kept`.
fn remove_change(
    kept: &Kept,
    snapshot: &Snapshot,
    catalogs: &[&ToggleCatalog],
    reads: &Names,
    selector: &str,
) -> Result<(Vec<ChangeView>, usize), Failed> {
    let queue = held(kept, snapshot, |_| {})?;
    super::super::remove_change(kept, (&queue, snapshot), catalogs, reads, selector)
}

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

fn names(taken: &[ChangeView]) -> Vec<&str> {
    taken.iter().map(|view| view.key.as_str()).collect()
}

#[test]
fn a_change_goes_by_its_number_or_its_name() {
    let kept = Kept::new(&["firefox", "gimp", "vlc"]);
    let remove = |selector| remove_change(&kept, &Snapshot::default(), &[], &Names(None), selector);

    let (taken, left) = remove("2").unwrap();
    assert_eq!(names(&taken), ["gimp"]);
    assert_eq!(left, 2);
    assert_eq!(kept.keys(), ["firefox", "vlc"]);

    remove("vlc").unwrap();
    assert_eq!(kept.keys(), ["firefox"]);

    let unknown = remove("7").unwrap_err();
    assert_eq!(unknown.exit(), Exit::Unavailable);
}

/// The build would conflict with the package, so the next apply would
/// leave it out.
#[test]
fn a_removal_a_queued_build_needs_stays_until_the_build_goes() {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages([name("sl")].into()));

    let mut changes = ChangeSet::default();
    changes.want::<Packages>(name("sl"), Toggle::Off, &system);
    changes.want::<AurPackages>(name("sl-git"), AurWish::Waiting, &system);
    let kept = Kept::new(&[]);
    *kept.saved.borrow_mut() = changes.to_saved();

    let names = Names(Some(AurNames {
        names: [name("sl-git")].into(),
        conflicts: [(name("sl-git"), vec![name("sl")])].into(),
    }));

    let remove = |selector| remove_change(&kept, &system, &[], &names, selector);

    let failed = remove("sl").unwrap_err();
    let Failed::Refused(refused) = &failed else {
        panic!("{failed:?}");
    };

    assert_eq!(failed.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "sl has to go, as the queued sl-git conflicts with it. Take sl-git back first."
    );

    remove("sl-git").unwrap();
    remove("sl").unwrap();
    assert_eq!(kept.keys(), Vec::<String>::new());
}

#[test]
fn a_change_takes_what_came_along_with_it_back() {
    let catalog = ToggleCatalog::parse(
        r#"
[[section]]
id = "gaming"
title = "Gaming"
icon = "x"

[[section.entry]]
id = "gamemode"
title = "Gamemode"
description = "G"
check = { package = "gamemode" }
also = [{ package = "lib32-gamemode" }]
"#,
        "gaming.toml",
    )
    .unwrap();

    let kept = Kept::new(&["gamemode", "gimp", "lib32-gamemode"]);

    let (taken, left) = remove_change(
        &kept,
        &Snapshot::default(),
        &[&catalog],
        &Names(None),
        "gamemode",
    )
    .unwrap();

    assert_eq!(names(&taken), ["gamemode", "lib32-gamemode"]);
    assert_eq!(left, 1);
    assert_eq!(kept.keys(), ["gimp"]);
}

/// `queue show` prints no number for it, and the numbers of the others are
/// the ones it prints.
#[test]
fn a_change_a_guard_left_out_goes_by_its_name_alone() {
    for name in ["pacman", "Remove pacman"] {
        let (kept, system) = with_a_refused_change();
        let remove = |selector| remove_change(&kept, &system, &[], &Names(None), selector);

        let failed = remove("2").unwrap_err();
        assert_eq!(failed.exit(), Exit::Unavailable);
        assert_eq!(kept.keys(), ["firefox", "pacman"]);

        let (taken, left) = remove(name).unwrap();
        assert_eq!(names(&taken), ["pacman"]);
        assert_eq!(left, 1);
        assert_eq!(kept.keys(), ["firefox"]);

        let (numbered, _) = remove("1").unwrap();
        assert_eq!(names(&numbered), ["firefox"]);
    }
}
