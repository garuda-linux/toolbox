use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_plan::{Mirrorlist, Plan, PlannedAction, RootAction, SAMPLE_MIRRORS};
use toolbox_system::mirrors::{MirrorRanking, RankError};

use super::steps;
use crate::out::{Out, OutputSettings};
use crate::{interrupt, ports};

/// The list `rate-mirrors` saved for Chaotic-AUR.
const RANKED: &str = toolbox_plan::testing::mirrorlist::RATE_MIRRORS_CHAOTIC;

struct Ranked;

impl MirrorRanking for Ranked {
    fn rank(&self, _cancel: &Arc<AtomicBool>) -> Result<Mirrorlist, RankError> {
        Ok(Mirrorlist::new(RANKED.to_owned()).unwrap())
    }
}

struct Offline;

impl MirrorRanking for Offline {
    fn rank(&self, _cancel: &Arc<AtomicBool>) -> Result<Mirrorlist, RankError> {
        Err(RankError::Failed(
            "exit status: 1: no mirror answered".to_owned(),
        ))
    }
}

/// Ctrl+C comes while it ranks. It ends once `cancel` is set, or with a
/// list after `within`.
struct Pressed {
    presses: Arc<interrupt::Presses>,
    within: Duration,
}

impl MirrorRanking for Pressed {
    fn rank(&self, cancel: &Arc<AtomicBool>) -> Result<Mirrorlist, RankError> {
        self.presses.press();
        let started = Instant::now();

        while started.elapsed() < self.within {
            if cancel.load(Ordering::Relaxed) {
                return Err(RankError::Cancelled);
            }

            std::thread::sleep(Duration::from_millis(5));
        }

        Ranked.rank(cancel)
    }
}

fn kinds(plans: &[Plan]) -> Vec<&'static str> {
    plans
        .iter()
        .flat_map(Plan::steps)
        .map(|step| match &step.action {
            PlannedAction::Root(RootAction::InstallPackages { packages: _ }) => "install-packages",
            PlannedAction::Root(RootAction::InstallMirrorlist { mirrorlist: _ }) => {
                "install-mirrorlist"
            }
            PlannedAction::Root(_) | PlannedAction::User(_) => "other",
        })
        .collect()
}

fn ranked_with(
    installed: bool,
    confirm: Confirm,
    ranking: &dyn MirrorRanking,
) -> (Exit, Vec<Plan>) {
    let mut sink = Vec::new();
    let mut out = Out::new(&mut sink, OutputSettings::default());
    let mut plans = Vec::new();

    let exit = steps(installed, confirm, ranking, &mut out, |plan, _out| {
        plans.push(plan);
        Exit::Success
    });

    (exit, plans)
}

#[test]
fn the_ranked_list_is_installed_as_root() {
    let (exit, plans) = ranked_with(true, Confirm::default(), &Ranked);

    assert_eq!(exit, Exit::Success);
    assert_eq!(kinds(&plans), ["install-mirrorlist"]);
}

/// As the window: without `rate-mirrors` its package comes first.
#[test]
fn a_missing_ranking_tool_is_installed_first() {
    let (exit, plans) = ranked_with(false, Confirm::default(), &Ranked);

    assert_eq!(exit, Exit::Success);
    assert_eq!(kinds(&plans), ["install-packages", "install-mirrorlist"]);
}

/// A dry run cannot rank with a tool it did not install.
#[test]
fn a_dry_run_without_the_tool_stops_after_its_install() {
    let confirm = Confirm {
        dry_run: true,
        ..Confirm::default()
    };

    let (_, plans) = ranked_with(false, confirm, &Ranked);

    assert_eq!(kinds(&plans), ["install-packages"]);
}

/// `--dry-run` plans the placeholder list and asks no mirror.
#[test]
fn a_dry_run_plans_the_placeholder_without_ranking() {
    let confirm = Confirm {
        dry_run: true,
        ..Confirm::default()
    };

    let ranking = ports::mirrors(ports::mode_of(confirm));
    let (exit, plans) = ranked_with(true, confirm, ranking.as_ref());
    let planned = plans
        .iter()
        .flat_map(Plan::steps)
        .find_map(|step| match &step.action {
            PlannedAction::Root(RootAction::InstallMirrorlist { mirrorlist }) => {
                Some(mirrorlist.as_str().to_owned())
            }
            PlannedAction::Root(_) | PlannedAction::User(_) => None,
        });

    assert_eq!(exit, Exit::Success);
    assert_eq!(kinds(&plans), ["install-mirrorlist"]);
    assert_eq!(planned.as_deref(), Some(SAMPLE_MIRRORS));
}

#[test]
fn a_failed_ranking_installs_nothing() {
    let (exit, plans) = ranked_with(true, Confirm::default(), &Offline);

    assert_eq!(exit, Exit::Failure);
    assert_eq!(plans, []);
}

/// The install ended well, but Ctrl+C asked for nothing more.
#[test]
fn a_signal_during_the_install_of_the_tool_starts_no_ranking() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let presses = interrupt::listen(runtime.handle());
    let (mut sink, mut errors) = (Vec::new(), Vec::new());
    let mut out = Out::new(&mut sink, OutputSettings::default()).with_errors(&mut errors);
    let mut plans = Vec::new();

    let exit = steps(
        false,
        Confirm::default(),
        &Ranked,
        &mut out,
        |plan, _out| {
            plans.push(plan);
            presses.press();

            Exit::Success
        },
    );

    assert_eq!(exit, Exit::Interrupted);
    assert_eq!(kinds(&plans), ["install-packages"]);
}

fn ranked_when_pressed(within: Duration) -> (Exit, Vec<Plan>, Duration) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let presses = interrupt::listen(runtime.handle());
    let started = Instant::now();
    let (exit, plans) = ranked_with(true, Confirm::default(), &Pressed { presses, within });

    (exit, plans, started.elapsed())
}

#[test]
fn a_signal_ends_the_ranking_and_installs_nothing() {
    let (exit, plans, took) = ranked_when_pressed(Duration::from_secs(20));

    assert_eq!(exit, Exit::Interrupted);
    assert_eq!(plans, []);
    assert!(took < Duration::from_secs(10), "{took:?}");
}

/// The install would count the signal as an old one.
#[test]
fn a_list_ranked_just_as_the_signal_came_is_not_installed() {
    let (exit, plans, _) = ranked_when_pressed(Duration::ZERO);

    assert_eq!(exit, Exit::Interrupted);
    assert_eq!(plans, []);
}
