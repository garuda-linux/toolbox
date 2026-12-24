use super::{unit_description, unit_file_description};
use crate::testing::services::IMAGE_SSHD_SERVICE;

/// Files of the Garuda distrobox image, from `/usr/lib/systemd/system`.
const JOURNALD_SOCKET: &str = include_str!("fixtures/image/systemd-journald.socket");
const PCROSSEPARATOR_SERVICE: &str = include_str!("fixtures/image/systemd-pcrosseparator.service");

fn described(text: &str) -> Option<String> {
    unit_file_description(text).map(|description| description.as_str().to_owned())
}

#[test]
fn a_unit_file_names_its_description() {
    assert_eq!(
        described(IMAGE_SSHD_SERVICE).as_deref(),
        Some("OpenSSH Daemon")
    );
    assert_eq!(
        described(JOURNALD_SOCKET).as_deref(),
        Some("Journal Sockets")
    );
    assert_eq!(
        described(PCROSSEPARATOR_SERVICE).as_deref(),
        Some("TPM PCR OS Separator")
    );
}

#[test]
fn a_file_without_a_description_has_none() {
    let edited = IMAGE_SSHD_SERVICE.replace("Description=OpenSSH Daemon\n", "");

    assert_eq!(described(&edited), None);
}

/// A masked unit's file is a link to `/dev/null`.
#[test]
fn an_empty_file_has_no_description() {
    assert_eq!(described(""), None);
}

#[test]
fn an_empty_assignment_resets_the_description() {
    let edited = IMAGE_SSHD_SERVICE.replace(
        "Description=OpenSSH Daemon\n",
        "Description=OpenSSH Daemon\nDescription=\n",
    );

    assert_eq!(described(&edited), None);
}

#[test]
fn the_last_assignment_wins() {
    let edited = IMAGE_SSHD_SERVICE.replace(
        "Description=OpenSSH Daemon\n",
        "Description=OpenSSH Daemon\nDescription = Secure Shell\n",
    );

    assert_eq!(described(&edited).as_deref(), Some("Secure Shell"));
}

#[test]
fn a_description_outside_the_unit_section_does_not_count() {
    let edited = IMAGE_SSHD_SERVICE
        .replace("Description=OpenSSH Daemon\n", "")
        .replace("[Install]\n", "[Install]\nDescription=Elsewhere\n");

    assert_eq!(described(&edited), None);
}

#[test]
fn a_commented_description_does_not_count() {
    let edited = IMAGE_SSHD_SERVICE.replace("Description=", "#Description=");

    assert_eq!(described(&edited), None);
}

#[test]
fn tabs_in_a_description_part_its_words() {
    assert_eq!(unit_description("a\tb\t\tc").as_str(), "a b c");
    assert_eq!(unit_description("\tOpenSSH Daemon\t"), *"OpenSSH Daemon");
    assert_eq!(
        described("[Unit]\nDescription=a\tb\n").as_deref(),
        Some("a b")
    );
}
