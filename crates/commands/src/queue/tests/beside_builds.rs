//! `queue add` beside a queued AUR build, whose conflicts only the AUR's
//! copy tells.

use toolbox_aur::{AurError, AurSource};
use toolbox_cli::Exit;
use toolbox_cli::args::QueueAdd;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, AurWish, Packages};
use toolbox_core::testing::Queue as _;
use toolbox_plan::Toggle;
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::aur::{AurIndex, AurPackage};
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::super::{Context, add};
use super::Kept;
use crate::testing::{aur_package, under_json};

/// Holds `sl-git`, which conflicts with `sl`, as the AUR lists it.
struct Rival;

impl AurSource for Rival {
    fn index(&self) -> Result<AurIndex, AurError> {
        Ok(AurIndex {
            packages: vec![AurPackage {
                conflicts: vec![toolbox_text::plain("sl")],
                ..aur_package("sl-git")
            }],
            downloaded: jiff::Timestamp::UNIX_EPOCH,
            stale: false,
        })
    }
}

fn install_beside_the_build(
    installed: &[&str],
    changes: &ChangeSet,
) -> (Exit, String, Vec<String>) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut system = Snapshot::default();
    system.insert(InstalledPackages(
        installed.iter().map(|name| name.parse().unwrap()).collect(),
    ));

    system.insert(SyncPackages(["sl".parse().unwrap()].into()));

    let store = Kept::new(&[]);
    *store.saved.borrow_mut() = changes.to_saved();
    let context = Context {
        store: &store,
        catalogs: &Catalogs::default(),
        system: &system,
        runtime: &runtime,
        aur: &Rival,
    };

    let args = QueueAdd {
        change: ["packages", "install", "sl"].map(str::to_owned).to_vec(),
    };

    let (exit, _, kept) = under_json(|out| add(&args, &context, out));
    (exit, format!("{kept:?}"), store.keys())
}

/// As `queue remove sl` refuses it: the build needs the removal.
#[test]
fn an_install_does_not_take_back_the_removal_a_queued_build_needs() {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages(["sl".parse().unwrap()].into()));
    let mut changes = ChangeSet::default();
    changes.want::<Packages>("sl".parse().unwrap(), Toggle::Off, &system);
    changes.want::<AurPackages>("sl-git".parse().unwrap(), AurWish::Waiting, &system);

    let (exit, said, keys) = install_beside_the_build(&["sl"], &changes);

    assert_eq!(exit, Exit::PageRule, "{said}");
    assert!(said.contains("Take sl-git back first"), "{said}");
    assert_eq!(keys.len(), 2, "{keys:?}");
}

#[test]
fn an_install_that_conflicts_with_a_queued_build_is_refused() {
    let system = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>("sl-git".parse().unwrap(), AurWish::Waiting, &system);

    let (exit, said, keys) = install_beside_the_build(&[], &changes);

    assert_eq!(exit, Exit::PageRule, "{said}");
    assert!(said.contains("sl-git"), "{said}");
    assert_eq!(keys, ["sl-git"]);
}
