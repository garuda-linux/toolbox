//! The values that a pattern finds: UUIDs, hardware addresses and public
//! internet addresses.

use core::net::{Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use regex::Regex;

use super::spans::{Found, Span, View};

/// Of a MAC with colons.
const MAC_LENGTH: usize = 17;

/// Also as systemd escapes it, and the machine ID's form without dashes.
static UUID: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"[[:xdigit:]]{8}(?:(?:-|\\x2d)[[:xdigit:]]{4}){3}(?:-|\\x2d)[[:xdigit:]]{12}",
        r"|[[:xdigit:]]{32}"
    ))
});

/// As it is written, as `BlueZ` names a device, or in an interface's name.
static MAC: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"[[:xdigit:]]{2}(?:(?::[[:xdigit:]]{2}){5}|(?:-[[:xdigit:]]{2}){5}|(?:_[[:xdigit:]]{2}){5})",
        r"|(?:enx|wlx|wwx|ibx)([[:xdigit:]]{12})"
    ))
});

/// The Ethernet header in a firewall's line: the MACs of the target and the
/// sender, then the type.
static HEADER: LazyLock<Regex> =
    LazyLock::new(|| pattern("[[:xdigit:]]{2}(?::[[:xdigit:]]{2}){13}"));

/// The volume ID of an ISO image. Its last six pairs look like a MAC.
static DATE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?:19|20)\d\d-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])-(?:[01]\d|2[0-3])(?:-[0-5]\d){2}-\d\d",
    )
});

/// Everything an IPv6 address can be part of, with the label before it and
/// the port or colon behind it.
static IPV6: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"[0-9A-Fa-f]*:[0-9A-Fa-f]*:[0-9A-Fa-f:]*(?:(?:\.\d{1,3}){3})?"));

static IPV4: LazyLock<Regex> = LazyLock::new(|| pattern(r"\d{1,3}(?:\.\d{1,3}){3}"));

pub(super) fn find(view: &View<'_>) -> Vec<Found> {
    let mut found = Vec::new();
    let text = |span: &Span| view.text.get(span.clone()).unwrap_or_default();

    let mut add = |span: Span, kind, key| {
        found.push(Found {
            span,
            kind,
            key: Some(key),
        });
    };

    for span in view.words(&UUID) {
        let digits = hex_digits(text(&span));
        add(span, "uuid", digits);
    }

    let dates = view.words(&DATE);

    let mut headers = view.words(&HEADER);
    headers.retain(|header| {
        let (before, behind) = view.around(header);
        !before.ends_with(':') && !behind.starts_with(':')
    });

    let mut macs = view.words(&MAC);
    macs.retain(|mac| {
        let next = headers.partition_point(|header| header.start <= mac.start);
        let in_header = next > 0
            && headers
                .get(next - 1)
                .is_some_and(|header| mac.start < header.end);

        // A MAC right behind a date starts inside it too, but ends later.
        let is_date = dates
            .binary_search_by_key(&mac.end, |date| date.end)
            .is_ok();

        !in_header && !is_date
    });

    for header in headers {
        macs.push(header.start..header.start + MAC_LENGTH);
        macs.push(header.start + MAC_LENGTH + 1..header.start + 2 * MAC_LENGTH + 1);
    }

    for span in macs {
        let digits = hex_digits(text(&span));

        if !matches!(digits.as_str(), "000000000000" | "ffffffffffff") {
            add(span, "mac", digits);
        }
    }

    for span in view.words(&IPV4) {
        let address = text(&span).parse::<Ipv4Addr>().ok();
        let address = address.filter(|address| !keeps_v4(*address) && stands_alone(view, &span));

        if let Some(address) = address {
            add(span, "ip", address.to_string());
        }
    }

    for run in IPV6.find_iter(view.text) {
        if let Some((span, address)) = ipv6_in(view, &run.range()) {
            add(span, "ip", address.to_string());
        }
    }

    found
}

#[expect(
    clippy::expect_used,
    reason = "a fixed pattern, which the tests compile"
)]
fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("the pattern compiles")
}

/// Where the address in a run of [`IPV6`] is. The run also holds a part of
/// the word in `node:2a00::1`, and the colon of a sentence, which makes the
/// colons at that edge odd.
fn ipv6_in(view: &View<'_>, run: &Span) -> Option<(Span, Ipv6Addr)> {
    let is_colon = |character: &char| *character == ':';

    let (before, behind) = view.around(run);
    let mut value = view.text.get(run.clone())?;
    let leading = value.chars().take_while(is_colon).count();
    let trailing = value.chars().rev().take_while(is_colon).count();

    if before.ends_with(char::is_alphanumeric) || leading % 2 == 1 {
        value = value.split_once(':')?.1;
    }

    let first = run.end - value.len();
    if behind.starts_with(char::is_alphanumeric) || trailing % 2 == 1 {
        value = value.rsplit_once(':')?.0;
    }

    let without_port = value
        .rsplit_once(':')
        .filter(|(_, port)| !port.is_empty())
        .map(|(address, _)| address);

    let (value, address) = [Some(value), without_port]
        .into_iter()
        .flatten()
        .find_map(|value| Some((value, value.parse::<Ipv6Addr>().ok()?)))?;

    // The IPv4 address inside has its own stand-in.
    let is_ipv4 = value.contains('.') && address.to_ipv4_mapped().is_some();

    (!is_ipv4 && !keeps_v6(address)).then_some((first..first + value.len(), address))
}

/// A dotted number inside a version (`3.3.41.1-1`) or a reverse zone
/// (`170.0.0.192.in-addr.arpa`) is no address.
fn stands_alone(view: &View<'_>, span: &Span) -> bool {
    let is_dotted = |character: char| character == '.' || character.is_ascii_digit();
    let is_address = |word: &str| word.trim_matches('.').parse::<Ipv4Addr>().is_ok();

    let (before, behind) = view.around(span);
    let from = before
        .strip_suffix('-')
        .and_then(|rest| rest.rsplit(|character| !is_dotted(character)).next());

    let to = behind
        .strip_prefix('-')
        .and_then(|rest| rest.split(|character| !is_dotted(character)).next());

    (!joins(before.chars().rev()) || from.is_some_and(is_address))
        && (!joins(behind.chars()) || to.is_some_and(is_address))
}

/// Whether the text goes on past a sign. A full stop that ends the sentence
/// and the arrow in `8.8.4.4->` do not count.
fn joins(mut outwards: impl Iterator<Item = char>) -> bool {
    outwards.next().is_some_and(|next| ".-".contains(next))
        && outwards.next().is_some_and(char::is_alphanumeric)
}

/// The digits of a UUID or hardware address, however they are parted.
fn hex_digits(value: &str) -> String {
    value
        .replace(r"\x2d", "")
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|digit| digit.to_ascii_lowercase())
        .collect()
}

/// Private, loopback and documentation addresses name no one.
const fn keeps_v4(address: Ipv4Addr) -> bool {
    address.is_private()
        || address.is_loopback()
        || address.is_unspecified()
        || address.is_documentation()
        || address.is_broadcast()
        || address.is_multicast()
}

/// Unique local, loopback and documentation addresses name no one. A
/// link-local one goes: it is often made of the MAC.
const fn keeps_v6(address: Ipv6Addr) -> bool {
    let [first, second, ..] = address.segments();

    address.is_loopback()
        || address.is_unspecified()
        || address.is_multicast()
        || first & 0xfe00 == 0xfc00
        || (first == 0x2001 && second == 0x0db8)
}
