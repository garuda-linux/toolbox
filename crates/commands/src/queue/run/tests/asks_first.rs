//! `queue apply` of a queue that would stop what the session lives on.

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks};
use toolbox_core::testing::Queue as _;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::super::{Ports, carry_out};
use crate::testing::{Ends, JSON, JSON_YES, Scripted, terminal, under_json, without_terminal};

const YES: Confirm = Confirm {
    yes: true,
    dry_run: false,
    json: false,
};

fn masking(unit: &str) -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnitMasks>(unit.parse().unwrap(), Toggle::On, &Snapshot::default());
    changes
}

fn switching_off(unit: &str) -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnits>(unit.parse().unwrap(), Toggle::Off, &Snapshot::default());
    changes
}

/// Whether the run of `changes` started, and its exit.
fn started(changes: &ChangeSet, confirm: Confirm, prompt: &mut Scripted) -> (bool, Exit) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut started = false;
    let (exit, _, _) = under_json(|out| {
        carry_out(
            changes,
            confirm,
            Ports {
                runtime: runtime.handle(),
                launcher: Ends::launcher(),
                prompt,
            },
            out,
            || started = true,
        )
        .exit
    });

    (started, exit)
}

#[test]
fn a_forged_queue_runs_only_with_the_name_typed() {
    for (forged, unit) in [
        (
            masking("systemd-logind.service"),
            "systemd-logind.service\n",
        ),
        (switching_off("sddm.service"), "sddm.service\n"),
    ] {
        let mut yes = terminal(&["y"]);
        let refused = started(&forged, Confirm::default(), &mut yes);
        assert_eq!(refused, (false, Exit::Declined));

        let mut typed = terminal(&[unit]);
        assert!(started(&forged, Confirm::default(), &mut typed).0);

        let question = &typed.asked()[0];
        let name = unit.trim();
        assert!(
            question.starts_with(&format!("Your session needs {name}. Without it,")),
            "{question}"
        );
        assert!(
            question.ends_with(&format!("Type {name} to go on: ")),
            "{question}"
        );
    }
}

/// As `services mask` of the unit with the same flags.
#[test]
fn a_run_nobody_can_answer_needs_yes() {
    let queue = masking("systemd-logind.service");
    let ran = |confirm| started(&queue, confirm, &mut without_terminal());

    assert_eq!(ran(Confirm::default()), (false, Exit::NeedsYes));
    assert_eq!(ran(JSON), (false, Exit::NeedsYes));
    assert!(ran(YES).0);
    assert!(ran(JSON_YES).0);
}

#[test]
fn one_question_wants_the_name_of_every_unit_once() {
    let mut queue = masking("systemd-logind.service");
    let system = Snapshot::default();
    queue.want::<SystemUnits>("sddm.service".parse().unwrap(), Toggle::Off, &system);
    queue.want::<UserUnitMasks>("sddm.service".parse().unwrap(), Toggle::On, &system);
    queue.want::<SystemUnits>("cups.service".parse().unwrap(), Toggle::Off, &system);

    let mut one = terminal(&["sddm.service"]);
    assert_eq!(
        started(&queue, Confirm::default(), &mut one),
        (false, Exit::Declined)
    );

    let mut both = terminal(&["sddm.service systemd-logind.service"]);
    assert!(started(&queue, Confirm::default(), &mut both).0);
    assert!(
        both.asked()[0]
            .starts_with("Your session needs sddm.service, systemd-logind.service. Without them,"),
        "{}",
        both.asked()[0]
    );
}

#[test]
fn a_queue_that_stops_nothing_of_the_session_takes_a_plain_yes() {
    let queue = masking("cups.service");

    assert!(started(&queue, Confirm::default(), &mut terminal(&["y"])).0);
}
