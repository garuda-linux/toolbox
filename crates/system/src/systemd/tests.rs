mod files;
mod instances;
mod reloads;

use std::collections::BTreeSet;
use std::path::PathBuf;

use toolbox_plan::UnitName;
use toolbox_state::services::{ActiveState, FileState, Reload, UnitInfo};
use toolbox_state::testing::services::IMAGE_SSHD_SERVICE;
use toolbox_text::OutsideText;
use zbus::zvariant::Type as _;

use super::{LISTED_TYPES, ListUnitsRow, UnitFileRow, unit_infos};
use crate::testing::systemd::{LIST_UNIT_FILES_JSON, LIST_UNITS_JSON};

/// The captures are `{"type": <signature>, "data": [<the one array>]}`.
fn reply(json: &str) -> serde_json::Value {
    serde_json::from_str(json).unwrap()
}

fn captured_units() -> Vec<ListUnitsRow> {
    serde_json::from_value(reply(LIST_UNITS_JSON)["data"][0].take()).unwrap()
}

fn captured_files() -> Vec<UnitFileRow> {
    serde_json::from_value(reply(LIST_UNIT_FILES_JSON)["data"][0].take()).unwrap()
}

/// A unit file that cannot be read.
fn undescribed(_path: &str) -> Option<OutsideText> {
    None
}

/// The units without an enabled instance and without a readable unit file.
fn infos_of(units: Vec<ListUnitsRow>, files: Vec<UnitFileRow>) -> Vec<UnitInfo> {
    unit_infos(units, files, &BTreeSet::new(), undescribed)
}

fn captured_infos() -> Vec<UnitInfo> {
    infos_of(captured_units(), captured_files())
}

fn captured_unit(name: &str) -> ListUnitsRow {
    captured_units()
        .into_iter()
        .find(|row| row.0 == name)
        .unwrap()
}

fn captured_file(name: &str) -> UnitFileRow {
    captured_files()
        .into_iter()
        .find(|(path, _)| path.ends_with(&format!("/{name}")))
        .unwrap()
}

#[expect(
    clippy::too_many_arguments,
    reason = "a row of the tests names every field of the unit"
)]
fn info(
    name: &str,
    description: &str,
    active: ActiveState,
    sub: &str,
    file_state: FileState,
    path: Option<&str>,
) -> UnitInfo {
    UnitInfo {
        name: UnitName::new(name).unwrap(),
        description: toolbox_text::plain(description),
        active,
        sub_state: sub.to_owned(),
        file_state,
        reload: Reload::Unknown,
        file: path.map(PathBuf::from),
    }
}

fn found<'a>(infos: &'a [UnitInfo], name: &str) -> Option<&'a UnitInfo> {
    infos.iter().find(|info| info.name.as_str() == name)
}

fn names(infos: &[UnitInfo]) -> Vec<&str> {
    infos.iter().map(|info| info.name.as_str()).collect()
}

#[test]
fn the_rows_match_the_manager_signatures() {
    assert_eq!(Vec::<ListUnitsRow>::SIGNATURE.to_string(), "a(ssssssouso)");
    assert_eq!(Vec::<UnitFileRow>::SIGNATURE.to_string(), "a(ss)");
    assert_eq!(reply(LIST_UNITS_JSON)["type"], "a(ssssssouso)");
    assert_eq!(reply(LIST_UNIT_FILES_JSON)["type"], "a(ss)");
}

#[test]
fn loaded_units_take_their_file_state_by_file_name() {
    let infos = captured_infos();

    assert_eq!(
        found(&infos, "sshd.service"),
        Some(&info(
            "sshd.service",
            "OpenSSH Daemon",
            ActiveState::Active,
            "running",
            FileState::Enabled,
            Some("/usr/lib/systemd/system/sshd.service")
        ))
    );
    assert_eq!(
        found(&infos, "sshd-unix-local.socket"),
        Some(&info(
            "sshd-unix-local.socket",
            "OpenSSH Server Socket (systemd-ssh-generator, AF_UNIX Local)",
            ActiveState::Active,
            "listening",
            FileState::Generated,
            Some("/run/systemd/generator/sshd-unix-local.socket")
        ))
    );
}

