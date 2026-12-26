use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_gui::bootrepair::BootRepairSetup;
use toolbox_gui::{App, DesktopPorts, PagePorts, Setup, SystemPorts, snapshot};
use toolbox_gui_kit::testing::sideways_handles;
use toolbox_plan::Toggle;
use toolbox_services::queue::Queue;
use toolbox_system::DryRunRepair;

use crate::common::{Fixture, TALL, beside_reopened_sidebar, window};
use crate::look::look_for;
use crate::system::{settle, step_until};

pub fn app(forced: Toggle) -> Fixture {
    app_on(forced, Theme::Dark)
}

pub fn app_on(forced: Toggle, theme: Theme) -> Fixture {
    launched(forced, theme, false)
}

/// The app as the live ISO starts it, without the test mode's warnings.
pub fn live_on(theme: Theme) -> Fixture {
    let mut fixture = launched(Toggle::Off, theme, true);
    let harness = fixture.harness();
    step_until(harness, "the page of the live ISO", |harness| {
        harness
            .query_by_role_and_label(Role::Tab, "Boot Repair")
            .is_some()
    });
    fixture
}

fn launched(forced: Toggle, theme: Theme, live: bool) -> Fixture {
    let runtime = Runtime::new().unwrap();
    let look = look_for(&runtime, theme);
    let handle = runtime.handle().clone();
    let setup = BootRepairSetup {
        runtime: runtime.handle().clone(),
        source: Arc::new(DryRunRepair),
        forced,
    };

    let mut harness = window(TALL).with_theme(theme).build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                queue: Queue::in_memory(ChangeSet::default()),
                desktop: DesktopPorts {
                    look,
                    ..DesktopPorts::default()
                },
                pages: PagePorts {
                    boot_repair: Some(setup),
                    ..PagePorts::default()
                },
                system: SystemPorts {
                    snapshot: live.then(|| {
                        let probe = || {
                            let host = crate::home::host_with(|host| host.live_iso = true);
                            (host, Vec::new())
                        };

                        snapshot::spawn(
                            &handle,
                            toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                            probe,
                        )
                    }),
                    ..SystemPorts::default()
                },
                ..Setup::default()
            },
        )
    });

    harness.run();
    Fixture::new(harness, runtime)
}

pub fn open(harness: &mut Harness<'static, App>) {
    harness
        .get_by_role_and_label(Role::Tab, "Boot Repair")
        .click();

    step_until(harness, "the disks", |harness| {
        harness.query_all_by_label("UEFI").next().is_some()
    });
    settle(harness);
}

#[test]
fn an_installed_system_does_not_list_the_page() {
    let mut fixture = app(Toggle::Off);
    let harness = fixture.harness();

    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Boot Repair")
            .is_none()
    );
}

#[test]
fn the_flag_shows_the_page_in_test_mode_and_a_repair_asks_first() {
    let mut fixture = app(Toggle::On);
    let harness = fixture.harness();
    open(harness);

    assert!(
        harness
            .query_all_by_label_contains("Test mode")
            .next()
            .is_some()
    );

    harness
        .get_by_label("Reinstall the Boot Loader…")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Reinstall the Boot Loader…").click();
    harness.run();

    assert!(
        harness
            .query_all_by_label_contains(
                "The boot loader on the EFI system partition /dev/nvme0n1p2"
            )
            .next()
            .is_some()
    );
}

#[test]
fn the_progress_banner_shows_while_the_repair_runs() {
    let mut fixture = app(Toggle::On);
    let harness = fixture.harness();
    open(harness);

    harness.get_by_label("Reinstall the Boot Loader…").click();
    let field = "Passphrase of the encrypted partition";
    step_until(harness, "the passphrase field", |harness| {
        harness
            .query_by_role_and_label(Role::PasswordInput, field)
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::PasswordInput, field)
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::PasswordInput, field)
        .type_text("not-a-real-passphrase");
    harness.run();
    harness
        .query_all_by_label("Reinstall the Boot Loader")
        .last()
        .unwrap()
        .click();
    step_until(harness, "the progress banner", |harness| {
        harness
            .query_by_label_contains("The repair is running")
            .is_some()
    });
    settle(harness);
    harness.snapshot("bootrepair/running_dark");
}

/// A narrow window folds the sidebar, and Ctrl+B opens it again.
#[test]
fn both_repair_buttons_stay_inside_the_page_beside_the_reopened_sidebar() {
    for (language, buttons) in [
        (
            "en-US",
            ["Reinstall the Boot Loader…", "Build the Boot Files Again…"],
        ),
        (
            "de-DE",
            ["Bootloader neu installieren…", "Bootdateien neu erstellen…"],
        ),
    ] {
        let mut fixture = app(Toggle::On);
        let harness = fixture.harness();
        open(harness);
        beside_reopened_sidebar(harness, language);
        harness.get_by_label(buttons[1]).scroll_to_me();
        harness.run();

        let window = harness.ctx.content_rect();
        for name in buttons {
            let button = harness.get_by_role_and_label(Role::Button, name).rect();
            assert!(button.right() <= window.right(), "{name}: {button:?}");
        }

        assert_eq!(sideways_handles(harness), [], "{language}");
    }
}
