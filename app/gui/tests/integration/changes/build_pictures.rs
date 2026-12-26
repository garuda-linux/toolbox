//! Pictures of the queued AUR builds in the popover, in both themes. The
//! guide's pictures of the build flow reuse the states these snapshots draw.

use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};
use tokio::runtime::Runtime;
use tokio::sync::watch;
use toolbox_core::features::console::StepKind;
use toolbox_gui::desktop::DesktopLook;
use toolbox_gui::waking::{Wake, Waking};
use toolbox_gui::{App, DesktopPorts, Setup};
use toolbox_plan::protocol::Event;
use toolbox_plan::{Area, StepId};
use toolbox_services::apply::{ApplyHandle, Listed, PlanId, Report};
use toolbox_services::queue::Queue;
use toolbox_state::aur::{AurRoute, RouteKind};
use toolbox_state::testing::aur::order::OCTOPI_GIT_STDOUT;
use toolbox_system::testing::aur_orders::FakeAurOrders;

use super::build_order::{held_build_in, no_order, queued_build, with_orders_in};
use super::{queued, review};
use crate::common::{HEIGHT, installing, launch_in, window};
use crate::system::step_until;

const THEMES: [(Theme, &str); 2] = [(Theme::Dark, "dark"), (Theme::Light, "light")];

const REVIEW: &str = "paru -G -- octopi-git in ~/.cache/garuda-toolbox/aur-clone, then show the build files and ask before any build";

/// The popover of a queued AUR build whose build order was read, with the
/// packages it pulls in opened.
pub fn built_popover_on(
    theme: Theme,
    runtime: &Runtime,
    look: Option<watch::Receiver<DesktopLook>>,
) -> Harness<'static, App> {
    let orders = Arc::new(FakeAurOrders::new(vec![(
        "octopi-git",
        Ok(OCTOPI_GIT_STDOUT),
    )]));

    let mut harness = with_orders_in(
        window(HEIGHT).with_theme(theme),
        runtime,
        queued_build("octopi-git", AurRoute::Accepted),
        orders,
        look,
    );

    harness.run();
    review(&mut harness);
    step_until(&mut harness, "the build", |harness| {
        harness
            .query_by_label_contains("Builds alpm_octopi_utils-git, octopi-git.")
            .is_some()
    });

    harness
        .get_by_role_and_label(Role::Button, "Packages 60")
        .click();
    harness.run();
    harness
}

/// The Console while the review of a build waits, with its hint and
/// Build Package. The feed comes back too, so it lives as long as the
/// harness.
pub fn console_review_on(
    theme: Theme,
    look: Option<watch::Receiver<DesktopLook>>,
) -> (Harness<'static, App>, Waking<Report>) {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = window(HEIGHT).with_theme(theme).build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                apply: Some(apply),
                queue: Queue::in_memory(installing(&["firefox"])),
                desktop: DesktopPorts {
                    look,
                    ..DesktopPorts::default()
                },
                ..Setup::default()
            },
        )
    });

    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();

    reports.send(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: vec![Listed {
            id: StepId::new(1),
            commands: vec![REVIEW.to_owned()],
            kind: StepKind::Review,
            label: "Review the AUR build files",
            area: Area::Packages,
        }],
    });
    reports.send(Report::Step(Event::Started {
        step: StepId::new(1),
    }));
    harness.run();

    (harness, reports)
}

#[test]
fn the_built_row_with_every_package_it_pulls_in() {
    let runtime = Runtime::new().unwrap();
    let mut results = SnapshotResults::new();

    for (theme, suffix) in THEMES {
        let mut harness = built_popover_on(theme, &runtime, None);
        results.add(harness.try_snapshot(format!("changes/build_ready_{suffix}")));
    }
}

#[test]
fn the_hold_names_the_build_and_offers_read_again() {
    let runtime = Runtime::new().unwrap();
    let mut results = SnapshotResults::new();

    for (theme, suffix) in THEMES {
        let builder = window(HEIGHT).with_theme(theme);
        let mut harness = held_build_in(builder, &runtime, Arc::new(no_order()));
        results.add(harness.try_snapshot(format!("changes/build_hold_{suffix}")));
    }
}

#[test]
fn the_old_path_row_says_why_paru_asks_again() {
    let mut results = SnapshotResults::new();

    for (theme, suffix) in THEMES {
        let changes = queued_build("yay-bin", AurRoute::Refused(RouteKind::Shared));

        let mut harness = launch_in(window(HEIGHT).with_theme(theme), queued(changes));

        harness.run();
        review(&mut harness);

        results.add(harness.try_snapshot(format!("changes/build_old_path_{suffix}")));
    }
}

#[test]
fn the_console_review_offers_build_package_beside_its_hint() {
    let mut results = SnapshotResults::new();

    for (theme, suffix) in THEMES {
        let (mut harness, _reports) = console_review_on(theme, None);

        assert!(harness.query_by_label("Build Package").is_some());
        results.add(harness.try_snapshot(format!("changes/console_review_{suffix}")));
    }
}
