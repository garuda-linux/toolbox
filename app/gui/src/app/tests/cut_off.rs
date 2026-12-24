//! Stop in a step that installs packages names them, as pacman may list
//! them as installed although their setup was cut off.

use toolbox_core::features::console::StepKind;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Area, PackageName, Plan, PlannedAction, RootAction, StepId, TargetList};

use super::{finished, launch};
use crate::app::Setup;
use crate::apply::{ApplyHandle, Listed, PlanId, Report};
use crate::waking::Wake;

const FIRST: StepId = StepId::new(1);
const INSTALL: StepId = StepId::new(2);

/// The notes after a refresh of the keyring and an install of `names`
/// reported `events`.
fn told(names: &[&str], events: &[Event]) -> Vec<String> {
    let names = names.iter().map(|name| PackageName::new(*name).unwrap());
    let packages = TargetList::new(names).unwrap();
    let plan = Plan::new(
        [
            RootAction::RefreshKeyring,
            RootAction::InstallPackages { packages },
        ]
        .map(PlannedAction::Root),
    );

    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        ..Setup::default()
    });

    harness.state_mut().run_at_once(plan).unwrap();
    reports.send(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: [FIRST, INSTALL]
            .map(|id| Listed {
                id,
                commands: Vec::new(),
                kind: StepKind::Plain,
                label: "",
                area: Area::Packages,
            })
            .to_vec(),
    });

    for event in events {
        reports.send(Report::Step(event.clone()));
    }

    reports.send(finished(false));
    harness.run_steps(10);
    let notes = harness.state().toasts.texts();
    notes.into_iter().map(ToString::to_string).collect()
}

fn cancelled(step: StepId) -> Event {
    Event::Finished {
        step,
        outcome: Outcome::Cancelled,
    }
}

#[test]
fn a_stopped_install_names_its_packages() {
    let events = [Event::Started { step: INSTALL }, cancelled(INSTALL)];

    assert_eq!(
        told(&["figlet"], &events),
        [
            "The installation was stopped, so the setup of figlet may be incomplete. \
             Install again in a terminal to repair that: sudo pacman -S figlet"
        ]
    );
    assert_eq!(
        told(&["figlet", "cowsay"], &events),
        [
            "The installation was stopped, so the setup of cowsay, figlet may be incomplete. \
             Install again in a terminal to repair that: sudo pacman -S cowsay figlet"
        ]
    );
}

#[test]
fn a_run_stopped_before_the_install_names_nothing() {
    let earlier = [Event::Started { step: FIRST }, cancelled(FIRST)];
    let unstarted = [cancelled(INSTALL)];

    assert_eq!(told(&["figlet"], &earlier), Vec::<String>::new());
    assert_eq!(told(&["figlet"], &unstarted), Vec::<String>::new());
}
