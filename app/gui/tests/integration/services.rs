use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use futures_lite::future::Boxed;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_gui::command::{CommandBus, ServiceCommand};
use toolbox_gui::units::{self, UnitList, UnitLister};
use toolbox_gui::{App, DesktopPorts, SessionPorts, Setup, SystemPorts};
use toolbox_plan::{UnitName, UnitScope};
use toolbox_services::apply;
use toolbox_services::queue::Queue;
use toolbox_state::services::{ActiveState, FileState, UnitInfo};
use toolbox_system::CallError;

use crate::common::{HEIGHT, no_note, queued_shown, type_into, window};
use crate::console::{FakeLauncher, silent_script, unfocus, wait_for};
use crate::look::look_for;
use crate::system::step_until;

/// Three system units, and no session bus for the user's.
struct Fake;

/// The display manager, the one unit a restart asks about first.
struct Display;

/// sshd, whose unit file changed since systemd read it.
struct Edited;

/// Lists the system's units once, and never answers again.
#[derive(Default)]
struct Once(AtomicBool);

impl UnitLister for Fake {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        Box::pin(async move {
            match scope {
                UnitScope::System => Ok(Arc::new(vec![
                    unit(
                        "sshd.service",
                        ActiveState::Active,
                        "running",
                        FileState::Enabled,
                    ),
                    unit(
                        "bluetooth.service",
                        ActiveState::Failed,
                        "failed",
                        FileState::Enabled,
                    ),
                    unit(
                        "cups.service",
                        ActiveState::Inactive,
                        "dead",
                        FileState::Disabled,
                    ),
                ])),
                UnitScope::User => Err(CallError::Unavailable),
            }
        })
    }
}

impl UnitLister for Edited {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        Fake.list(scope)
    }

    fn changed_on_disk(&self, _scope: UnitScope, _unit: UnitName) -> Boxed<bool> {
        Box::pin(core::future::ready(true))
    }
}

impl UnitLister for Display {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        Box::pin(async move {
            match scope {
                UnitScope::System => Ok(Arc::new(vec![unit(
                    "sddm.service",
                    ActiveState::Active,
                    "running",
                    FileState::Enabled,
                )])),
                UnitScope::User => Err(CallError::Unavailable),
            }
        })
    }
}

impl UnitLister for Once {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        if scope == UnitScope::System && self.0.swap(true, Ordering::Relaxed) {
            Box::pin(core::future::pending())
        } else {
            Fake.list(scope)
        }
    }
}

fn unit(name: &str, active: ActiveState, sub: &str, file_state: FileState) -> UnitInfo {
    UnitInfo {
        name: UnitName::new(name).unwrap(),
        description: toolbox_text::plain(&format!("About {name}")),
        active,
        sub_state: sub.to_owned(),
        file_state,
        reload: toolbox_state::services::Reload::Unknown,
        file: None,
    }
}

pub fn services() -> (Harness<'static, App>, Runtime) {
    services_on(Theme::Dark)
}

pub fn services_on(theme: Theme) -> (Harness<'static, App>, Runtime) {
    services_running(Arc::new(Fake), "sshd.service", theme, None)
}

/// The Services page listing the units of `lister`.
pub fn services_with(
    lister: Arc<dyn UnitLister>,
    unit: &'static str,
) -> (Harness<'static, App>, Runtime) {
    services_running(lister, unit, Theme::Dark, None)
}

fn services_running(
    lister: Arc<dyn UnitLister>,
    unit: &'static str,
    theme: Theme,
    script: Option<String>,
) -> (Harness<'static, App>, Runtime) {
    services_from(Setup::default(), (lister, unit), theme, script)
}

fn services_from(
    setup: Setup,
    (lister, unit): (Arc<dyn UnitLister>, &'static str),
    theme: Theme,
    script: Option<String>,
) -> (Harness<'static, App>, Runtime) {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let look = look_for(&runtime, theme);

    let mut harness = window(HEIGHT).with_theme(theme).build_eframe(move |cc| {
        let wake = toolbox_gui::waking::repaint(cc.egui_ctx.clone());
        let units = units::spawn(&handle, wake.clone(), lister, Duration::ZERO);
        let apply =
            script.map(|script| apply::spawn(&handle, wake, Arc::new(FakeLauncher(script))));

        App::new(
            cc,
            Setup {
                queue: Queue::in_memory(ChangeSet::default()),
                apply,
                desktop: DesktopPorts {
                    look,
                    ..setup.desktop
                },
                system: SystemPorts {
                    units: Some(units),
                    ..setup.system
                },
                ..setup
            },
        )
    });

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num7);
    step_until(&mut harness, "the units", |harness| listed(harness, unit));
    harness.run();
    (harness, runtime)
}

/// Whether `unit` has a row, found by its switch: its name shows twice.
fn listed(harness: &Harness<'static, App>, unit: &str) -> bool {
    harness
        .query_by_role_and_label(Role::CheckBox, &format!("Start {unit} at boot"))
        .is_some()
}

