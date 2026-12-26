//! Diagnostics with its real service and the dry-run paste server.

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::runtime::Runtime;
use toolbox_gui::command::{self, AppCommand, CommandBus};
use toolbox_gui::instance::{Arrival, Front, Opens};
use toolbox_gui::testing::FixedClock;
use toolbox_gui::{App, DesktopPorts, PagePorts, PreferencesSetup, SessionPorts, Setup};
use toolbox_gui_kit::testing::wheel_at;
use toolbox_services::diagnostics::{self, DryRunTransport};
use toolbox_state::diagnostics::{Collector, Outcome, Selection};
use toolbox_system::DiagnosticSource;

use crate::common::{Fixture, TALL, window};
use crate::look::look_for;
use crate::system::{shows, step_until};

/// 12:41 UTC, so the report shot keeps its header.
const COLLECTED: i64 = 1_792_327_265_i64;

/// Every collector answers a short coloured report of its own name, the two
/// logs a long one.
struct Fake;

impl DiagnosticSource for Fake {
    fn collect(&self, collector: Collector, _cancel: &Arc<AtomicBool>) -> Option<Outcome> {
        let name = collector.into_str();
        Some(Outcome::Report(match collector {
            Collector::Dmesg | Collector::Journal => (0_u16..400)
                .flat_map(|line| [format!("{name} line {line}"), "\n".to_owned()])
                .collect(),
            Collector::Inxi
            | Collector::Health
            | Collector::SystemdAnalyze
            | Collector::PacmanLog => {
                format!("{name} says hello\n\u{1b}[33mwarning: something\u{1b}[0m\nlast line\n")
            }
        }))
    }
}

pub fn diagnostics_page(copy_reports: bool) -> Fixture {
    diagnostics_page_on(copy_reports, Theme::Dark)
}

pub fn diagnostics_page_on(copy_reports: bool, theme: Theme) -> Fixture {
    diagnostics_page_with(copy_reports, theme, None)
}

fn diagnostics_page_with(
    copy_reports: bool,
    theme: Theme,
    commands: Option<CommandBus>,
) -> Fixture {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let look = look_for(&runtime, theme);
    let mut harness = window(TALL).with_theme(theme).build_eframe(move |cc| {
        let mut preferences = PreferencesSetup::default();
        preferences.settings.diagnostics.copy_to_clipboard = copy_reports;

        let link = diagnostics::spawn(
            &handle,
            toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
            Arc::new(Fake),
            Arc::new(DryRunTransport),
            Arc::new(FixedClock(jiff::Timestamp::from_second(COLLECTED).unwrap())),
        );

        App::new(
            cc,
            Setup {
                preferences,
                desktop: DesktopPorts {
                    look,
                    ..DesktopPorts::default()
                },
                pages: PagePorts {
                    diagnostics: Some(link),
                    ..PagePorts::default()
                },
                session: SessionPorts {
                    commands,
                    ..SessionPorts::default()
                },
                ..Setup::default()
            },
        )
    });

    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Diagnostics")
        .click();
    harness.run();
    Fixture::new(harness, runtime)
}

pub fn collect(harness: &mut Harness<'static, App>) {
    harness.get_by_label("Collect System information").click();

    step_until(harness, "the report", shows("inxi says hello"));
    harness.run();
}

#[test]
fn a_report_is_collected_and_uploaded_to_the_dry_run_server() {
    let mut fixture = diagnostics_page(false);
    let harness = fixture.harness();

    collect(harness);
    harness.get_by_label("Share Report…").click();
    harness.run();
    harness.get_by_label("Upload").click();
    step_until(harness, "the link", shows("Copy Link"));

    assert!(harness.query_by_label("Uploaded.").is_some());
}

/// The link would stand under a report nobody agreed to upload.
#[test]
fn a_start_collects_nothing_while_the_upload_question_is_open() {
    let (sender, receiver) = command::channel();
    let commands = sender.clone();
    let bus = CommandBus { sender, receiver };
    let mut fixture = diagnostics_page_with(false, Theme::Dark, Some(bus));
    let harness = fixture.harness();
    let collect_dmesg = || {
        commands.send(AppCommand::Activated(Arrival {
            opens: Opens::Collect(Selection::One(Collector::Dmesg)),
            front: Front::Raised,
        }));
    };

    collect(harness);
    harness.get_by_label("Share Report…").click();
    harness.run();
    collect_dmesg();
    harness.run();

    let refused = "An upload question is open, so no new report was collected. Answer it first.";
    assert!(harness.query_by_label(refused).is_some());

    harness.get_by_label("Upload").click();
    step_until(harness, "the link", shows("Copy Link"));
    harness.run();

    assert!(harness.query_by_label("inxi says hello").is_some());

    collect_dmesg();
    step_until(harness, "the kernel log", shows("dmesg line 0"));
}

#[test]
fn with_the_setting_on_a_finished_report_is_copied_at_once() {
    let mut fixture = diagnostics_page(true);
    let harness = fixture.harness();

    collect(harness);

    assert!(
        harness
            .query_by_label("Copied the report to the clipboard.")
            .is_some()
    );
}

#[test]
fn the_report_header_stays_inside_its_card_beside_the_sidebar() {
    let mut fixture = diagnostics_page(false);
    let harness = fixture.harness();

    collect(harness);

    let card = harness
        .get_by_role_and_label(Role::Document, "Diagnostics report")
        .rect();

    let window = harness.ctx.content_rect();
    assert!(card.right() < window.right(), "the card {card:?}");

    for (role, name) in [
        (Role::TextInput, "Search the report"),
        (Role::Button, "Copy Report"),
        (Role::Button, "Share Report…"),
    ] {
        let control = harness.get_by_role_and_label(role, name).rect();
        assert!(
            card.contains_rect(control),
            "{name} at {control:?} leaves the card {card:?}"
        );
    }
}

#[test]
fn another_report_opens_at_its_top() {
    let mut fixture = diagnostics_page(false);
    let harness = fixture.harness();

    harness.get_by_label("Collect Kernel log").click();
    step_until(harness, "the kernel log", shows("dmesg line 0"));
    harness.run();

    let first = harness.get_by_label("dmesg line 0").rect().center();
    wheel_at(harness, first, -2000.0);
    assert!(
        harness.query_by_label("dmesg line 0").is_none(),
        "the report did not scroll"
    );

    harness.get_by_label("Collect Another Report").click();
    harness.run();
    harness.get_by_label("Collect Journal").click();
    step_until(harness, "the journal", |harness| {
        harness
            .query_all_by_label_contains("journalctl line ")
            .next()
            .is_some()
    });
    harness.run();

    assert!(harness.query_by_label("journalctl line 0").is_some());
}
