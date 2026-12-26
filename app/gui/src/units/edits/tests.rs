use std::sync::Arc;

use toolbox_core::ChangeSet;
use toolbox_core::features::packages::queue::{Refusal, toggle};
use toolbox_core::features::services::ControlRefusal;
use toolbox_plan::{PackageName, Toggle, UnitName, UnitOperation, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::packages::{PackageGraph, UnitOwners};
use toolbox_state::parts::InstalledPackages;
use toolbox_state::services::{ActiveState, FileState, Reload, UnitInfo};

use crate::command::{AppCommand, ServiceCommand};
use crate::page_service::{Answer, Handled, Owner, PageService as _, PlanOwner as _};
use crate::units::{UnitListing, UnitLists, Units, UnitsProblem};

fn sshd() -> UnitName {
    UnitName::new("sshd.service").unwrap()
}

/// sshd listed in both scopes with `file_state`.
fn listed(file_state: FileState) -> Units {
    let sshd = UnitInfo {
        name: sshd(),
        description: toolbox_text::plain(""),
        active: ActiveState::Inactive,
        sub_state: "dead".to_owned(),
        file_state,
        reload: Reload::Unknown,
        file: None,
    };

    let listing = UnitListing::Loaded(Arc::new(vec![sshd]));
    Units::showing(UnitLists {
        system: listing.clone(),
        user: listing,
    })
}

fn enable() -> AppCommand {
    AppCommand::Service(ServiceCommand::Enable {
        scope: UnitScope::System,
        unit: sshd(),
        on: Toggle::On,
    })
}

fn mask(on: Toggle) -> AppCommand {
    AppCommand::Service(ServiceCommand::Mask {
        scope: UnitScope::System,
        unit: sshd(),
        on,
    })
}

/// The queue `handled` leaves, which started empty.
fn queue_of(handled: &Handled) -> ChangeSet {
    handled.queued().cloned().unwrap_or_default()
}

/// The banner names the package whose removal waits.
#[test]
fn a_service_of_a_package_that_goes_is_not_queued() {
    let openssh = PackageName::new("openssh").unwrap();
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages([openssh.clone()].into()));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(UnitOwners {
        system: [(sshd(), openssh.clone())].into(),
        ..UnitOwners::default()
    });

    let mut changes = ChangeSet::default();
    toggle(&openssh, Toggle::Off, &snapshot, &mut changes).unwrap();
    let mut units = listed(FileState::Disabled);
    let handled = units.handle(&enable(), &changes, &snapshot);

    assert!(handled.queued().is_none());
    assert_eq!(
        units.problem(),
        Some(&UnitsProblem::Package(Refusal::OwnerLeaving.of(&openssh)))
    );
}

#[test]
fn a_boot_wish_is_queued() {
    let handled =
        listed(FileState::Disabled).handle(&enable(), &ChangeSet::default(), &Snapshot::default());

    assert!(handled.is_taken());
    assert!(handled.queued().is_some_and(|edit| edit.len() == 1));
}

#[test]
fn a_mask_is_queued() {
    let command = AppCommand::Service(ServiceCommand::Mask {
        scope: UnitScope::User,
        unit: sshd(),
        on: Toggle::On,
    });

    let handled =
        listed(FileState::Disabled).handle(&command, &ChangeSet::default(), &Snapshot::default());

    assert!(handled.is_taken());
    assert!(handled.queued().is_some_and(|edit| edit.len() == 1));
}

/// The page shows Masked in place of the switch once the mask is queued,
/// so a click from before is refused as the command line refuses it.
#[test]
fn a_boot_wish_for_a_unit_with_its_mask_queued_is_refused_and_queues_nothing() {
    let mut units = listed(FileState::Disabled);
    let snapshot = Snapshot::default();
    let masked = queue_of(&units.handle(&mask(Toggle::On), &ChangeSet::default(), &snapshot));

    let handled = units.handle(&enable(), &masked, &snapshot);

    assert!(handled.is_taken());
    assert!(handled.queued().is_none());
    assert_eq!(
        units.problem(),
        Some(&UnitsProblem::Refused(ControlRefusal::MaskedAtBoot))
    );
}

