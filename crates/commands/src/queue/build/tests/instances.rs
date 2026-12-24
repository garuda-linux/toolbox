//! An instance is known by its template, in the lists systemd really gives.

use toolbox_cli::args::{UnitArgs, UnitChange};
use toolbox_plan::UnitName;
use toolbox_system::testing::systemd::captured_unit_infos;

use super::*;

/// What `change` of `unit` on the captured system queues, or its refusal.
fn queued(change: UnitChange, unit: &str) -> Result<usize, String> {
    let args = UnitArgs {
        unit: UnitName::new(unit).unwrap(),
        user: false,
        confirm: Confirm::default(),
    };

    let sources = Sources {
        catalogs: &Catalogs::default(),
        system: &FakeSystem {
            units: captured_unit_infos().unwrap(),
            ..FakeSystem::default()
        },
        aur: &Copy::default(),
    };

    let mut changes = ChangeSet::default();
    build(
        &Queueable::Unit(change, &args),
        &sources,
        &system(),
        &mut changes,
    )
    .map(|()| changes.len())
    .map_err(|refused| refused.message().to_owned())
}

/// `dhclient@.service` has an `[Install]` section, `modprobe@.service`
/// has none, and systemd loaded neither instance.
#[test]
fn an_instance_of_a_template_is_known_with_and_without_an_install_section() {
    assert_eq!(queued(UnitChange::Enable, "dhclient@eth0.service"), Ok(1));
    assert_eq!(queued(UnitChange::Mask, "modprobe@xfs.service"), Ok(1));

    let refused = queued(UnitChange::Enable, "modprobe@xfs.service").unwrap_err();
    assert!(refused.contains("is static"), "{refused}");
}

#[test]
fn a_template_itself_is_no_unit_to_change() {
    let refused = queued(UnitChange::Enable, "dhclient@.service").unwrap_err();
    assert!(refused.starts_with("there is no unit"), "{refused}");

    let typo = queued(UnitChange::Enable, "dhclient_.service").unwrap_err();
    assert!(!typo.contains("dhclient@."), "{typo}");
}
