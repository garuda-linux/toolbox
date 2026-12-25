use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::set_loader;
use toolbox_plan::sdboot::LoaderSetting;
use toolbox_plan::{Plan, PlannedAction, RootAction, StepId};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::boot::BootLoader;
use toolbox_state::probes::FailedProbes;

use super::{done_actions, empty, held_alone, runnable, settled, settles};
use crate::apply::Ended;
use crate::interrupt;
use crate::out::{Out, OutputSettings};
use crate::queue::store::StoreError;
use crate::queue::tests::Kept;
use crate::queue::{Context, Failed, ready};
use crate::testing::{JSON_YES, NoAur, under_json};

fn ended(exit: Exit, succeeded: &[u32]) -> Ended {
    Ended {
        exit,
        pkexec_could_not_ask: None,
        succeeded: succeeded.iter().copied().map(StepId::new).collect(),
        skipped: Vec::new(),
        started: Vec::new(),
        cancelled: None,
    }
}

fn full() -> Failed {
    Failed::Store(StoreError::File {
        path: "/state/changes.json".into(),
        error: std::sync::Arc::new(std::io::Error::other("no space left")),
    })
}

/// A no at the question before the plan ran nothing, so the queue stays as
/// it is.
#[test]
fn a_declined_plan_that_ran_nothing_settles_nothing() {
    assert!(!settles(false, &ended(Exit::Declined, &[])));
    assert!(!settles(false, &ended(Exit::NeedsYes, &[])));
}

/// A no at the review of an AUR build also ends as declined, after the
/// steps before it ran. Those are settled, or a one-off task would run
/// again with the next apply.
#[test]
fn a_declined_review_settles_the_steps_that_ran_before_it() {
    assert!(settles(false, &ended(Exit::Declined, &[1])));
}

#[test]
fn a_dry_run_settles_nothing() {
    assert!(!settles(true, &ended(Exit::Success, &[1])));
}

#[test]
fn a_run_that_failed_or_was_interrupted_is_settled() {
    assert!(settles(false, &ended(Exit::Failure, &[])));
    assert!(settles(false, &ended(Exit::Interrupted, &[1])));
}

#[test]
fn a_step_that_found_nothing_to_do_is_done() {
    let orphans = PlannedAction::Root(RootAction::RemoveOrphans);
    let cache = PlannedAction::Root(RootAction::CleanPackageCache);
    let keyring = PlannedAction::Root(RootAction::RefreshKeyring);
    let plan = Plan::new(vec![orphans.clone(), cache.clone(), keyring]);
    let ended = Ended {
        skipped: vec![StepId::new(1)],
        started: vec![StepId::new(1), StepId::new(2), StepId::new(3)],
        ..ended(Exit::Failure, &[2])
    };

    assert_eq!(done_actions(&plan, &ended), [orphans, cache]);
}

#[test]
fn a_run_that_worked_fails_when_the_queue_cannot_be_settled() {
    let (exit, _, _) = under_json(|out| settled(Exit::Success, Err(full()), out));

    assert_eq!(exit, Exit::Failure);
}

#[test]
fn a_failed_run_keeps_its_exit_when_the_queue_cannot_be_settled() {
    let (exit, _, _) = under_json(|out| settled(Exit::Interrupted, Err(full()), out));

    assert_eq!(exit, Exit::Interrupted);
}

/// A queue with no change in it is not a system that is as asked already,
/// which is what a queue of changes the system met meanwhile says.
#[test]
fn an_empty_queue_says_the_queue_is_empty() {
    let mut stdout = Vec::new();
    let mut out = Out::new(&mut stdout, OutputSettings::default());

    let exit = empty(Confirm::default(), &mut out);
    drop(out);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        String::from_utf8(stdout).unwrap(),
        "Nothing to do: the queue is empty.\n"
    );
}

#[test]
fn an_empty_queue_under_json_is_the_nothing_to_do_of_a_change() {
    let (exit, stdout, _) = under_json(|out| empty(JSON_YES, out));

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        stdout,
        format!(
            "{}{}",
            crate::apply::plan_line(&[]),
            crate::apply::done_line(true)
        )
    );
}

#[test]
fn a_signal_while_the_queue_is_read_runs_nothing() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    interrupt::listen(runtime.handle()).press();
    let mut queued = ChangeSet::default();
    let timeout = LoaderSetting::Timeout(None);
    set_loader(timeout, &mut queued, &Snapshot::default()).unwrap();

    let mut system = Snapshot::default();
    system.insert(FailedProbes::default());
    system.insert(BootLoader::SystemdBoot);

    let context = Context {
        store: &Kept::new(&[]),
        catalogs: &Catalogs::default(),
        system: &system,
        runtime: &runtime,
        aur: &NoAur,
    };

    let (ran, _, _) = under_json(|out| {
        let reads = ready::HelperReads {
            settings: out.settings(),
            aur: &NoAur,
        };

        runnable(queued, &context, &reads, JSON_YES, out)
    });

    assert_eq!(ran.map(|changes| changes.len()), Err(Exit::Interrupted));
}

/// The window may close before the queue is opened again, and an apply
/// would then run beside another change.
#[test]
fn an_apply_of_the_windows_queue_ends_before_it_holds_the_run() {
    let mut store = Kept::new(&["firefox"]);
    store.window = true;

    let (held, stdout, kept) =
        under_json(|out| held_alone(&store, |_settings| panic!("held the run"), out));

    assert_eq!(held.map(drop), Err(Exit::Unavailable));
    assert_eq!(stdout, "");
    assert_eq!(
        serde_json::to_string(&kept).unwrap(),
        r#"[{"message":"the window holds the queue, so only the window applies it","hint":"apply it in the window, or close the window"}]"#
    );
}
