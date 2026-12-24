//! The queue's verdict on a swap whose new package pulls in a rival of an
//! installed one, against what pacman does. `toolbox-test-bundle` and
//! `toolbox-test-desk` need `toolbox-test-a`, `toolbox-test-sound` needs
//! `toolbox-test-conflict`.

use core::error::Error;

use toolbox_core::features::packages::queue::{Refusal, toggle};
use toolbox_core::{ChangeSet, planned};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{PackageName, PlannedAction, RootAction, Toggle};
use toolbox_state::Snapshot;
use toolbox_system::{Libalpm, PackageSource as _};

use super::downloads::{install, swap};
use super::{apply, installed};
use crate::common::TestResult;

const OLD: &str = "toolbox-test-bundle";
const NEW: &str = "toolbox-test-sound";
const RIVAL: &str = "toolbox-test-a";

/// Why a click queued nothing, and the packages it names.
type Refusing = Option<(Refusal, String)>;

fn snapshot() -> Result<Snapshot, Box<dyn Error>> {
    let system = Libalpm::system();
    let scan = system.scan();
    let (links, rivals) = scan.links()?;

    let mut snapshot = Snapshot::default();
    snapshot.insert(scan.installed()?);
    snapshot.insert(scan.offered()?);
    snapshot.insert(scan.graph()?);
    snapshot.insert((*links).clone());
    snapshot.insert(rivals);
    Ok(snapshot)
}

/// The queue with the old package removed, and what it says to the new one.
fn swapped() -> Result<(ChangeSet, Refusing), Box<dyn Error>> {
    let snapshot = snapshot()?;
    let mut changes = ChangeSet::default();
    let mut click = |name: &str, wish| -> Result<_, Box<dyn Error>> {
        let package = PackageName::new(name)?;
        let refused = toggle(&package, wish, &snapshot, &mut changes).err();
        Ok(refused.map(|refused| (refused.refusal, refused.subject.as_str().to_owned())))
    };

    assert_eq!(click(OLD, Toggle::Off)?, None);
    let refused = click(NEW, Toggle::On)?;

    Ok((changes, refused))
}

/// pacman tells of the conflict only once the old package is gone.
#[test]
#[ignore = "needs the Arch container"]
fn a_swap_pacman_would_leave_half_done_is_refused() -> TestResult {
    install(&[OLD, "toolbox-test-desk"])?;

    let (_, refused) = swapped()?;

    assert_eq!(
        refused,
        Some((
            Refusal::NeedsConflicting,
            "toolbox-test-conflict, toolbox-test-a".to_owned()
        ))
    );

    let outcomes = apply(swap(OLD, NEW)?)?;

    assert!(
        matches!(
            outcomes.as_slice(),
            [
                Outcome::Succeeded,
                Outcome::Succeeded,
                Outcome::Failed {
                    cause: _,
                    cleanup_failed: _
                }
            ]
        ),
        "{outcomes:?}"
    );
    assert!(installed(RIVAL) && !installed(OLD) && !installed(NEW));
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn a_swap_whose_rival_goes_along_is_queued_and_works() -> TestResult {
    install(&[OLD])?;

    let (changes, refused) = swapped()?;
    assert_eq!(refused, None);

    let (plan, _) = planned(&changes);
    let actions: Vec<RootAction> = plan
        .steps()
        .iter()
        .filter_map(|step| match &step.action {
            PlannedAction::Root(action) => Some(action.clone()),
            PlannedAction::User(_) => None,
        })
        .collect();

    let outcomes = apply(actions)?;

    assert_eq!(outcomes, [const { Outcome::Succeeded }; 3]);
    assert!(installed(NEW) && !installed(RIVAL) && !installed(OLD));
    Ok(())
}
