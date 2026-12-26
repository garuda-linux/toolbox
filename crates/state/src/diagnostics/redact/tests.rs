mod dropped;
mod mixed;
mod written;

use super::{Known, KnownUser, redact};

/// `journalctl -e`, `dmesg --color=always` and `/var/log/pacman.log` of
/// the Garuda Lima VM. Its user's name is replaced by `user`, its disk
/// UUIDs by `x`.
const JOURNAL: &str = include_str!("../fixtures/installed/journal.txt");
const DMESG: &str = include_str!("../fixtures/installed/dmesg.txt");
const PACMAN_LOG: &str = include_str!("../fixtures/installed/pacman.log");

const HOST: &str = "lima-garuda-toolbox-it";
const MAC: &str = "52:55:55:1e:44:5b";
const UUID: &str = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";

fn ada() -> Known {
    Known {
        user: KnownUser::Named("ada".to_owned()),
        ..lima()
    }
}

fn lima() -> Known {
    Known {
        user: KnownUser::Named("user".to_owned()),
        host: Some(HOST.to_owned()),
        home: Some("/home/user.guest".to_owned()),
        serials: Vec::new(),
    }
}

#[test]
fn the_vm_s_names_and_hardware_address_leave_the_journal() {
    let redacted = redact(JOURNAL, &lima());

    for gone in [HOST, MAC, "/home/user.guest", "139.162.152.20"] {
        assert!(JOURNAL.contains(gone), "{gone} not in the capture");
        assert!(!redacted.text().contains(gone), "{gone} stayed");
    }

    assert!(redacted.text().contains("<home>/.profile"));
    assert!(redacted.text().contains("<mac-1>"));
    assert_eq!(
        redacted.text().matches("<host>").count(),
        JOURNAL.matches(HOST).count()
    );
}

/// The VM's link-local address carries its MAC (EUI-64), the private one
/// says nothing about who sent the report.
#[test]
fn link_local_goes_and_private_addresses_stay() {
    let redacted = redact(JOURNAL, &lima());

    assert!(JOURNAL.contains("fe80::5055:55ff:fe1e:445b"));
    assert!(!redacted.text().contains("fe80::5055:55ff:fe1e:445b"));
    assert!(redacted.text().contains("192.168.5.15"));
    assert!(
        redact(DMESG, &lima())
            .text()
            .contains("hostname=192.168.5.2")
    );
}

#[test]
fn versions_and_reverse_zones_are_no_addresses() {
    assert!(!redact(PACMAN_LOG, &lima()).text().contains("<ip-"));
    assert!(
        redact(JOURNAL, &lima())
            .text()
            .contains("170.0.0.192.in-addr.arpa")
    );
}

/// The journal's line of the time server, from its address on. Changed:
/// `written` takes the place of the server's own address.
fn contacted(written: &str) -> String {
    let line = JOURNAL
        .lines()
        .find(|line| line.contains("139.162.152.20:123"))
        .unwrap()
        .replace("139.162.152.20:123", written);

    let redacted = redact(&line, &lima());
    let (_, rest) = redacted
        .text()
        .split_once("Contacted time server ")
        .unwrap();

    rest.strip_suffix(" (2.arch.pool.ntp.org).")
        .unwrap()
        .to_owned()
}

/// Only `address`, at the `@` of each of `lines`, gets a stand-in.
#[track_caller]
fn goes(address: &str, lines: &[&str]) {
    for line in lines {
        assert_eq!(
            contacted(&line.replace('@', address)),
            line.replace('@', "<ip-1>"),
            "{address}"
        );
    }
}

#[test]
fn an_ipv6_address_goes_whatever_stands_around_it() {
    let around = [
        "@: refused",
        "@.",
        "@,",
        "[@]:443",
        "@.443",
        "@%eth0",
        "@/64",
        "@->@",
        "@-@",
        "addr:@",
        "node:@",
        "(eth0):@",
        "@:refused",
        "@:error",
    ];

    for address in [
        "2606:4700:4700::1111",
        "2606:4700:4700::",
        "2606:4700:0:0:0:0:0:1111",
        "fe80::5055:55ff:fe1e:445b",
        "::ffff:808:404",
        "64:ff9b::8.8.4.4",
    ] {
        goes(address, &around);
    }

    goes("2606:4700:4700::1111", &["@:50000"]);
    goes("2606:4700:0:0:0:0:0:1111", &["@:443"]);
}

#[test]
fn an_ipv4_address_goes_whatever_stands_around_it() {
    goes(
        "8.8.4.4",
        &[
            "@.",
            "@...",
            "@: refused",
            "@:53",
            "@/24",
            "(@)",
            "@,",
            "addr=@;",
            "@#dns.google.",
            "@->@",
            "@- gone",
        ],
    );
}

