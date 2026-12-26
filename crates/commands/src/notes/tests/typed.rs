//! A change that runs now wants the same typed as one from the queue.

use std::path::Path;

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::Typed;
use toolbox_core::testing::features::packages::installing;
use toolbox_plan::{Plan, Toggle};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::parts::{EnabledUnits, InstalledPackages};

use super::super::{Notes, Queued};
use crate::act::toggle_pages;
use crate::apply::{ToRun, carry_out};
use crate::change::{Switches, toggle};
use crate::out::OutputSettings;
use crate::queue::queueable;
use crate::testing::{Ends, FakeSystem, command, terminal, under_json};

fn running_network_manager() -> Snapshot {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages(
        ["networkmanager".parse().unwrap()].into(),
    ));
    system.insert(EnabledUnits(
        ["NetworkManager.service".parse().unwrap()].into(),
    ));
    system
}

/// `toggle off enabled-networkmanager`, up to its question.
fn off() -> ToRun {
    let catalogs =
        Catalogs::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog"));

    let pages = toggle_pages(&catalogs);
    let snapshot = running_network_manager();
    let switches = Switches {
        catalogs: &pages,
        desktops: &[],
    };

    let queued = toggle(switches, "enabled-networkmanager", Toggle::Off, &snapshot);
    let command = command(&["toggle", "off", "enabled-networkmanager"]);
    let notes = Notes {
        pages: &pages,
        snapshot: &snapshot,
        system: &FakeSystem::default(),
    };

    notes
        .planned(
            &queueable(&command).unwrap(),
            queued,
            OutputSettings::default(),
        )
        .unwrap()
}

#[test]
fn a_switch_that_stops_the_network_declines_a_plain_yes() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut prompt = terminal(&["y"]);
    let (exit, _, _) = under_json(|out| {
        carry_out(
            off(),
            Confirm::default(),
            runtime.handle(),
            Ends::launcher(),
            &mut prompt,
            out,
        )
    });

    assert_eq!(exit, Exit::Declined);
    assert!(
        prompt.asked()[0].ends_with("Type NetworkManager.service to go on: "),
        "{:?}",
        prompt.asked()
    );
}

/// A home that goes wants its user's name, whatever else the queue holds.
#[test]
fn a_removed_home_wants_the_name_of_its_user() {
    let command = command(&["users", "remove", "guest", "--delete-home"]);
    let to_run = Notes::new(&Snapshot::default(), &FakeSystem::default())
        .planned(
            &queueable(&command).unwrap(),
            Ok(Queued(installing(&["firefox"]))),
            OutputSettings::default(),
        )
        .unwrap();

    assert_eq!(to_run.typed, Some(Typed::removal("guest")));
}

#[test]
fn a_plan_no_queue_made_takes_a_plain_yes() {
    assert_eq!(ToRun::from(Plan::new([])).typed, None);
}
