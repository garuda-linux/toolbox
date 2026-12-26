use std::collections::BTreeMap;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
pub use toolbox_core::testing::features::kernels::package;
use toolbox_core::testing::features::kernels::{local, repo};
use toolbox_gui::command::{Command, KernelCommand, KernelEdit};
use toolbox_gui::kernels::{DkmsReading, Kernels};
use toolbox_gui::page_service::Services;
use toolbox_gui::pages::kernels::KernelsPage;
use toolbox_gui::testing::{PageFixture, PageState};
use toolbox_gui::{App, DesktopPorts, Setup, SystemPorts, reader, snapshot};
use toolbox_gui_kit::tokens;
use toolbox_plan::KernelRelease;
use toolbox_services::dkms::{Dkms, DkmsError};
use toolbox_services::queue::Queue;
use toolbox_state::Snapshot;
use toolbox_state::kernels::{KernelReleases, LinuxPackages, RunningKernel, parse_status};
use toolbox_state::parts::InstalledPackages;

use crate::common::{TALL, button, packages, queued_shown, window};
use crate::look::look_for;
use crate::system::{first_read, shows, step_until};

/// What dkms lists for [`system`]: `nvidia` built for `linux`.
const DKMS_STATUS: &str =
    "nvidia/550.90.07, 6.14.0-arch1-1, x86_64: installed\nvboxhost/7.1.6_OSE: added\n";

/// `linux` runs with its headers, `linux-lts` lacks them, `linux-zen` is
/// offered. `running` says which kernel booted, if anyone knows.
pub fn system(running: bool) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(LinuxPackages {
        sync: vec![
            repo("core", "linux", "6.14.0-4"),
            repo("core", "linux-headers", "6.14.0-4"),
            repo("core", "linux-lts", "6.12.9-1"),
            repo("core", "linux-lts-headers", "6.12.9-1"),
            repo("extra", "linux-zen", "6.13.8.zen1-1"),
            repo("extra", "linux-zen-headers", "6.13.8.zen1-1"),
        ],
        local: vec![
            local("linux", "6.14.0-4"),
            local("linux-headers", "6.14.0-4"),
            local("linux-lts", "6.12.9-1"),
        ],
    });
    snapshot.insert(InstalledPackages(packages(&[
        "linux",
        "linux-headers",
        "linux-lts",
    ])));
    snapshot.insert(KernelReleases(BTreeMap::from([
        (
            package("linux"),
            KernelRelease::new("6.14.0-arch1-1").unwrap(),
        ),
        (
            package("linux-lts"),
            KernelRelease::new("6.12.9-1-lts").unwrap(),
        ),
    ])));

    if running {
        snapshot.insert(RunningKernel {
            release: KernelRelease::new("6.14.0-arch1-1").unwrap(),
            package: Some(package("linux")),
        });
    }

    snapshot
}

pub fn kernels(system: Snapshot) -> (Harness<'static, App>, Runtime) {
    kernels_on(system, Theme::Dark)
}

pub fn kernels_on(system: Snapshot, theme: Theme) -> (Harness<'static, App>, Runtime) {
    let runtime = Runtime::new().unwrap();
    let built = "nvidia 550.90.07: installed";
    let mut harness = kernels_with(system, &runtime, theme, Setup::default(), built);
    harness.run();
    (harness, runtime)
}

/// The Kernels page of the app with `setup`, once dkms answered with the
/// mark `built`.
pub fn kernels_with(
    system: Snapshot,
    runtime: &Runtime,
    theme: Theme,
    setup: Setup,
    built: &'static str,
) -> Harness<'static, App> {
    let handle = runtime.handle().clone();
    let look = look_for(runtime, theme);

    let mut harness = window(TALL).with_theme(theme).build_eframe(move |cc| {
        let probe = move || (system.clone(), Vec::new());
        let dkms = || Ok::<_, DkmsError>(Dkms::Modules(parse_status(DKMS_STATUS)));

        App::new(
            cc,
            Setup {
                queue: Queue::in_memory(ChangeSet::default()),
                desktop: DesktopPorts {
                    look,
                    ..setup.desktop
                },
                system: SystemPorts {
                    snapshot: Some(snapshot::spawn(
                        &handle,
                        toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                        probe,
                    )),
                    dkms: Some(reader::spawn_fallible(
                        &handle,
                        toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                        "dkms",
                        dkms,
                    )),
                    ..setup.system
                },
                ..setup
            },
        )
    });

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num9);
    first_read(&mut harness);
    step_until(&mut harness, "the dkms answer", shows(built));
    harness
}

fn page(system: Snapshot) -> Harness<'static, PageState<KernelsPage>> {
    let fixture = PageFixture {
        services: Services {
            kernels: Kernels::with_dkms(DkmsReading::Loaded(Arc::new(Dkms::Modules(
                parse_status(DKMS_STATUS),
            )))),
            ..Services::default()
        },
        ..PageFixture::with_snapshot(system)
    };

    let mut harness = fixture.harness(KernelsPage::default());
    harness.run();
    harness
}

