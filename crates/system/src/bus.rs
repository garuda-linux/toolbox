//! How the failures of D-Bus calls are sorted, and the bounded call
//! itself. The calls go through the `#[zbus::proxy]` traits of the modules
//! that make them.

mod client;
mod shared;
#[cfg(test)]
mod tests;

use std::io;
use std::mem::discriminant;
use std::time::Duration;

pub use client::{CALL_TIMEOUT, INTERACTIVE_TIMEOUT, bounded, connect};
pub use shared::{forget_shared, shared};
use zbus::DBusError as _;

const UNAVAILABLE: [&str; 2] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];

/// polkit answers a dismissed or refused password prompt with one of these,
/// which the user caused and the app shows differently from a failure.
const DENIED: [&str; 3] = [
    "org.freedesktop.DBus.Error.AccessDenied",
    "org.freedesktop.DBus.Error.InteractiveAuthorizationRequired",
    "org.freedesktop.DBus.Error.AuthFailed",
];

#[derive(Clone, Debug, thiserror::Error)]
pub enum CallError {
    /// No bus, or no service on it, for example a desktop without a
    /// notification daemon.
    #[error("not available on this system")]
    Unavailable,
    /// The service refused, usually because polkit did not authorize it.
    #[error("not authorized")]
    Denied,
    /// No answer came within `after`.
    #[error("call failed: {}", timed_out(*after))]
    TimedOut { after: Duration },
    /// The service's error, by its D-Bus name.
    #[error("call failed: {}", failed(name, description.as_deref()))]
    Failed {
        name: String,
        description: Option<String>,
    },
    /// The bus's own error, kept as the source.
    #[error("call failed: {error}")]
    Bus {
        #[source]
        error: zbus::Error,
    },
}

impl CallError {
    /// What went wrong in words, for a log line.
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Unavailable | Self::Denied => None,
            Self::TimedOut { after } => Some(timed_out(*after)),
            Self::Failed { name, description } => Some(failed(name, description.as_deref())),
            Self::Bus { error } => Some(error.to_string()),
        }
    }
}

/// zbus's own errors are not equal to themselves where they hold an I/O
/// error, so two errors count as equal when they are of one kind and read
/// the same.
impl PartialEq for CallError {
    fn eq(&self, other: &Self) -> bool {
        discriminant(self) == discriminant(other) && self.to_string() == other.to_string()
    }
}

impl Eq for CallError {}

#[must_use = "the classified error is lost otherwise"]
pub fn classify(error: &zbus::Error) -> CallError {
    if let zbus::Error::MethodError(name, description, _) = error {
        return from_name(name.as_str(), description.as_deref());
    }

    if let zbus::Error::FDO(fdo) = error {
        return from_name(fdo.name().as_str(), fdo.description());
    }

    if let zbus::Error::Address(_) = error {
        return CallError::Unavailable;
    }

    if let zbus::Error::InputOutput(io_error) | zbus::Error::Connection(io_error, _) = error
        && matches!(
            io_error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
        )
    {
        return CallError::Unavailable;
    }

    CallError::Bus {
        error: error.clone(),
    }
}

fn from_name(name: &str, description: Option<&str>) -> CallError {
    if UNAVAILABLE.contains(&name) {
        CallError::Unavailable
    } else if DENIED.contains(&name) {
        CallError::Denied
    } else {
        CallError::Failed {
            name: name.to_owned(),
            description: description.map(ToOwned::to_owned),
        }
    }
}

fn failed(name: &str, description: Option<&str>) -> String {
    description.map_or_else(
        || name.to_owned(),
        |description| format!("{name}: {description}"),
    )
}

fn timed_out(after: Duration) -> String {
    format!("timed out after {} s", after.as_secs())
}