pub fn open_menu(harness: &mut Harness<'static, App>, unit: &str) {
    harness.get_by_label(&format!("Actions for {unit}")).click();
    harness.run();
}

#[test]
fn running_units_show_and_the_chips_pick_the_others() {
    let (mut harness, _runtime) = services();

    assert!(
        harness.query_by_label("Running (running)").is_none(),
        "the sub state repeats"
    );
    assert!(harness.query_by_label("Running").is_some());
    assert!(!listed(&harness, "bluetooth.service"));
    assert!(!listed(&harness, "cups.service"));

    harness.get_by_label("Failed 1").click();
    harness.run();
    assert!(listed(&harness, "bluetooth.service"));
    assert!(harness.query_by_label("Failed").is_some());

    harness.get_by_label("All 3").click();
    harness.run();
    assert!(listed(&harness, "cups.service"));
}

#[test]
fn the_switch_queues_the_boot_state() {
    let (mut harness, _runtime) = services();

    harness
        .get_by_role_and_label(Role::CheckBox, "Start sshd.service at boot")
        .click();
    harness.run();

    assert!(harness.query_by_label("Queued: disable").is_some());
    assert!(queued_shown(&harness));
}

#[test]
fn the_menu_restarts_at_once_and_queues_a_mask() {
    let (mut harness, _runtime) = services();

    open_menu(&mut harness, "sshd.service");
    harness
        .get_by_role_and_label(Role::MenuItem, "Restart")
        .click();
    harness.run();
    assert!(harness.query_by_label("Hide the Console").is_some());

    harness.get_by_label("Hide the Console").click();
    harness.run();

    open_menu(&mut harness, "sshd.service");
    harness
        .get_by_role_and_label(Role::MenuItem, "Mask")
        .click();
    harness.run();
    assert!(harness.query_by_label("Queued: mask").is_some());
}

#[test]
fn the_user_scope_says_why_it_has_no_units() {
    let (mut harness, _runtime) = services();

    // Home does not show failed user units, only the Services page does.
    assert!(no_note(&harness));

    harness
        .get_by_role_and_label(Role::RadioButton, "User")
        .click();
    harness.run();

    assert!(
        harness
            .query_by_label("Your user's systemd is not reachable.")
            .is_some()
    );
}

#[test]
fn the_search_keeps_matching_units() {
    let (mut harness, _runtime) = services();

    type_into(&mut harness, "Search services", "blue");

    // The Running chip stays picked, the failed match waits behind it.
    assert!(!listed(&harness, "bluetooth.service"));
    harness.get_by_label("Show the Match").click();
    harness.run();

    assert!(listed(&harness, "bluetooth.service"));
    assert!(!listed(&harness, "sshd.service"));
}

#[test]
fn a_restart_of_the_display_manager_asks_first() {
    let (mut harness, _runtime) = services_with(Arc::new(Display), "sddm.service");

    open_menu(&mut harness, "sddm.service");
    harness
        .get_by_role_and_label(Role::MenuItem, "Restart")
        .click();
    harness.run();
    harness.snapshot("services/restart_question_dark");
}

#[test]
fn a_restart_with_a_changed_unit_file_says_so_in_the_console() {
    let script = Some(silent_script());
    let (mut harness, _runtime) =
        services_running(Arc::new(Edited), "sshd.service", Theme::Dark, script);

    open_menu(&mut harness, "sshd.service");
    harness
        .get_by_role_and_label(Role::MenuItem, "Restart")
        .click();
    harness.step();
    wait_for(&mut harness, "Restarted sshd.service");
    step_until(&mut harness, "the note", |harness| {
        harness
            .query_by_label_contains("Run sudo systemctl daemon-reload in a terminal")
            .is_some()
    });
    unfocus(&mut harness);
    harness.snapshot("services/older_file_dark");

    toolbox_gui::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.run();
    harness.snapshot("services/older_file_german");
}

/// The refresh button asks for a frame each 33 ms while it turns.
#[test]
fn a_read_asked_for_beside_the_refresh_button_turns_it_at_once() {
    let bus = CommandBus::new();
    let sender = bus.sender.clone();
    let setup = Setup {
        session: SessionPorts {
            commands: Some(bus),
            ..SessionPorts::default()
        },
        ..Setup::default()
    };

    let (mut harness, _runtime) = services_from(
        setup,
        (Arc::new(Once::default()), "sshd.service"),
        Theme::Dark,
        None,
    );

    sender.send(ServiceCommand::Refresh(UnitScope::System));
    step_until(&mut harness, "the read", |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Reading")
            .is_some()
    });

    let root = &harness.output().viewport_output[&ViewportId::ROOT];
    assert!(
        root.repaint_delay <= Duration::from_millis(33),
        "{:?}",
        root.repaint_delay
    );
}
