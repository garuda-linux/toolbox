mod flood;
mod focus;
mod header;
mod hidden_queue;
mod mirror;
mod narrow;
mod older_app;
mod others;
mod quit;
mod removal;
mod settle;

use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::process::Command as Process;
use tokio::runtime::{Handle, Runtime};
use toolbox_core::ChangeSet;
use toolbox_gui::snapshot::{self, SnapshotHandle};
use toolbox_gui::testing::PATIENCE;
use toolbox_gui::{App, SessionPorts, Setup, SystemPorts};
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Mode, Outcome, encode};
use toolbox_services::apply::{self, Launcher};
use toolbox_services::queue::Queue;
use toolbox_state::Snapshot;
use toolbox_state::parts::InstalledPackages;
use toolbox_system::Notifier;
use toolbox_system::testing::notify::Recorder;

use self::settle::{Gate, SETTLE};
pub use self::settle::{unfocus, wait_for};
use crate::common::{HEIGHT, installing, packages, window};

/// pacman asks for a provider of java-runtime, takes the default and
/// asks to proceed, captured through a PTY.
pub const PACMAN_INSTALL: &str = toolbox_pty::testing::PACMAN_PROVIDER_TXT;

/// The package the install in [`PACMAN_INSTALL`] was asked for.
pub const JAVA: &[&str] = &["java-runtime"];

/// A package queued where the fake helper prints nothing.
const FIREFOX: &[&str] = &["firefox"];

pub struct FakeLauncher(pub String);

impl Launcher for FakeLauncher {
    fn command(&self) -> Process {
        let mut command = Process::new("sh");
        command.arg("-c").arg(&self.0);
        command
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }
}

/// The fake helper: it reads the plan, then prints `events`. A quote in
/// real output, such as pacman's round a file name, ends the shell's
/// quoting and is put back as an escaped one.
fn script(events: &[Event]) -> String {
    let lines: String = events.iter().map(|event| encode(event).unwrap()).collect();
    let quoted = lines.replace('\'', r"'\''");
    format!("read request; printf '%s' '{quoted}'")
}

fn finished_script(outcome: Outcome) -> String {
    let step = StepId::new(1);
    let events = [
        Event::Accepted,
        Event::Started { step },
        Event::Finished { step, outcome },
        Event::Done,
    ];

    script(&events)
}

pub fn silent_script() -> String {
    finished_script(Outcome::Succeeded)
}

/// The step prints pacman's install of a Java runtime as a PTY captured
/// it, then succeeds.
pub fn succeeding_script() -> String {
    let step = StepId::new(1);
    let events = [
        Event::Accepted,
        Event::Started { step },
        Event::Output {
            step,
            data: PACMAN_INSTALL.to_owned(),
        },
        Event::Finished {
            step,
            outcome: Outcome::Succeeded,
        },
        Event::Done,
    ];

    script(&events)
}

/// `queued` waits for Apply. The runtime runs the service, so the caller
/// keeps it as long as the harness.
pub fn app(script: String, queued: &'static [&'static str]) -> (Harness<'static, App>, Runtime) {
    app_with(script, queued, None, false)
}

/// As [`app`], with `queued` installed in the read after the run.
pub fn installing_app(
    script: String,
    queued: &'static [&'static str],
) -> (Harness<'static, App>, Runtime) {
    app_with(script, queued, None, true)
}

/// Reads nothing installed first and `names` after the run.
pub fn installed_after_the_run(
    handle: &Handle,
    ctx: &egui::Context,
    names: &'static [&'static str],
) -> SnapshotHandle {
    let read = AtomicUsize::new(0);
    let probe = move || {
        let mut system = Snapshot::default();
        if read.fetch_add(1, Ordering::SeqCst) > 0 {
            system.insert(InstalledPackages(packages(names)));
        }

        (system, Vec::new())
    };

    snapshot::spawn(handle, toolbox_gui::waking::repaint(ctx.clone()), probe)
}

fn app_with(
    script: String,
    queued: &'static [&'static str],
    notifier: Option<Arc<dyn Notifier>>,
    reads: bool,
) -> (Harness<'static, App>, Runtime) {
    launch_queued(
        script,
        installing(queued),
        notifier,
        reads.then_some(queued),
    )
}

/// As [`app`], with `changes` waiting for Apply.
pub fn queued_app(script: String, changes: ChangeSet) -> (Harness<'static, App>, Runtime) {
    launch_queued(script, changes, None, None)
}

