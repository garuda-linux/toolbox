mod asks_first;

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_core::features::boot::set_loader;
use toolbox_core::{ChangeSet, Outcome, StepEnd, planned};
use toolbox_instance::bus::queue::Refusal;
use toolbox_plan::sdboot::LoaderSetting;
use toolbox_plan::{Plan, PlannedAction, RootAction, StepId};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::boot::BootLoader;
use toolbox_state::probes::FailedProbes;

use super::{done_actions, empty, held_alone, mark, runnable, settled};
use crate::apply::Ended;
use crate::interrupt;
use crate::out::{Out, OutputSettings};
use crate::queue::store::{Store as _, StoreError};
use crate::queue::tests::Kept;
use crate::queue::tests::updater::{only_pacman, saved_update};
use crate::queue::{Context, Failed, ready, restore, settle};
use crate::testing::{JSON_DRY, JSON_YES, NoAur, under_json};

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

fn outcomes(store: &Kept) -> Vec<Outcome> {
    let saved = store.saved().unwrap();
    let outcomes = saved.changes.iter().map(|change| change.outcome);
    outcomes.collect()
}

/// The command is killed between two steps, so only this write tells.
#[test]
fn the_file_says_started_before_the_run() {
    let kept = Kept::new(&["firefox"]);
    let (_, owners) = planned(&restore(&kept.saved().unwrap(), &Snapshot::default()));

    let earlier = mark(&kept, &owners, OutputSettings::default());

    assert_eq!(outcomes(&kept), [Outcome::Started]);
    assert!(!earlier.views()[0].outcome.is_started());
}

/// A declined password, after a run of before that was cut off or not.
#[test]
fn a_run_whose_steps_never_ran_leaves_the_queue_as_it_was() {
    let kept = Kept::new(&["firefox"]);
    let (_, owners) = planned(&restore(&kept.saved().unwrap(), &Snapshot::default()));
    let after = Snapshot::default();
    let never = |_| StepEnd::NeverRan;

    let earlier = mark(&kept, &owners, OutputSettings::default());
    settle(&kept, &after, (&owners, &earlier), never, &[]).unwrap();
    assert!(outcomes(&kept)[0].is_unsaved());

    mark(&kept, &owners, OutputSettings::default());
    let cut = mark(&kept, &owners, OutputSettings::default());
    settle(&kept, &after, (&owners, &cut), never, &[]).unwrap();
    assert_eq!(outcomes(&kept), [Outcome::Started]);
}

/// The run goes on with a warning, so a broken state folder keeps no system
/// from its repair.
#[test]
fn a_queue_that_takes_no_mark_is_told_as_it_was() {
    let mut kept = Kept::new(&["firefox"]);
    kept.refusal = Some(Refusal::Busy);
    let (_, owners) = planned(&restore(&kept.saved().unwrap(), &Snapshot::default()));

    let earlier = mark(&kept, &owners, OutputSettings::default());

    assert_eq!(earlier.len(), 1);
    assert!(outcomes(&kept)[0].is_unsaved());
}

/// What [`runnable`] gives for the update of [`saved_update`] once only
/// pacman is left.
fn update_with_pacman(store: &Kept, confirm: Confirm) -> Result<ChangeSet, Exit> {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let system = only_pacman();
    let context = Context {
        store,
        catalogs: &Catalogs::default(),
        system: &system,
        runtime: &runtime,
        aur: &NoAur,
    };

    let restored = restore(&store.saved().unwrap(), &system);
    let (ran, _, _) = under_json(|out| {
        let reads = ready::HelperReads {
            settings: out.settings(),
            aur: &NoAur,
        };

        runnable(restored, &context, &reads, confirm, out)
    });

    ran
}

#[test]
fn a_dry_run_leaves_the_program_of_the_update_in_the_file() {
    let store = saved_update();
    let before = store.saved().unwrap();

    let ran = update_with_pacman(&store, JSON_DRY).unwrap();

    assert_ne!(ran.to_saved().changes, before.changes);
    assert_eq!(store.saved().unwrap(), before);
}

/// As with the marks, a broken state folder keeps no system from its update.
#[test]
fn an_update_runs_though_the_file_cannot_take_its_program() {
    let mut store = saved_update();
    store.refusal = Some(Refusal::Busy);

    let ran = update_with_pacman(&store, JSON_YES);

    assert_eq!(ran.map(|changes| changes.len()), Ok(1));
}

/// The file named garuda-update, the run was pacman's.
#[test]
fn an_update_that_ran_with_another_program_leaves_the_file() {
    let store = saved_update();
    let system = only_pacman();
    let ran = update_with_pacman(&store, JSON_YES).unwrap();
    let (plan, owners) = planned(&ran);
    let earlier = mark(&store, &owners, OutputSettings::default());
    let done: Vec<PlannedAction> = plan
        .steps()
        .iter()
        .map(|step| step.action.clone())
        .collect();

    settle(
        &store,
        &system,
        (&owners, &earlier),
        |_| StepEnd::Well,
        &done,
    )
    .unwrap();

    assert_eq!(store.saved().unwrap().changes, []);
}
