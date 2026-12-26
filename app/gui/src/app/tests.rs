mod accounts;
mod apply_focus;
mod asks_first;
mod aur_upgrade;
mod closing;
mod cut_off;
mod dismiss;
mod dropped;
mod held;
mod holds;
mod homeless;
mod left;
mod looked_at;
mod menu;
mod named_default;
mod named_runs;
mod not_saved;
mod older_file;
mod orders;
mod orders_failed;
mod outdated;
mod outside_edit;
mod review;
mod runs;
mod settle;
mod stopped;
mod taken_back;
mod tested_run;
mod tests_only;
mod typed_merge;
mod unread_accounts;
mod users_runs;
mod wake;

use egui_kittest::Harness;
use toolbox_core::features::console::StepKind;
use toolbox_plan::protocol::{Failure, Outcome};
use toolbox_plan::{Area, StepId};

use super::{App, Setup};
use crate::apply::{Listed, PlanId, Report};
use crate::command::{AppCommand, Command, DiscoverCommand, MaintenanceCommand};
use crate::page::PageId;
use crate::page_service::Answer;
use crate::pages::maintenance::Tab;

#[test]
fn a_frame_with_the_same_queue_builds_no_queue_rows() {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();
    let built = harness.state().views.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().views.builds(), built);

    harness.state_mut().queue.clear();
    harness.run();
    assert_eq!(harness.state().views.builds(), built + 1);
}

/// An app on Home whose last run finished with the Console still open.
fn after_a_run() -> Harness<'static, App> {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();

    let app = harness.state_mut();
    app.state.page = PageId::Home;
    app.state.console_open = true;
    app.console.take(started());
    app.console.take(finished(true));
    harness
}

/// A window wide enough for the Console's header.
fn launch(setup: Setup) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .build_eframe(move |cc| App::new(cc, setup))
}

fn started() -> Report {
    Report::PlanStarted {
        plan: PlanId::new(1),
        steps: Vec::new(),
    }
}

fn finished(succeeded: bool) -> Report {
    Report::PlanFinished { succeeded }
}

const fn package_step(id: StepId) -> Listed {
    Listed {
        id,
        commands: Vec::new(),
        kind: StepKind::Plain,
        label: "",
        area: Area::Packages,
    }
}

const fn failed() -> Outcome {
    Outcome::Failed {
        cause: Failure::ExitCode { code: 1_i32 },
        cleanup_failed: Vec::new(),
    }
}

fn send(harness: &mut Harness<'static, App>, command: AppCommand) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run(&ctx, Command::App(command));
}

#[test]
fn a_page_change_a_page_asks_for_closes_a_finished_console() {
    let changes = [
        AppCommand::Discover(DiscoverCommand::Reveal("Firefox".to_owned())),
        AppCommand::Maintenance(MaintenanceCommand::Reveal(Tab::Repairs)),
        AppCommand::Answer(Answer::ShowPage(PageId::Boot)),
    ];

    for change in changes {
        let mut harness = after_a_run();

        send(&mut harness, change.clone());

        assert!(!harness.state().state.console_open, "{change:?}");
    }
}

#[test]
fn a_page_change_a_page_asks_for_skips_a_page_this_system_hides() {
    let mut harness = after_a_run();

    send(
        &mut harness,
        AppCommand::Answer(Answer::ShowPage(PageId::BootRepair)),
    );

    assert_eq!(harness.state().state.page, PageId::Home);
}