#[test]
fn installed_and_offered_kernels_show_with_the_running_one() {
    let harness = page(system(true));

    assert!(
        harness
            .query_by_role_and_label(Role::List, "Installed")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::List, "Available")
            .is_some()
    );
    assert!(harness.query_by_label("Running").is_some());
    assert!(
        harness
            .query_by_label("Running kernel: 6.14.0-arch1-1")
            .is_some()
    );
    assert!(
        button(&harness, "Remove linux")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        !button(&harness, "Remove linux-lts")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_click_queues_a_kernel_with_its_headers_and_takes_it_back() {
    let (mut harness, _runtime) = kernels(system(true));

    // The row sits under the window's foot until scrolled into sight.
    button(&harness, "Install linux-zen").scroll_to_me();
    harness.run();
    button(&harness, "Install linux-zen").click();
    harness.run();
    assert!(
        harness
            .query_by_label("Queued: install with headers")
            .is_some()
    );
    assert!(queued_shown(&harness));

    // The Changes band covers the page's foot, where the row lies.
    button(&harness, "Unqueue linux-zen").scroll_to_me();
    harness.run();
    button(&harness, "Unqueue linux-zen").click();
    harness.run();
    assert!(
        harness
            .query_by_label("Queued: install with headers")
            .is_none()
    );
}

#[test]
fn a_removal_without_a_known_running_kernel_is_refused_until_dismissed() {
    let (mut harness, _runtime) = kernels(system(false));

    button(&harness, "Remove linux-lts").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("The running kernel does not belong to an installed package")
            .is_some()
    );
    assert!(harness.query_by_label("Queued: remove").is_none());

    harness.get_by_label("Dismiss").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("The running kernel does not belong to an installed package")
            .is_none()
    );
}

#[test]
fn missing_headers_are_offered_and_queue() {
    let (mut harness, _runtime) = kernels(system(true));
    assert!(harness.query_by_label("Headers missing").is_some());

    harness.get_by_label("Queue All Headers").click();
    harness.run();

    assert!(harness.query_by_label("Queued: install headers").is_some());
    assert!(harness.query_by_label("Queue All Headers").is_none());

    harness
        .get_by_label_contains("Don't Install Headers, ")
        .click();
    harness.run();
    assert!(harness.query_by_label("Headers missing").is_some());
}

#[test]
fn a_missing_module_build_queues_from_its_kernel() {
    let (mut harness, _runtime) = kernels(system(true));
    assert!(
        harness
            .query_by_label("vboxhost 7.1.6_OSE: missing")
            .is_some()
    );

    harness
        .get_by_label_contains("Queue Module Builds, ")
        .click();
    harness.run();

    assert!(
        harness
            .query_by_label("Queued: build vboxhost 7.1.6_OSE")
            .is_some()
    );
    assert!(harness.query_by_label("Queue All Builds").is_none());
}

#[test]
fn without_package_databases_the_page_says_so() {
    let harness = page(Snapshot::default());

    assert!(
        harness
            .query_by_label_contains("Kernels are not available on this system")
            .is_some()
    );
}

#[test]
fn a_click_on_an_offered_kernel_asks_to_install_it() {
    let mut harness = page(system(true));

    // The installed kernels fill the window, so the offered one lies below.
    button(&harness, "Install linux-zen").scroll_to_me();
    harness.run();
    button(&harness, "Install linux-zen").click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(KernelCommand::Edit(KernelEdit::Toggle {
            kernel: package("linux-zen"),
            on: toolbox_plan::Toggle::On,
        }))]
    );
}

#[test]
fn the_version_and_the_running_note_are_secondary_text() {
    let harness = page(system(true));
    let secondary = tokens::current(&harness.ctx).secondary;
    let colour = |text| toolbox_gui_kit::testing::text_colour(&harness, text);

    assert_eq!(colour("6.14.0-4 from core"), Some(secondary));
    assert_eq!(
        colour(
            "This kernel runs right now, so it stays. Restart with another kernel to remove it."
        ),
        Some(secondary)
    );
}

#[test]
fn a_long_module_line_wraps_and_keeps_the_buttons_in_the_card() {
    let (harness, _runtime) = kernels(system(true));
    let builds = harness
        .get_by_label_contains("Queue Module Builds, ")
        .rect();

    let lts = harness
        .get_by_role_and_label(Role::Button, "Remove linux-lts")
        .rect();

    assert!(
        builds.right() < lts.left(),
        "the builds button ends at {} past the right column at {}",
        builds.right(),
        lts.left(),
    );
    assert!(
        lts.right()
            <= harness.ctx.content_rect().right()
                - f32::from(tokens::current(&harness.ctx).sizes.page_padding.right),
        "the buttons end at {}, past the page margin",
        lts.right(),
    );
}
