use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_state::services::{ActiveState, FileState, UnitInfo};
use toolbox_state::testing::services::unit;
use toolbox_system::CallError;

use super::super::{Unread, status};
use super::NoRoute;
use crate::out::{Out, OutputSettings};

fn units() -> Vec<UnitInfo> {
    vec![
        unit(
            "NetworkManager.service",
            ActiveState::Active,
            FileState::Enabled,
        ),
        unit("geoclue.service", ActiveState::Inactive, FileState::Static),
        unit("sshd.service", ActiveState::Active, FileState::Enabled),
    ]
}

fn shown(read: Read, services: Result<Vec<UnitInfo>, CallError>) -> (Exit, String) {
    let mut out = Vec::new();
    let exit = status(
        read,
        &NoRoute,
        || Ok(Vec::new()),
        || services,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    (exit, String::from_utf8(out).unwrap())
}

/// The services of the page's Status tab, the installed ones only.
#[test]
fn the_network_services_follow_the_radios() {
    let (_, text) = shown(Read { json: false }, Ok(units()));

    let radios = text.find("Radios").unwrap();
    let services = text.find("Services").unwrap();
    assert!(radios < services, "{text}");
    assert!(text.contains("NetworkManager.service"), "{text}");
    assert!(text.contains("on demand"), "{text}");
    assert!(!text.contains("sshd"), "{text}");
}

#[test]
fn json_holds_each_service_with_its_state() {
    let (_, text) = shown(Read { json: true }, Ok(units()));

    let said: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        said["services"],
        serde_json::json!([
            { "id": "NetworkManager.service", "state": "running" },
            { "id": "geoclue.service", "state": "on-demand" },
        ])
    );
}

#[test]
fn services_systemd_does_not_answer_for_are_a_failed_read() {
    let (exit, text) = shown(Read { json: true }, Err(CallError::Unavailable));

    let said: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(said["services"], serde_json::json!([]));
    let services = serde_json::to_value(Unread::Services).unwrap();
    assert!(
        said["unread"].as_array().unwrap().contains(&services),
        "{said}"
    );
    assert_eq!(exit, Exit::Failure);

    let (_, plain) = shown(Read { json: false }, Err(CallError::Unavailable));
    assert!(!plain.contains("Services"), "{plain}");
}
