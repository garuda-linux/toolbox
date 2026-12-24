//! The file each unit is read from, captured in the Garuda VM after a
//! unit file was written to `/etc/systemd/system` and one to the user's
//! `~/.config/systemd/user`.

use std::path::Path;

use super::super::UnitFileRow;
use super::{ActiveState, FileState, captured_file, found, info, infos_of, reply};

const SYSTEM_FILES: &str = include_str!("../fixtures/installed/list-unit-files-local.json");
const USER_FILES: &str = include_str!("../fixtures/installed/user-list-unit-files-local.json");

fn files(json: &str) -> Vec<UnitFileRow> {
    serde_json::from_value(reply(json)["data"][0].take()).unwrap()
}

fn file_of(files: Vec<UnitFileRow>, name: &str) -> Option<String> {
    let infos = infos_of(Vec::new(), files);

    found(&infos, name)
        .and_then(|unit| unit.file.as_deref())
        .map(|path| path.display().to_string())
}

#[test]
fn each_unit_keeps_the_path_of_its_file() {
    assert_eq!(
        file_of(files(SYSTEM_FILES), "local-backup.service").as_deref(),
        Some("/etc/systemd/system/local-backup.service")
    );
    assert_eq!(
        file_of(files(SYSTEM_FILES), "sshd.service").as_deref(),
        Some("/usr/lib/systemd/system/sshd.service")
    );
    assert_eq!(
        file_of(files(USER_FILES), "local-sync.service").as_deref(),
        Some("/home/user/.config/systemd/user/local-sync.service")
    );
}

/// systemd reads the user's own folder before the packages' one.
#[test]
fn the_users_own_file_wins_over_the_packaged_one() {
    let mut rows = files(USER_FILES);
    rows.push((
        "/usr/lib/systemd/user/local-sync.service".to_owned(),
        "disabled".to_owned(),
    ));

    let infos = infos_of(Vec::new(), rows);
    let unit = found(&infos, "local-sync.service").unwrap();

    assert_eq!(
        unit.file.as_deref(),
        Some(Path::new(
            "/home/user/.config/systemd/user/local-sync.service"
        ))
    );
}

/// The Lima sshd file with copies of it in `/run` and `/etc`.
#[test]
fn the_file_state_follows_the_systemd_precedence() {
    let (usr, enabled) = captured_file("sshd.service");
    let copy = |folder: &str, state: &str| {
        (
            usr.replace("/usr/lib/systemd/system/", folder),
            state.to_owned(),
        )
    };

    let dead_sshd = |file, path| {
        [info(
            "sshd.service",
            "",
            ActiveState::Inactive,
            "dead",
            file,
            Some(path),
        )]
    };

    assert_eq!(usr, "/usr/lib/systemd/system/sshd.service");
    assert_eq!(
        infos_of(
            Vec::new(),
            vec![
                (usr.clone(), enabled.clone()),
                copy("/run/systemd/system/", "disabled"),
                copy("/etc/systemd/system/", "masked"),
            ]
        ),
        dead_sshd(FileState::Masked, "/etc/systemd/system/sshd.service")
    );
    assert_eq!(
        infos_of(
            Vec::new(),
            vec![
                (usr.clone(), enabled),
                copy("/run/systemd/system/", "masked"),
            ]
        ),
        dead_sshd(FileState::Masked, "/run/systemd/system/sshd.service")
    );
}

/// Its link to `/dev/null` lies in `/run/systemd/generator`.
#[test]
fn a_mask_made_at_runtime_is_told_from_a_lasting_one() {
    let infos = infos_of(Vec::new(), files(SYSTEM_FILES));

    let state = |name: &str| found(&infos, name).map(|unit| unit.file_state);

    assert_eq!(
        state("NetworkManager-initrd.service"),
        Some(FileState::MaskedRuntime)
    );
    assert_eq!(state("wpa_supplicant.service"), Some(FileState::Masked));
}