#[test]
fn versions_and_kept_ipv4_addresses_stay() {
    for stays in [
        "3.3.41.1-1",
        "1:1.4.36.0-1.",
        "4.4.8.8.in-addr.arpa.",
        "foo-8.8.4.4",
        "8.8.4.4.1",
        "192.168.5.3.",
        "127.0.0.1:631",
    ] {
        assert_eq!(contacted(stays), stays);
    }
}

/// The IPv4 address keeps its stand-in when a dual-stack socket names it.
#[test]
fn a_mapped_address_is_the_ipv4_one() {
    goes("8.8.4.4", &["::ffff:@ for @", "[::ffff:@]:443"]);
    assert_eq!(contacted("::ffff:192.168.5.3"), "::ffff:192.168.5.3");
}

#[test]
fn times_paths_and_kept_ipv6_addresses_stay() {
    for stays in [
        "21:46:07",
        "21:46:07: 0000:00:1f.2: add",
        "core::fmt::Debug",
        "node::add",
        "node::add::bad",
        "add::bad::node",
        "::1: refused",
        "[::1]:631",
        "[::]:22",
        "2001:db8::1: refused",
        "fd00::1.",
    ] {
        assert_eq!(contacted(stays), stays);
    }
}

/// The journal's line, edited to end in the value in place of the address.
#[test]
fn a_name_serial_or_hardware_address_goes_at_the_end_of_a_sentence() {
    let line = JOURNAL
        .lines()
        .find(|line| line.ends_with("for DNS server 192.168.5.3."))
        .unwrap();

    let known = Known {
        serials: vec!["PF3XYZ12".to_owned()],
        ..lima()
    };

    for value in [HOST, "user", MAC, "PF3XYZ12"] {
        for end in [".", ":", ": gone"] {
            let line = line.replace("192.168.5.3.", &format!("{value}{end}"));
            let redacted = redact(&line, &known);
            let redacted = redacted.text();

            assert!(redacted.ends_with(&format!(">{end}")), "{redacted}");
        }
    }
}

/// Changed: lines with an IPv6 address, a UUID, a serial and a second
/// public address inserted after the capture's first line.
#[test]
fn inserted_values_get_stable_numbered_placeholders() {
    let (first, rest) = DMESG.split_once('\n').unwrap();
    let inserted = format!(
        "{first}\nfrom 2a01:4f8:c0c:1234::1 and 2001:db8::1 and ::1\n\
         disk {UUID} serial PF3XYZ12\n\
         again 2a01:4f8:c0c:1234::1 then 8.8.4.4\n{rest}"
    );

    let known = Known {
        serials: vec!["PF3XYZ12".to_owned()],
        ..lima()
    };

    let redacted = redact(&inserted, &known);

    assert!(
        redacted
            .text()
            .contains("from <ip-1> and 2001:db8::1 and ::1")
    );
    assert!(redacted.text().contains("disk <uuid-1> serial <serial-1>"));
    assert!(redacted.text().contains("again <ip-1> then <ip-2>"));
    assert_eq!(redacted.text().matches("<ip-").count(), 3);
}

#[test]
fn a_name_inside_a_word_stays() {
    let known = Known {
        user: KnownUser::Named("ada".to_owned()),
        ..Known::default()
    };

    let redacted = redact("unicode for ada", &known);

    assert_eq!(redacted.text(), "unicode for <user>");
    assert_eq!(redacted.total(), 1);
}

/// Signs also stand in names and addresses, so a joiner between two of
/// them splits one too.
#[test]
fn a_value_split_by_joiners_is_redacted() {
    let known = Known {
        user: KnownUser::Named("ada_-b".to_owned()),
        ..Known::default()
    };

    for (text, clean) in [
        ("for a\u{200d}da_-b", "for <user>"),
        ("for a\u{200d}\u{200d}da_-b", "for <user>"),
        ("for a\u{200b}\u{200d}da_-b", "for <user>"),
        ("for ada_\u{200d}-b", "for <user>"),
        ("\u{200d}ada_-b\u{200d}", "<user>"),
        ("from 2a01:4f8:\u{200d}:1", "from <ip-1>"),
    ] {
        assert_eq!(redact(text, &known).text(), clean, "{text:?}");
    }
}

#[test]
fn a_user_name_nobody_could_read_is_told() {
    let known = Known {
        user: KnownUser::Unread,
        ..lima()
    };

    assert!(redact(JOURNAL, &known).user_unread());
    assert!(!redact(JOURNAL, &lima()).user_unread());
}
