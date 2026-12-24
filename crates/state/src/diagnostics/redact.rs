//! A report without what names the person or the machine: their user and
//! host name, the home folder, hardware addresses, public IP addresses,
//! UUIDs and serials. One value keeps one stand-in through the whole
//! report, so the helpers who read it still see that two lines speak of
//! one disk.

#[cfg(test)]
mod tests;

use core::fmt::Write as _;
use core::net::{Ipv4Addr, Ipv6Addr};
use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

static UUID: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\b[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}\b")
});

static MAC: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\b[0-9A-Fa-f]{2}(?::[0-9A-Fa-f]{2}){5}\b"));

/// Everything an IPv6 address can be part of, with the label before it and
/// the port or colon behind it.
static IPV6: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"[0-9A-Fa-f]*:[0-9A-Fa-f]*:[0-9A-Fa-f:]*(?:(?:\.\d{1,3}){3})?"));

static IPV4: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b\d{1,3}(?:\.\d{1,3}){3}\b"));

/// The name of the user the app runs as.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum KnownUser {
    /// Nobody looked it up.
    #[default]
    Unasked,
    Named(String),
    /// The lookup failed, so the name may stand in the text.
    Unread,
}

/// The values only the system knows, which no pattern finds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    pub user: KnownUser,
    pub host: Option<String>,
    pub home: Option<String>,
    /// From `/sys/class/dmi/id`, empty ones left out.
    pub serials: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Redacted {
    text: String,
    replaced: usize,
    user_unread: bool,
}

impl Redacted {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    /// How many places held a value that was replaced.
    pub const fn total(&self) -> usize {
        self.replaced
    }

    /// The user's name could not be looked up, so it was not replaced.
    pub const fn user_unread(&self) -> bool {
        self.user_unread
    }

    fn literal(&mut self, value: &str, placeholder: &str) {
        let found = self.text.matches(value).count();

        if found > 0 {
            self.text = self.text.replace(value, placeholder);
            self.replaced += found;
        }
    }

    /// `value` as a whole word only, so a short name inside another word
    /// stays.
    fn word(&mut self, value: &str, placeholder: &str) {
        let source = format!(r"\b{}\b", regex::escape(value));

        // A plain match also redacts inside longer words, which is safer
        // than leaving the value in the report.
        let Ok(word) = Regex::new(&source) else {
            return self.literal(value, placeholder);
        };

        let found = word.find_iter(&self.text).count();

        if found > 0 {
            self.text = word.replace_all(&self.text, placeholder).into_owned();
            self.replaced += found;
        }
    }

    /// Each distinct value of the spans `find` gives becomes
    /// `<name-N>`, numbered in the order the values first appear.
    fn numbered(&mut self, name: &str, find: impl Fn(&str) -> Vec<(usize, usize)>) {
        let mut spans = find(&self.text);

        if spans.is_empty() {
            return;
        }

        spans.sort_unstable();
        spans.dedup_by(|later, earlier| later.0 < earlier.1);

        let mut numbers: BTreeMap<&str, usize> = BTreeMap::new();
        let mut text = String::with_capacity(self.text.len());
        let mut last = 0;

        for &(start, end) in &spans {
            let value = self.text.get(start..end).unwrap_or_default();
            let next = numbers.len() + 1;
            let number = *numbers.entry(value).or_insert(next);

            text.push_str(self.text.get(last..start).unwrap_or_default());
            write!(text, "<{name}-{number}>").ok();
            last = end;
        }

        text.push_str(self.text.get(last..).unwrap_or_default());
        self.replaced += spans.len();
        self.text = text;
    }
}