#[test]
fn unit_files_that_never_loaded_are_listed_as_dead() {
    assert_eq!(
        found(&captured_infos(), "iptables.service"),
        Some(&info(
            "iptables.service",
            "",
            ActiveState::Inactive,
            "dead",
            FileState::Disabled,
            Some("/usr/lib/systemd/system/iptables.service")
        ))
    );
}

#[test]
fn only_services_sockets_and_timers_are_listed() {
    let infos = captured_infos();

    assert!(
        names(&infos)
            .iter()
            .all(|name| LISTED_TYPES.iter().any(|suffix| name.ends_with(suffix))),
        "{:?}",
        names(&infos)
    );
    assert!(found(&infos, "systemd-storage-fs.socket").is_some());
    assert!(found(&infos, "user-1000.slice").is_none());
}

#[test]
fn timers_are_listed_running_or_not() {
    let infos = captured_infos();

    assert_eq!(
        found(&infos, "man-db.timer"),
        Some(&info(
            "man-db.timer",
            "Daily man-db regeneration",
            ActiveState::Active,
            "waiting",
            FileState::Disabled,
            Some("/usr/lib/systemd/system/man-db.timer")
        ))
    );
    assert_eq!(
        found(&infos, "fstrim.timer").map(|unit| (unit.active, unit.file_state)),
        Some((ActiveState::Inactive, FileState::Disabled))
    );
    assert!(
        found(&infos, "systemd-sysupdate.timer").is_none(),
        "an alias"
    );
}

/// An instance systemd has not loaded is known only by its template.
#[test]
fn templates_are_listed_beside_their_loaded_instances() {
    let infos = captured_infos();

    assert_eq!(
        found(&infos, "modprobe@.service").map(|unit| (unit.active, unit.file_state)),
        Some((ActiveState::Inactive, FileState::Static))
    );
    assert!(found(&infos, "getty@.service").is_some());
    assert!(found(&infos, "getty@tty1.service").is_some());
    assert!(found(&infos, "serial-getty@ttyS0.service").is_some());
}

/// The Lima lists with a made-up `-bad.service` row and a unit file whose
/// path holds a space.
#[test]
fn units_that_were_not_found_or_have_odd_names_are_skipped() {
    let mut units = captured_units();
    let mut files = captured_files();
    let mut bad = captured_unit("sshd.service");

    bad.0 = "-bad.service".to_owned();
    units.push(bad);
    files.push((
        "/etc/systemd/system/with space.service".to_owned(),
        "enabled".to_owned(),
    ));

    let infos = infos_of(units, files);

    assert!(found(&infos, "sshd-keygen.service").is_none());
    assert!(found(&infos, "rc-local.service").is_none());
    assert!(found(&infos, "-bad.service").is_none());
    assert!(!names(&infos).iter().any(|name| name.contains(' ')));
}

/// An alias names a unit that is listed under its own name already.
#[test]
fn aliases_are_not_listed_twice() {
    let infos = captured_infos();

    assert!(found(&infos, "dbus-org.freedesktop.network1.service").is_none());
    assert!(found(&infos, "dbus-org.freedesktop.home1.service").is_none());
    assert_eq!(
        found(&infos, "systemd-networkd.service").map(|info| info.file_state),
        Some(FileState::Enabled)
    );
}

