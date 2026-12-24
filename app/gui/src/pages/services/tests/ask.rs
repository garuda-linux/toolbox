//! Stopping a unit the session lives on asks first.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::icons;
use toolbox_plan::{Toggle, UnitName, UnitOperation, UnitScope};
use toolbox_state::services::{ActiveState, FileState, UnitInfo};

use super::super::ask::Asked;
use super::{ServicesPage, loaded, unit};
use crate::command::{Command, ServiceCommand};

fn network_manager() -> UnitInfo {
    UnitInfo {
        active: ActiveState::Active,
        sub_state: "running".to_owned(),
        ..unit(
            "NetworkManager.service",
            "Network Manager",
            FileState::Enabled,
        )
    }
}

#[test]
fn stopping_the_network_asks_first_and_stops_on_the_danger_button() {
    let fixture = loaded(vec![network_manager()]);
    let mut harness = fixture.harness(ServicesPage::default());
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Actions for NetworkManager.service")
        .click();
    harness.run();
    harness.get_by_label("Stop").click();
    harness.run();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [],
        "nothing stops before the answer"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Stop NetworkManager.service?")
            .is_some()
    );

    harness.get_by_role_and_label(Role::Button, "Stop").click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(ServiceCommand::Control {
            scope: UnitScope::System,
            unit: UnitName::new("NetworkManager.service").unwrap(),
            operation: UnitOperation::Stop,
        })]
    );
}

/// Switched off at boot, it stops with the same Apply.
#[test]
fn switching_the_network_off_at_boot_asks_first() {
    let fixture = loaded(vec![network_manager()]);
    let mut harness = fixture.harness(ServicesPage::default());
    harness.run();

    harness
        .get_by_role_and_label(Role::CheckBox, "Start NetworkManager.service at boot")
        .click();
    harness.run();
    harness.run();

    assert_eq!(harness.state().fixture.sent(), []);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Disable NetworkManager.service?")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Disable")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(ServiceCommand::Enable {
            scope: UnitScope::System,
            unit: UnitName::new("NetworkManager.service").unwrap(),
            on: Toggle::Off,
        })]
    );
}

/// Leaving the page drops the question, so returning shows no confirm
/// for a stop the user walked away from.
#[test]
fn leaving_the_page_drops_the_open_question() {
    use crate::pages::PageView as _;

    let fixture = loaded(vec![network_manager()]);
    let mut harness = fixture.harness(ServicesPage::default());
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Actions for NetworkManager.service")
        .click();
    harness.run();
    harness.get_by_label("Stop").click();
    harness.run();
    harness.run();

    let ctx = harness.ctx.clone();

    harness.state_mut().page.left(&ctx);
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Stop NetworkManager.service?")
            .is_none()
    );
    assert_eq!(harness.state().fixture.sent(), []);
}

/// The answer to a restart wears the restart picture, not the delete one
/// that a Danger answer carries by default.
#[test]
fn the_restart_answer_wears_the_restart_picture() {
    let restart = Asked::Control(
        UnitScope::System,
        UnitName::new("sddm.service").unwrap(),
        UnitOperation::Restart,
    );

    assert_eq!(restart.icon(), icons::MEDIA_PLAYLIST_REPEAT);
}
