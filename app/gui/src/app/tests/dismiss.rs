//! A waiting Apply is dropped by Cancel and by a closed popover.

use super::orders::{app_with, click_apply, gated, plan_sent, queued, until_read_landed};
use crate::command::{AppCommand, Command, PackagesCommand};

#[test]
fn cancel_drops_the_apply_that_waits_for_its_read() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (release, orders) = gated();
    let mut harness = app_with(&runtime, orders, queued(&["octopi-git"]));
    harness.run();

    click_apply(&mut harness);
    let ctx = harness.ctx.clone();
    harness.state_mut().run(
        &ctx,
        Command::App(AppCommand::Packages(PackagesCommand::CancelApply)),
    );

    release.send(()).unwrap();
    release.send(()).unwrap();
    until_read_landed(&mut harness);

    assert!(!plan_sent(&harness));
    assert_eq!(harness.state().services.packages.apply_revision(), None);
}

#[test]
fn closing_the_popover_drops_the_apply_that_waits_for_its_read() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (release, orders) = gated();
    let mut harness = app_with(&runtime, orders, queued(&["octopi-git"]));
    harness.run();

    harness.state_mut().changes_ui.open = true;
    click_apply(&mut harness);
    assert!(harness.state().services.packages.apply_revision().is_some());

    harness.state_mut().changes_ui.open = false;
    harness.state_mut().changes_ui.dismissed = true;
    harness.run();
    assert_eq!(harness.state().services.packages.apply_revision(), None);

    release.send(()).unwrap();
    release.send(()).unwrap();
    until_read_landed(&mut harness);
    assert!(!plan_sent(&harness));
}

#[test]
fn a_popover_that_stays_open_keeps_the_apply_waiting() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (release, orders) = gated();
    let mut harness = app_with(&runtime, orders, queued(&["octopi-git"]));
    harness.run();

    harness.state_mut().changes_ui.open = true;
    click_apply(&mut harness);
    harness.run();

    assert!(harness.state().services.packages.apply_revision().is_some());
    release.send(()).unwrap();
    release.send(()).unwrap();
}