#[test]
fn masked_failed_and_transient_units_keep_their_states() {
    let infos = captured_infos();

    assert_eq!(
        [
            "toolbox-fixture-failed.service",
            "toolbox-fixture-masked.service",
            "systemd-firstboot.service",
            "toolbox-fixture-runtime.service",
        ]
        .map(|name| found(&infos, name).cloned()),
        [
            Some(info(
                "toolbox-fixture-failed.service",
                "[systemd-run] /usr/bin/false",
                ActiveState::Failed,
                "failed",
                FileState::Transient,
                Some("/run/systemd/transient/toolbox-fixture-failed.service")
            )),
            Some(info(
                "toolbox-fixture-masked.service",
                "",
                ActiveState::Inactive,
                "dead",
                FileState::Masked,
                Some("/etc/systemd/system/toolbox-fixture-masked.service")
            )),
            Some(info(
                "systemd-firstboot.service",
                "systemd-firstboot.service",
                ActiveState::Inactive,
                "dead",
                FileState::Masked,
                Some("/etc/systemd/system/systemd-firstboot.service")
            )),
            Some(info(
                "toolbox-fixture-runtime.service",
                "toolbox fixture",
                ActiveState::Inactive,
                "dead",
                FileState::Enabled,
                Some("/usr/lib/systemd/system/toolbox-fixture-runtime.service")
            )),
        ]
    );
}

/// The Lima sshd row twice, the second one changed, and its file once
/// more as masked in `/etc`.
#[test]
fn duplicates_are_listed_once_with_the_first_answer() {
    let mut other = captured_unit("sshd.service");

    other.1 = "Other".to_owned();
    other.3 = "inactive".to_owned();
    other.4 = "dead".to_owned();

    let units = vec![captured_unit("sshd.service"), other];
    let files = vec![
        (
            "/etc/systemd/system/sshd.service".to_owned(),
            "masked".to_owned(),
        ),
        captured_file("sshd.service"),
    ];

    assert_eq!(
        infos_of(units, files),
        [info(
            "sshd.service",
            "OpenSSH Daemon",
            ActiveState::Active,
            "running",
            FileState::Masked,
            Some("/etc/systemd/system/sshd.service")
        )]
    );
}

/// The Lima sshd file unloaded, its copy in `/etc` the one systemd reads.
#[test]
fn a_unit_that_never_loaded_takes_its_description_from_its_file() {
    let (usr, enabled) = captured_file("sshd.service");
    let etc = usr.replace("/usr/lib/systemd/system/", "/etc/systemd/system/");
    let describe = |path: &str| {
        (path == "/etc/systemd/system/sshd.service")
            .then(|| toolbox_state::services::unit_file_description(IMAGE_SSHD_SERVICE))
            .flatten()
    };

    assert_eq!(
        unit_infos(
            Vec::new(),
            vec![(usr, enabled.clone()), (etc, enabled)],
            &BTreeSet::new(),
            describe
        ),
        [info(
            "sshd.service",
            "OpenSSH Daemon",
            ActiveState::Inactive,
            "dead",
            FileState::Enabled,
            Some("/etc/systemd/system/sshd.service")
        )]
    );
}

/// A loaded unit keeps what systemd says, its file is not read.
#[test]
fn a_loaded_unit_keeps_the_description_of_systemd() {
    let read = core::cell::RefCell::new(Vec::new());
    unit_infos(
        captured_units(),
        captured_files(),
        &BTreeSet::new(),
        |path: &str| {
            read.borrow_mut().push(path.to_owned());
            None
        },
    );
    let read = read.into_inner();

    assert!(read.contains(&"/usr/lib/systemd/system/iptables.service".to_owned()));
    assert!(!read.iter().any(|path| path.ends_with("/sshd.service")));
}

#[test]
fn unknown_folders_rank_after_the_known_ones() {
    assert_eq!(super::precedence("/opt/units/a.service"), 3);
}

/// A package's unit file sets its description, so it is outside text.
#[test]
fn a_unit_description_loses_a_bidi_override_and_a_zero_width_joiner() {
    let mut units = captured_units();
    let service = units
        .iter_mut()
        .find(|row| row.0.ends_with(".service") && !row.1.is_empty())
        .unwrap();

    let name = service.0.clone();
    let description = service.1.clone();

    // Changed: the first service's description gains both characters.
    service.1 = format!("\u{202e}{description}\u{200d}");

    let infos = infos_of(units, captured_files());

    assert_eq!(
        found(&infos, &name).map(|info| info.description.as_str()),
        Some(description.as_str())
    );
}
