use toolbox_core::features::packages::mirror::MirrorRetry;
use toolbox_plan::{PackageName, Plan, PlannedAction, RootAction, StepId, TargetList, Upgrader};

use super::MirrorWatch;
use crate::apply::PlanId;

/// pacman 7 in a terminal when the mirror answered 404 for `cowsay`.
const MISSING: &str = toolbox_core::testing::features::packages::mirror::PACMAN_404_STDOUT;
const FIRST: PlanId = PlanId::new(1);
const SECOND: PlanId = PlanId::new(2);
const THIRD: PlanId = PlanId::new(3);

fn packages(names: &[&str]) -> TargetList<PackageName> {
    TargetList::new(
        names
            .iter()
            .map(|name| PackageName::new(*name).unwrap_or_else(|error| panic!("{error}"))),
    )
    .unwrap_or_else(|error| panic!("{error}"))
}

fn plan() -> Plan {
    Plan::new([
        PlannedAction::Root(RootAction::UpgradeSystem {
            upgrader: Upgrader::Pacman,
        }),
        PlannedAction::Root(RootAction::InstallPackages {
            packages: packages(&["cowsay"]),
        }),
    ])
}

fn started(watch: &mut MirrorWatch) {
    watch.sent(FIRST, &plan());
    watch.started(FIRST);
}

#[test]
fn a_failed_install_that_met_a_missing_file_offers_the_retry() {
    let mut watch = MirrorWatch::default();
    started(&mut watch);

    watch.output(StepId::new(2), MISSING);
    watch.finished(StepId::new(2), false);

    assert_eq!(
        watch.offer(),
        Some(&MirrorRetry::Install(packages(&["cowsay"])))
    );
}

#[test]
fn output_split_over_two_events_is_joined() {
    let mut watch = MirrorWatch::default();
    started(&mut watch);

    let (first, second) = MISSING.split_at(40);
    watch.output(StepId::new(2), first);
    watch.output(StepId::new(2), second);
    watch.finished(StepId::new(2), false);

    assert!(watch.offer().is_some());
}

#[test]
fn an_install_that_worked_or_failed_otherwise_offers_nothing() {
    let mut watch = MirrorWatch::default();
    started(&mut watch);
    watch.output(StepId::new(2), MISSING);
    watch.finished(StepId::new(2), true);
    assert_eq!(watch.offer(), None);

    started(&mut watch);
    let forbidden = MISSING.replace("returned error: 404", "returned error: 403");
    watch.output(StepId::new(2), &forbidden);
    watch.finished(StepId::new(2), false);
    assert_eq!(watch.offer(), None);
}

#[test]
fn a_missing_file_in_another_kind_of_step_offers_nothing() {
    let mut watch = MirrorWatch::default();
    started(&mut watch);

    watch.output(StepId::new(1), MISSING);
    watch.finished(StepId::new(1), false);

    assert_eq!(watch.offer(), None);
}

#[test]
fn the_next_plan_and_a_refused_one_keep_the_steps_apart() {
    let mut watch = MirrorWatch::default();
    started(&mut watch);
    watch.output(StepId::new(2), MISSING);
    watch.finished(StepId::new(2), false);

    // A plan the busy service refused never started.
    watch.sent(SECOND, &Plan::root(RootAction::RefreshKeyring));
    watch.refused(SECOND);
    assert!(watch.offer().is_some());

    watch.sent(THIRD, &Plan::root(RootAction::RefreshKeyring));
    watch.started(THIRD);
    assert_eq!(watch.offer(), None);

    watch.output(StepId::new(1), MISSING);
    watch.finished(StepId::new(1), false);
    assert_eq!(watch.offer(), None);
}

#[test]
fn a_refused_plan_sent_after_the_first_leaves_its_steps_alone() {
    let mut watch = MirrorWatch::default();
    watch.sent(FIRST, &plan());
    watch.sent(SECOND, &Plan::root(RootAction::RefreshKeyring));
    watch.started(FIRST);
    watch.refused(SECOND);

    watch.output(StepId::new(2), MISSING);
    watch.finished(StepId::new(2), false);

    assert_eq!(
        watch.offer(),
        Some(&MirrorRetry::Install(packages(&["cowsay"])))
    );
}

#[test]
fn clearing_forgets_the_offer() {
    let mut watch = MirrorWatch::default();
    started(&mut watch);
    watch.output(StepId::new(2), MISSING);
    watch.finished(StepId::new(2), false);

    watch.clear();

    assert_eq!(watch.offer(), None);
}

fn offered(plan: &Plan) -> Option<MirrorRetry> {
    let mut watch = MirrorWatch::default();
    watch.sent(FIRST, plan);
    watch.started(FIRST);
    watch.output(StepId::new(1), MISSING);
    watch.finished(StepId::new(1), false);
    watch.offer().cloned()
}

#[test]
fn a_swap_and_the_dependencies_of_a_build_offer_the_update_too() {
    let swap = Plan::root(RootAction::DownloadPackages {
        packages: packages(&["cowsay"]),
        removed: packages(&["ponysay"]),
    });

    let dependencies = Plan::root(RootAction::InstallDependencies {
        packages: packages(&["cowsay"]),
    });

    assert_eq!(offered(&swap), Some(MirrorRetry::Update));
    assert_eq!(offered(&dependencies), Some(MirrorRetry::Update));
}
