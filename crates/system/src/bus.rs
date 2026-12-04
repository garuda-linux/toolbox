//! How the failures of D-Bus calls are sorted, and the bounded call
//! itself. The calls go through the `#[zbus::proxy]` traits of the modules
//! that make them.

mod client;
mod shared;
#[cfg(test)]
mod tests;

use core::mem::discriminant;
use core::time::Duration;
use std::io;
use std::sync::Arc;

pub use client::{Bus, CALL_TIMEOUT, INTERACTIVE_TIMEOUT, bounded, connect};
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
    /// The bus's own error.
    #[error("call failed: {error}")]
    Bus { error: zbus::Error },
    /// The answer came but does not have the shape asked for.
    #[error("call failed: unexpected answer: {error}")]
    Unexpected { error: Arc<serde_json::Error> },
}

impl CallError {
    /// What went wrong in words, for a log line.
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Unavailable | Self::Denied => None,
            Self::TimedOut { after } => Some(timed_out(*after)),
            Self::Failed { name, description } => Some(failed(name, description.as_deref())),
            Self::Bus { error } => Some(error.to_string()),
            Self::Unexpected { error } => Some(format!("unexpected answer: {error}")),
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

impl From<zbus::Error> for CallError {
    fn from(error: zbus::Error) -> Self {
        sorted(&error).unwrap_or(Self::Bus { error })
    }
}

/// The kind of `error` where its name or cause tells, `None` for one the
/// bus keeps to itself.
fn sorted(error: &zbus::Error) -> Option<CallError> {
    if let zbus::Error::MethodError(name, description, _) = error {
        return Some(from_name(name.as_str(), description.as_deref()));
    }

    if let zbus::Error::FDO(fdo) = error {
        return Some(from_name(fdo.name().as_str(), fdo.description()));
    }

    if let zbus::Error::Address(_) = error {
        return Some(CallError::Unavailable);
    }

    if let zbus::Error::InputOutput(io_error) | zbus::Error::Connection(io_error, _) = error
        && matches!(
            io_error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
        )
    {
        return Some(CallError::Unavailable);
    }

    None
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