pub fn redact(text: &str, known: &Known) -> Redacted {
    let mut redacted = Redacted {
        text: text.to_owned(),
        replaced: 0,
        user_unread: known.user == KnownUser::Unread,
    };

    if let Some(home) = known.home.as_deref().filter(|home| !home.is_empty()) {
        redacted.literal(home, "<home>");
    }

    let user = match &known.user {
        KnownUser::Named(user) => Some(user.as_str()),
        KnownUser::Unasked | KnownUser::Unread => None,
    };

    for (value, placeholder) in [(user, "<user>"), (known.host.as_deref(), "<host>")] {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            redacted.word(value, placeholder);
        }
    }

    let serials: Vec<&str> = known
        .serials
        .iter()
        .map(|serial| serial.trim())
        .filter(|serial| !serial.is_empty())
        .collect();

    redacted.numbered("serial", |haystack| {
        serials
            .iter()
            .flat_map(|serial| {
                haystack
                    .match_indices(serial)
                    .map(|(at, _)| (at, at + serial.len()))
            })
            .collect()
    });
    redacted.numbered("uuid", |haystack| spans(&UUID, haystack, |_| true));
    redacted.numbered("mac", |haystack| {
        spans(&MAC, haystack, |mac| !is_blank_mac(mac))
    });
    redacted.numbered("ip", addresses);

    redacted
}

#[expect(
    clippy::expect_used,
    reason = "a fixed pattern, which the tests compile"
)]
fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("the pattern compiles")
}

fn addresses(haystack: &str) -> Vec<(usize, usize)> {
    let mut found = spans(&IPV4, haystack, |candidate| {
        candidate
            .parse::<Ipv4Addr>()
            .is_ok_and(|address| !keeps_v4(address))
    });

    found.retain(|&(start, end)| stands_alone(haystack, start, end));
    found.extend(
        IPV6.find_iter(haystack)
            .filter_map(|run| ipv6_in(haystack, run.start(), run.end())),
    );
    found
}

/// Where the address in the run of [`IPV6`] from `start` to `end` is. The
/// run also holds a part of the word in `node:2a00::1`, and the colon of a
/// sentence, which makes the colons at that edge odd.
fn ipv6_in(haystack: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    let in_word = |character: char| character.is_alphanumeric() || character == '_';
    let is_colon = |character: &char| *character == ':';

    let mut value = haystack.get(start..end)?;
    let leading = value.chars().take_while(is_colon).count();
    let trailing = value.chars().rev().take_while(is_colon).count();

    if haystack.get(..start)?.ends_with(in_word) || leading % 2 == 1 {
        value = value.split_once(':')?.1;
    }

    let first = end - value.len();
    if haystack.get(end..)?.starts_with(in_word) || trailing % 2 == 1 {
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

    (!is_ipv4 && !keeps_v6(address)).then_some((first, first + value.len()))
}

fn spans(pattern: &Regex, haystack: &str, keep: impl Fn(&str) -> bool) -> Vec<(usize, usize)> {
    pattern
        .find_iter(haystack)
        .filter(|found| keep(found.as_str()))
        .map(|found| (found.start(), found.end()))
        .collect()
}

/// A dotted number inside a version (`3.3.41.1-1`) or a reverse zone
/// (`170.0.0.192.in-addr.arpa`) is no address.
fn stands_alone(haystack: &str, start: usize, end: usize) -> bool {
    let before = haystack.get(..start).unwrap_or_default().chars().rev();
    let after = haystack.get(end..).unwrap_or_default().chars();

    !joins(before) && !joins(after)
}

/// Whether the text goes on past an edge. A full stop that ends the
/// sentence and the arrow in `8.8.4.4->` do not count.
fn joins(mut outwards: impl Iterator<Item = char>) -> bool {
    outwards.next().is_some_and(|next| {
        next.is_alphanumeric()
            || (".-_".contains(next) && outwards.next().is_some_and(char::is_alphanumeric))
    })
}

const fn is_blank_mac(mac: &str) -> bool {
    matches!(
        mac.as_bytes(),
        b"00:00:00:00:00:00" | b"ff:ff:ff:ff:ff:ff" | b"FF:FF:FF:FF:FF:FF"
    )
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