fn launch_queued(
    script: String,
    changes: ChangeSet,
    notifier: Option<Arc<dyn Notifier>>,
    installed: Option<&'static [&'static str]>,
) -> (Harness<'static, App>, Runtime) {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();

    let mut harness = window(HEIGHT).build_eframe(move |cc| {
        let launcher = Arc::new(FakeLauncher(script));
        let setup = Setup {
            queue: Queue::in_memory(changes),
            apply: Some(apply::spawn(
                &handle,
                toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                launcher,
            )),
            system: SystemPorts {
                snapshot: installed
                    .map(|names| installed_after_the_run(&handle, &cc.egui_ctx, names)),
                ..SystemPorts::default()
            },
            session: SessionPorts {
                notifier,
                ..SessionPorts::default()
            },
            ..Setup::default()
        };

        App::new(cc, setup)
    });

    harness.run();
    (harness, runtime)
}

#[test]
fn apply_opens_the_console_and_shows_the_outcome() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    assert!(harness.query_by_label("Console").is_none());

    harness.get_by_label("Apply").click();
    harness.step();

    wait_for(&mut harness, "All changes applied");
    assert!(harness.query_by_label("Done").is_some());
    assert!(harness.query_by_label("Console output").is_some());
}

#[test]
fn ctrl_enter_applies_too() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.step();

    wait_for(&mut harness, "All changes applied");
}

#[test]
fn a_dismissed_password_dialog_is_told_in_words() {
    let (mut harness, _runtime) = app("exit 126".to_owned(), FIREFOX);

    harness.get_by_label("Apply").click();
    harness.step();

    wait_for(
        &mut harness,
        "The password dialog was closed. Nothing was changed.",
    );
    assert!(
        harness
            .query_by_label("The changes could not be applied")
            .is_some()
    );
}

#[test]
fn a_failed_step_shows_its_exit_code() {
    let failed = Outcome::Failed {
        cause: toolbox_plan::protocol::Failure::ExitCode { code: 1_i32 },
        cleanup_failed: Vec::new(),
    };

    let (mut harness, _runtime) = app(format!("{}; exit 1", finished_script(failed)), FIREFOX);

    harness.get_by_label("Apply").click();
    harness.step();

    wait_for(&mut harness, "Failed (exit code 1)");
}

#[test]
fn a_run_that_ends_in_the_background_is_notified() {
    let (notifier, shown) = Recorder::pair();
    let (mut harness, _runtime) = app_with(succeeding_script(), JAVA, Some(notifier), false);

    harness.input_mut().focused = false;
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "All changes applied");

    let notification = shown.try_recv().unwrap();
    assert_eq!(notification.summary, "Changes applied");
    assert_eq!(
        notification.body,
        "Garuda Toolbox finished applying your changes."
    );
}

#[test]
fn a_run_watched_in_the_window_is_not_notified() {
    let (notifier, shown) = Recorder::pair();
    let (mut harness, _runtime) = app_with(succeeding_script(), JAVA, Some(notifier), false);

    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "All changes applied");

    shown.try_recv().unwrap_err();
}

#[test]
fn a_run_that_ends_behind_a_hidden_console_leaves_a_note() {
    let gate = Gate::new();
    let (mut harness, _runtime) = app(gate.hold(&succeeding_script()), JAVA);

    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "Hide the Console");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    crate::system::step_until(&mut harness, "the Console to hide", |harness| {
        harness.query_by_label("Hide the Console").is_none()
    });
    gate.open();

    wait_for(&mut harness, "Your changes were applied.");
    assert!(harness.query_by_label("All changes applied").is_none());
}

#[test]
fn a_run_watched_in_the_console_leaves_no_note() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);

    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "All changes applied");

    assert!(
        harness
            .query_by_label("Your changes were applied.")
            .is_none()
    );
}

#[test]
fn a_running_plan_is_named_once_in_the_header() {
    let gate = Gate::new();
    let (mut harness, _runtime) = app(gate.hold(&succeeding_script()), JAVA);

    harness.get_by_label("Apply").click();
    let start = Instant::now();
    while harness
        .query_all_by_label("Applying changes…")
        .next()
        .is_none()
    {
        assert!(start.elapsed() < PATIENCE, "the run never showed");
        harness.step();
    }

    harness.run_steps(SETTLE);

    assert_eq!(harness.query_all_by_label("Applying changes…").count(), 1);
}

pub fn idle_script() -> String {
    finished_script(Outcome::Skipped)
}

#[test]
fn a_run_where_no_step_had_work_is_not_called_applied() {
    let (mut harness, _runtime) = app(idle_script(), FIREFOX);

    harness.get_by_label("Apply").click();
    harness.step();

    wait_for(&mut harness, "Nothing needed to change");
    assert!(harness.query_by_label("All changes applied").is_none());
}
