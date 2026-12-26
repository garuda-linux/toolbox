//! Why the helper refuses a request.

use std::io;
use std::sync::Arc;

use super::DecodeError;
use crate::shown::Shown;
use crate::{InvalidPasswordError, PackageName, StepId};

/// Room for a decoder's message about one field, not for the request.
const MALFORMED_CHARACTERS: usize = 160;

#[derive(Clone, Debug, thiserror::Error)]
pub enum RequestError {
    /// Quotes the decoder, which may quote the request, so only its start
    /// goes back to the app and into the log. Shared so the error stays
    /// `Clone`.
    #[error(
        "the request is malformed: {}",
        Shown::up_to(&.0.to_string(), MALFORMED_CHARACTERS)
    )]
    Decode(Arc<DecodeError>),
    #[error("the request could not be read: {0}")]
    Read(Arc<io::Error>),
    #[error("no request on stdin")]
    Empty,
    #[error("protocol version {got} does not match the helper's {expected}")]
    VersionMismatch { expected: u32, got: u32 },
    #[error("the request has no steps")]
    NoSteps,
    #[error("the request has more than {max} steps")]
    TooManySteps { max: usize },
    #[error("step {0} appears twice")]
    DuplicateStep(StepId),
    #[error("the gate names step {0}, which the request does not have")]
    UnknownGate(StepId),
    #[error("the gate on step {0} is the first step, which the helper starts for")]
    GateOnFirstStep(StepId),
    #[error("step {0} is gated twice")]
    DuplicateGate(StepId),
    #[error("the secret for step {0} is missing or misplaced")]
    MissingSecret(StepId),
    #[error("the secret for step {step} is refused: {why}")]
    InvalidSecret {
        step: StepId,
        why: InvalidPasswordError,
    },
    /// The app refuses this first. A request that still names one did not
    /// come through the app's guards.
    #[error("step {step} removes the protected package {package}")]
    Protected { step: StepId, package: PackageName },
}

/// Whether the helper's `reason` for a refusal is that the app is older than
/// the helper, as after an update of a running app.
///
/// The reason comes from a newer helper, so the wording of
/// [`RequestError::VersionMismatch`] stays as it is.
pub fn names_older_app(reason: &str) -> bool {
    let versions = || {
        let (got, expected) = reason
            .strip_prefix("protocol version ")?
            .split_once(" does not match the helper's ")?;

        Some((got.parse::<u32>().ok()?, expected.parse::<u32>().ok()?))
    };

    versions().is_some_and(|(got, expected)| got < expected)
}