#[test]
fn a_boot_wish_for_a_masked_unit_with_its_unmask_queued_is_queued() {
    let mut units = listed(FileState::Masked);
    let snapshot = Snapshot::default();
    let unmasked = queue_of(&units.handle(&mask(Toggle::Off), &ChangeSet::default(), &snapshot));

    let handled = units.handle(&enable(), &unmasked, &snapshot);

    assert!(handled.queued().is_some_and(|edit| edit.len() == 2));
    assert_eq!(units.problem(), None);
}

/// A unit the last list lacks has no row to click, and no facts to judge
/// a wish by.
#[test]
fn a_wish_for_an_unlisted_unit_queues_nothing_and_says_so() {
    let mut units = Units::default();

    let handled = units.handle(&enable(), &ChangeSet::default(), &Snapshot::default());

    assert!(handled.is_taken());
    assert!(handled.queued().is_none());
    assert_eq!(units.problem(), Some(&UnitsProblem::NotListed(sshd())));
}

fn start() -> AppCommand {
    AppCommand::Service(ServiceCommand::Control {
        scope: UnitScope::System,
        unit: sshd(),
        operation: UnitOperation::Start,
    })
}

/// A run that did not start is no matter of the queue, so its banner stays.
#[test]
fn a_boot_wish_refused_for_a_queued_mask_goes_with_the_mask() {
    let mut units = listed(FileState::Disabled);
    let snapshot = Snapshot::default();
    let masked = queue_of(&units.handle(&mask(Toggle::On), &ChangeSet::default(), &snapshot));
    units.handle(&enable(), &masked, &snapshot);

    units.recheck(&masked, &snapshot);
    assert!(units.problem().is_some());

    units.recheck(&ChangeSet::default(), &snapshot);
    assert_eq!(units.problem(), None);

    units.set_problem(Some(UnitsProblem::Busy));
    units.recheck(&ChangeSet::default(), &snapshot);
    assert_eq!(units.problem(), Some(&UnitsProblem::Busy));
}

#[test]
fn a_control_runs_at_once_and_a_refused_run_says_so() {
    let command = AppCommand::Service(ServiceCommand::Control {
        scope: UnitScope::System,
        unit: sshd(),
        operation: UnitOperation::Restart,
    });

    let mut units = Units::default();
    let handled = units.handle(&command, &ChangeSet::default(), &Snapshot::default());

    assert!(runs(&handled));
    assert_eq!(units.problem(), None);

    units.plan_refused();

    assert_eq!(units.problem(), Some(&UnitsProblem::Busy));
}

fn runs(handled: &Handled) -> bool {
    matches!(
        handled.asked(),
        [AppCommand::Answer(Answer::Run(run))] if run.owner == Owner::Units
    )
}

/// A control runs at once, past the queue, so the mask systemd has now
/// judges it: a queued unmask does not let a masked unit start yet.
#[test]
fn a_start_of_a_unit_masked_now_is_refused_even_with_its_unmask_queued() {
    let mut units = listed(FileState::Masked);
    let snapshot = Snapshot::default();
    let unmasked = queue_of(&units.handle(&mask(Toggle::Off), &ChangeSet::default(), &snapshot));

    let handled = units.handle(&start(), &unmasked, &snapshot);

    assert!(handled.is_taken());
    assert!(handled.queued().is_none());
    assert_eq!(
        units.problem(),
        Some(&UnitsProblem::Refused(ControlRefusal::Masked))
    );
}

#[test]
fn a_start_of_a_unit_unmasked_now_runs_even_with_its_mask_queued() {
    let mut units = listed(FileState::Disabled);
    let snapshot = Snapshot::default();
    let masked = queue_of(&units.handle(&mask(Toggle::On), &ChangeSet::default(), &snapshot));

    let handled = units.handle(&start(), &masked, &snapshot);

    assert!(runs(&handled));
    assert_eq!(units.problem(), None);
}

/// Without the task nothing is listed, but the click is the service's.
#[test]
fn a_refresh_is_the_services() {
    let command = AppCommand::Service(ServiceCommand::Refresh(UnitScope::User));

    let handled = Units::default().handle(&command, &ChangeSet::default(), &Snapshot::default());

    assert!(handled.is_taken());
    assert!(handled.queued().is_none());
}
