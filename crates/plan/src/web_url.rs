//! An address the app may hand to the browser. Package databases, feeds and
//! the AUR write such addresses, so one that hides where it leads, or that
//! the opener could read as an option, is none.

#[cfg(test)]
mod tests;

use core::fmt;
use core::net::Ipv6Addr;
use std::borrow::Cow;

use crate::shown::Shown;

const MAX_WEB_URL_BYTES: usize = 2048;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{}` is no web address", Shown::new(.0))]
pub struct InvalidWebUrlError(String);

/// An `http` or `https` address with a host.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct WebUrl(Cow<'static, str>);

validated_string!(WebUrl, InvalidWebUrlError, no_debug);

impl fmt::Debug for WebUrl {
    /// The scheme and host alone: what follows can hold a key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (scheme, rest) = self.0.split_once("://").unwrap_or_default();
        let host = host_of(rest);
        let more = if host.len() < rest.len() { "…" } else { "" };

        write!(f, "\"{scheme}://{host}{more}\"")
    }
}

impl WebUrl {
    /// # Errors
    ///
    /// [`InvalidWebUrlError`] for another scheme, no host, a name or
    /// password before the host, whitespace, a
    /// [hidden](toolbox_text::is_hidden) character or over 2048 bytes.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidWebUrlError> {
        let value = value.into();

        if is_web(&value) {
            Ok(Self(Cow::Owned(value)))
        } else {
            Err(InvalidWebUrlError(value))
        }
    }

    /// An address of the app's own. In a `const` a wrong one does not
    /// compile.
    ///
    /// # Panics
    ///
    /// For anything but `https://`, a letter or digit, and visible ASCII
    /// without `@`, `%` and `\`, and for over 2048 bytes.
    pub const fn from_static(value: &'static str) -> Self {
        let mut left: &[u8] = match value.as_bytes() {
            [b'h', b't', b't', b'p', b's', b':', b'/', b'/', rest @ ..] => rest,
            _ => &[],
        };

        assert!(
            matches!(left, [first, ..] if first.is_ascii_alphanumeric()),
            "no https address with a host"
        );
        assert!(value.len() <= MAX_WEB_URL_BYTES, "too long an address");

        while let [first, rest @ ..] = left {
            assert!(
                first.is_ascii_graphic() && !matches!(*first, b'@' | b'%' | b'\\'),
                "a character an address of the app never has"
            );
            left = rest;
        }

        Self(Cow::Borrowed(value))
    }
}

fn is_web(link: &str) -> bool {
    let Some(rest) = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))
    else {
        return false;
    };

    // A browser reads a backslash as a slash, and what stands before an `@`
    // looks like the host. A `%` can spell another one.
    let host = host_of(rest);

    link.len() <= MAX_WEB_URL_BYTES
        && names_host(host)
        && !host.contains(['@', '%', '\\'])
        && !link
            .chars()
            .any(|letter| letter.is_whitespace() || toolbox_text::is_hidden(letter))
}

/// The host and port of an address without its scheme.
fn host_of(rest: &str) -> &str {
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// Whether `host`, which may hold a port, starts with a name or is an IPv6
/// address in brackets.
fn names_host(host: &str) -> bool {
    let bracketed = host
        .strip_prefix('[')
        .and_then(|inside| inside.split_once(']'));

    let (named, port) = match bracketed {
        Some((address, rest)) => (
            address.parse::<Ipv6Addr>().is_ok() && (rest.is_empty() || rest.starts_with(':')),
            rest.strip_prefix(':').unwrap_or_default(),
        ),
        None => (
            host.starts_with(char::is_alphanumeric),
            host.split_once(':').map_or("", |(_, port)| port),
        ),
    };

    named
        && port.bytes().all(|digit| digit.is_ascii_digit())
        && (port.is_empty() || port.parse::<u16>().is_ok())
}
