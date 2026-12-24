use core::net::IpAddr;

use clap::Parser as _;
use toolbox_cli::args::{Cli, Command, Group, TweaksCommand};
use toolbox_core::domains::{Dns, GarudaUpdateFlags, Hblock, WifiBackends};
use toolbox_core::testing::features::tweaks::system;
use toolbox_core::{ChangeSet, Single};
use toolbox_plan::{DnsProvider, GarudaUpdateFlag, Toggle, WifiBackend};
use toolbox_state::Snapshot;
use toolbox_state::settings::CurrentDns;

use super::{listing, onto, rows, unchanged};

fn tweak(words: &[&str]) -> TweaksCommand {
    let argv = ["garuda-toolbox", "tweaks"]
        .into_iter()
        .chain(words.iter().copied());

    match Cli::try_parse_from(argv).unwrap().command {
        Some(Command::Tweaks(Group(command))) => command,
        other => panic!("not a tweak: {other:?}"),
    }
}

fn queued(words: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    onto(&tweak(words), &system(), &mut changes).unwrap();
    changes
}

#[test]
fn each_tweak_queues_the_wish_the_page_queues() {
    assert_eq!(
        queued(&["dns", "cloudflare"]).wish::<Dns>(&Single),
        Some(&DnsProvider::Cloudflare)
    );
    assert_eq!(
        queued(&["wifi-backend", "iwd"]).wish::<WifiBackends>(&Single),
        Some(&WifiBackend::Iwd)
    );
    assert_eq!(
        queued(&["hblock", "on"]).wish::<Hblock>(&Single),
        Some(&Toggle::On)
    );
    assert_eq!(
        queued(&["update-flag", "skip-mirrorlist", "on"])
            .wish::<GarudaUpdateFlags>(&GarudaUpdateFlag::SkipMirrorlist),
        Some(&Toggle::On)
    );
}

#[test]
fn what_the_system_has_already_queues_nothing() {
    for words in [
        ["dns", "google"].as_slice(),
        &["wifi-backend", "wpa-supplicant"],
        &["hblock", "off"],
        &["update-flag", "update-aur", "on"],
    ] {
        assert!(queued(words).is_empty(), "{words:?}");
    }
}

#[test]
fn a_name_the_page_lacks_is_no_command() {
    let argv = ["garuda-toolbox", "tweaks", "dns", "opendns"];

    Cli::try_parse_from(argv).unwrap_err();
}

#[test]
fn the_list_shows_each_tweak_as_it_is_now() {
    let shown: Vec<(String, String)> = rows(&system())
        .into_iter()
        .map(|row| (row.command, row.value))
        .collect();

    assert_eq!(
        shown,
        [
            ("dns", "google"),
            ("wifi-backend", "wpa-supplicant"),
            ("hblock", "off"),
            ("update-flag skip-mirrorlist", "off"),
            ("update-flag update-aur", "on"),
            ("update-flag pacman-noconfirm", "off"),
            ("update-flag no-check-space", "off"),
        ]
        .map(|(id, value)| (id.to_owned(), value.to_owned()))
    );
}

/// A server of no known provider, and picking a provider from it.
#[test]
fn a_custom_dns_server_shows_with_its_address() {
    let mut custom = system();
    custom.insert(CurrentDns::Custom(IpAddr::from([192, 168, 5, 2])));

    let dns = rows(&custom).into_iter().next().unwrap();
    assert_eq!(
        (dns.id.as_str(), dns.value.as_str()),
        ("dns", "custom 192.168.5.2")
    );

    let mut changes = ChangeSet::default();
    onto(&tweak(&["dns", "google"]), &custom, &mut changes).unwrap();
    assert_eq!(changes.wish::<Dns>(&Single), Some(&DnsProvider::Google));
}

#[test]
fn a_part_not_read_yet_says_so() {
    let shown = rows(&Snapshot::default());

    assert!(shown.iter().all(|row| row.value == "not read"));
}

/// A row's mark comes from its value's kind: a switch is on or off, a
/// provider has no state of its own, a value not read is unknown.
#[test]
fn each_tweak_is_marked_by_what_it_holds() {
    use toolbox_cli::output::Mark;

    let marks: Vec<(String, Mark)> = rows(&system())
        .into_iter()
        .map(|row| (row.command, row.mark))
        .collect();

    assert_eq!(
        marks,
        [
            ("dns", Mark::Blank),
            ("wifi-backend", Mark::Blank),
            ("hblock", Mark::Off),
            ("update-flag skip-mirrorlist", Mark::Off),
            ("update-flag update-aur", Mark::On),
            ("update-flag pacman-noconfirm", Mark::Off),
            ("update-flag no-check-space", Mark::Off),
        ]
        .map(|(id, mark)| (id.to_owned(), mark))
    );

    assert!(
        rows(&Snapshot::default())
            .iter()
            .all(|row| row.mark == Mark::Unknown)
    );
}

#[test]
fn the_list_title_counts_the_tweaks() {
    let all = rows(&system());

    let listing = listing(&all.iter().collect::<Vec<_>>());

    assert_eq!(listing.summary.as_deref(), Some("7"));
}

/// The text names the command words, JSON the word that names the tweak.
#[test]
fn each_id_in_json_is_one_word_the_command_takes() {
    for row in rows(&system()) {
        let said = serde_json::to_value(&row).unwrap();
        let id = said["id"].as_str().unwrap();
        let words: Vec<&str> = row.command.split(' ').chain([row.value.as_str()]).collect();

        assert!(!id.contains(' '), "{id}");
        assert_eq!(words[words.len() - 2], id);
        tweak(&words);
    }
}

#[test]
fn a_tweak_set_already_says_why_there_is_nothing_to_do() {
    let command = tweak(&["hblock", "off"]);
    let snapshot = system();

    let refused = crate::change::fresh(
        || unchanged(&command, &snapshot),
        |changes| onto(&command, &snapshot, changes),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), toolbox_cli::Exit::Success);
    assert_eq!(refused.message(), "Nothing to do: hblock is off already.");
}
