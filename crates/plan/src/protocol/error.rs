//! Why the helper refuses a request.

use std::io;
use std::sync::Arc;

use super::DecodeError;
use crate::shown::Shown;
use crate::{InvalidPasswordError, PackageName, StepId};

/// Room for a decoder's message about one field, not for the request.
const MALFORMED_CHARACTERS: usize = 160;

/// Two are equal when of one kind with the same values. The decoder's and
/// the reader's errors have no equality of their own, so any two of those
/// count as equal.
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

impl PartialEq for RequestError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Decode(_), Self::Decode(_))
            | (Self::Read(_), Self::Read(_))
            | (Self::Empty, Self::Empty)
            | (Self::NoSteps, Self::NoSteps) => true,
            (
                Self::VersionMismatch { expected, got },
                Self::VersionMismatch {
                    expected: other_expected,
                    got: other_got,
                },
            ) => (expected, got) == (other_expected, other_got),
            (Self::TooManySteps { max }, Self::TooManySteps { max: other }) => max == other,
            (Self::DuplicateStep(step), Self::DuplicateStep(other))
            | (Self::UnknownGate(step), Self::UnknownGate(other))
            | (Self::GateOnFirstStep(step), Self::GateOnFirstStep(other))
            | (Self::DuplicateGate(step), Self::DuplicateGate(other))
            | (Self::MissingSecret(step), Self::MissingSecret(other)) => step == other,
            (
                Self::InvalidSecret { step, why },
                Self::InvalidSecret {
                    step: other_step,
                    why: other_why,
                },
            ) => (step, why) == (other_step, other_why),
            (
                Self::Protected { step, package },
                Self::Protected {
                    step: other_step,
                    package: other_package,
                },
            ) => (step, package) == (other_step, other_package),
            // Every kind is named, so a new one cannot compare unequal to
            // itself unnoticed.
            (
                Self::Decode(_)
                | Self::Read(_)
                | Self::Empty
                | Self::NoSteps
                | Self::VersionMismatch {
                    expected: _,
                    got: _,
                }
                | Self::TooManySteps { max: _ }
                | Self::DuplicateStep(_)
                | Self::UnknownGate(_)
                | Self::GateOnFirstStep(_)
                | Self::DuplicateGate(_)
                | Self::MissingSecret(_)
                | Self::InvalidSecret { step: _, why: _ }
                | Self::Protected {
                    step: _,
                    package: _,
                },
                _,
            ) => false,
        }
    }
}

impl Eq for RequestError {}
