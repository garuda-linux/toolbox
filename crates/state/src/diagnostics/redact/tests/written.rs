//! Other ways to write a value: as systemd escapes it in a unit's name, in
//! an interface's name, in capitals or without its dashes.

use core::time::Duration;
use std::time::Instant;

use super::{HOST, JOURNAL, UUID, ada};
use crate::diagnostics::redact::redact;

const ESCAPED: &str = r"0f1e2d3c\x2d4b5a\x2d6978\x2d8796\x2da5b4c3d2e1f0";
const PLAIN: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";

/// The check of the capture's boot partition. Changed: `written` takes the
/// place of the unit's name after `systemd-fsck@dev-disk-by`.
fn unit(written: &str) -> String {
    let line = JOURNAL
        .lines()
        .find(|line| line.contains(r"unit=systemd-fsck@dev-disk-by\x2duuid-6438\x2dBB38"))
        .unwrap()
        .replace(r"\x2duuid-6438\x2dBB38", written);

    let redacted = redact(&line, &ada());
    let (_, rest) = redacted.text().split_once("@dev-disk-by").unwrap();
    let (name, _) = rest.split_once(" comm=").unwrap();

    name.to_owned()
}

#[track_caller]
fn check(cases: &[(&str, &str)]) {
    let wrong: Vec<_> = cases
        .iter()
        .map(|(written, wanted)| (unit(written), wanted))
        .filter(|(found, wanted)| found != *wanted)
        .collect();

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_disk_id_goes_as_systemd_writes_it() {
    check(&[
        (&format!(r"\x2duuid-{ESCAPED}"), r"\x2duuid-<uuid-1>"),
        (
            &format!(r"mapper-luks\x2d{ESCAPED}"),
            r"mapper-luks\x2d<uuid-1>",
        ),
        (&format!("-{ESCAPED}.service"), "-<uuid-1>.service"),
    ]);
}

#[test]
fn an_id_keeps_its_number_however_it_is_written() {
    let capitals = UUID.to_uppercase();

    check(&[(
        &format!(" {UUID} {ESCAPED} {PLAIN} {capitals}"),
        " <uuid-1> <uuid-1> <uuid-1> <uuid-1>",
    )]);
}

#[test]
fn an_id_without_dashes_goes_only_as_a_word() {
    let sha256 = PLAIN.repeat(2);

    check(&[
        (&format!("/journal/{PLAIN}/x"), "/journal/<uuid-1>/x"),
        (&format!("={sha256}"), &format!("={sha256}")),
        (&format!("=a{PLAIN}"), &format!("=a{PLAIN}")),
        (&format!("_{PLAIN}_1"), "_<uuid-1>_1"),
    ]);
}

/// The journal's folder is named by the machine ID.
#[test]
fn the_vm_s_machine_id_leaves_the_journal() {
    let id = "166ebd1238264e629ad6dc5f70645621";
    let redacted = redact(JOURNAL, &ada());

    assert!(JOURNAL.contains(id));
    assert!(!redacted.text().contains(id));
}

#[test]
fn a_hardware_address_goes_with_dashes_and_in_an_interface_name() {
    check(&[
        ("=52-55-55-1e-44-5b.", "=<mac-1>."),
        ("-enx5255551e445b.device", "-enx<mac-1>.device"),
        (" wlx5255551e445b: up", " wlx<mac-1>: up"),
        (
            " 52:55:55:1E:44:5B 52-55-55-1e-44-5b enx5255551e445b",
            " <mac-1> <mac-1> enx<mac-1>",
        ),
        ("=ff-ff-ff-ff-ff-ff", "=ff-ff-ff-ff-ff-ff"),
        (" wwx5255551e445b ibx5255551e445b", " wwx<mac-1> ibx<mac-1>"),
        ("/dev_52_55_55_1E_44_5B/sep1", "/dev_<mac-1>/sep1"),
        (".bluez_card.52_55_55_1E_44_5B", ".bluez_card.<mac-1>"),
        ("_de_52_55_55_1E_44_5B.", "_<mac-1>."),
        (" enxadd enx5255551e445b0", " enxadd enx5255551e445b0"),
    ]);
}

#[test]
fn the_host_name_goes_in_capitals_and_as_systemd_writes_it() {
    let capitals = HOST.to_uppercase();
    let escaped = HOST.replace('-', r"\x2d");

    check(&[
        (&format!("={capitals}."), "=<host>."),
        (&format!("-mnt-{escaped}.mount"), "-mnt-<host>.mount"),
        (
            &format!(r"-old\x2d{escaped}.mount"),
            r"-old\x2d<host>.mount",
        ),
    ]);
}

/// Target, sender and type as iptables documents them. No capture of a
/// firewall's line backs these.
#[test]
fn a_firewall_line_built_by_hand_names_two_addresses() {
    check(&[
        (
            " MAC=52:55:55:1e:44:5b:aa:bb:cc:dd:ee:01:08:00 SRC=",
            " MAC=<mac-1>:<mac-2>:08:00 SRC=",
        ),
        (
            "=ff:ff:ff:ff:ff:ff:52:55:55:1e:44:5b:08:00 52-55-55-1e-44-5b",
            "=ff:ff:ff:ff:ff:ff:<mac-1>:08:00 <mac-1>",
        ),
        ("=bb-aa-52-55-55-1e-44-5b", "=<mac-1>"),
        (&format!("={}00", "ab:".repeat(19)), "=<mac-1>"),
    ]);
}

/// The volume ID of an ISO image is its date.
#[test]
fn a_date_is_no_hardware_address() {
    check(&[
        ("/2026-11-08-12-05-07-00", "/2026-11-08-12-05-07-00"),
        ("/2026-52-55-55-1e-44-5b", "/2026-<mac-1>"),
        (
            "-capture-2026-11-08-12-05-07-52-55-55-1e-44-5b.pcap",
            "-capture-2026-11-<mac-1>.pcap",
        ),
    ]);
}

/// The Console redacts on the frame. Looking through all dates for each
/// address took 18 seconds here.
#[test]
fn a_text_full_of_dates_is_redacted_in_no_time() {
    let text = "/2026-11-08-12-05-07-00\n".repeat(60_000);
    let start = Instant::now();

    assert_eq!(redact(&text, &ada()).total(), 0);
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn an_address_keeps_its_number_however_it_is_written() {
    check(&[(
        " 2606:4700::1111 2606:4700:0:0:0:0:0:1111 2606:4700:0::1111",
        " <ip-1> <ip-1> <ip-1>",
    )]);
}

#[test]
fn an_id_beside_an_underscore_is_a_word() {
    check(&[
        (&format!("_{UUID}_x"), "_<uuid-1>_x"),
        ("_52:55:55:1e:44:5b_x", "_<mac-1>_x"),
        ("_8.8.4.4_x", "_<ip-1>_x"),
        ("_2606:4700:4700::1111_x", "_<ip-1>_x"),
    ]);
}

#[test]
fn both_ends_of_an_address_range_go() {
    check(&[
        ("=8.8.4.4-8.8.8.8", "=<ip-1>-<ip-2>"),
        ("=192.168.1.1-8.8.8.8.", "=192.168.1.1-<ip-1>."),
        ("=3.3.41.1-1.2", "=3.3.41.1-1.2"),
    ]);
}

/// The other forms of the user's name stay, as words would go with them.
#[test]
fn the_user_name_goes_only_as_it_is_written() {
    check(&[("=Ada ada_1 ada", "=Ada ada_1 <user>")]);
}
