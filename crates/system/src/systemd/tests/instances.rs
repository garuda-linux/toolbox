use std::collections::BTreeSet;

use toolbox_plan::UnitName;
use toolbox_state::services::{ActiveState, FileState};

use super::{captured_files, captured_infos, captured_units, found, infos_of, undescribed};
use crate::systemd::unit_infos;

fn unit(name: &str) -> UnitName {
    UnitName::new(name).unwrap()
}

/// `getty@tty1.service` runs in the capture and `getty@.service` is
/// enabled, with no link that names the instance.
#[test]
fn a_loaded_instance_no_link_names_does_not_start_at_boot() {
    let infos = captured_infos();
    let getty = found(&infos, "getty@tty1.service").unwrap();

    assert_eq!(getty.active, ActiveState::Active);
    assert_eq!(getty.file_state, FileState::Disabled);
}

#[test]
fn a_linked_instance_starts_at_boot_loaded_or_not() {
    let linked = BTreeSet::from([unit("getty@tty1.service"), unit("getty@tty9.service")]);

    let infos = unit_infos(captured_units(), captured_files(), &linked, undescribed);

    for (name, active) in [
        ("getty@tty1.service", ActiveState::Active),
        ("getty@tty9.service", ActiveState::Inactive),
    ] {
        let getty = found(&infos, name).unwrap();

        assert_eq!(
            (getty.active, getty.file_state),
            (active, FileState::Enabled)
        );
    }
}

/// The capture without the row of the template.
#[test]
fn an_instance_without_a_template_file_has_an_unknown_file_state() {
    let mut files = captured_files();

    files.retain(|file| !file.0.ends_with("/getty@.service"));

    let infos = infos_of(captured_units(), files);

    assert_eq!(
        found(&infos, "getty@tty1.service").map(|getty| getty.file_state),
        Some(FileState::Unknown)
    );
}
