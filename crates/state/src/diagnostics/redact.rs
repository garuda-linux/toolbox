//! A report without what names the person or the machine: their user and
//! host name, the home folder, hardware addresses, public IP addresses,
//! UUIDs and serials. One value keeps one stand-in through the whole
//! report, so the helpers who read it still see that two lines speak of
//! one disk.

mod numbers;
mod spans;
#[cfg(test)]
mod tests;

use core::fmt::Write as _;
use std::collections::BTreeMap;

use toolbox_text::{with_seams, without_seams};

use self::spans::{Found, Span, View, both_ways};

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

/// A text that may leave the machine. Only [`redact`] makes one.
#[derive(Clone, PartialEq, Eq)]
pub struct Redacted {
    text: String,
    replaced: usize,
    user_unread: bool,
}

impl core::fmt::Debug for Redacted {
    /// A log names the text by its length: a report is long, and a value
    /// the redaction missed may stand in it.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Redacted({} bytes)", self.text.len())
    }
}

impl Redacted {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// How many places held a value that was replaced.
    pub const fn total(&self) -> usize {
        self.replaced
    }

    /// The user's name could not be looked up, so it was not replaced.
    pub const fn user_unread(&self) -> bool {
        self.user_unread
    }
}

/// `text` is what a program printed, after `toolbox_pty::cut_ansi`.
///
/// It is cleaned here and not before, as a dropped character can end a
/// word. All values are looked for in the same text and written over at
/// once, as one can stand inside another.
pub fn redact(text: &str, known: &Known) -> Redacted {
    let marked = with_seams(text);
    let values = both_ways(&marked, |view| {
        let mut found = numbers::find(view);

        found.extend(names(view, known));
        found
    });

    let mut numbers: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
    let mut clean = String::with_capacity(marked.len());
    let mut last = 0;
    let replaced = values.len();

    for Found { span, kind, key } in values {
        clean.push_str(marked.get(last..span.start).unwrap_or_default());
        last = span.end;

        if let Some(key) = key {
            let of_kind = numbers.entry(kind).or_default();
            let next = of_kind.len() + 1;
            let number = of_kind.entry(key).or_insert(next);

            write!(clean, "<{kind}-{number}>").ok();
        } else {
            write!(clean, "<{kind}>").ok();
        }
    }

    clean.push_str(marked.get(last..).unwrap_or_default());

    Redacted {
        text: without_seams(&clean),
        replaced,
        user_unread: known.user == KnownUser::Unread,
    }
}

/// Where the values stand that only the system knows.
fn names(view: &View<'_>, known: &Known) -> Vec<Found> {
    let mut found = Vec::new();
    let mut add = |kind, key: Option<&str>, spans: Vec<Span>| {
        found.extend(spans.into_iter().map(|span| Found {
            span,
            kind,
            key: key.map(str::to_owned),
        }));
    };

    if let Some(home) = &known.home {
        let mut spans = view.literals(home);

        spans.retain(|span| !view.around(span).1.starts_with(char::is_alphanumeric));
        add("home", None, spans);
    }

    if let KnownUser::Named(user) = &known.user {
        add("user", None, view.names(user));
    }

    if let Some(host) = &known.host {
        // It means the same in capitals.
        let lower = View {
            text: &view.text.to_ascii_lowercase(),
            seams: view.seams,
        };

        add("host", None, lower.names(&host.to_ascii_lowercase()));
    }

    for serial in known.serials.iter().map(|serial| serial.trim()) {
        add("serial", Some(serial), view.literals(serial));
    }

    found
}
