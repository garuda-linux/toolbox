//! A page service's read of one thing, from never asked to its answer.

use toolbox_core::features::ReadState;
use toolbox_system::ProbeError;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Read<T> {
    #[default]
    NotAsked,
    Loading,
    /// The program or file it needs is not on this system.
    Unavailable,
    Failed,
    Known(T),
}

impl<T> Read<T> {
    /// `result` as a read. A failure is logged here, the page only says
    /// that it failed.
    pub fn of(what: &str, result: Result<T, ProbeError>) -> Self {
        match result {
            Ok(value) => Self::Known(value),
            Err(ProbeError::Unavailable) => Self::Unavailable,
            Err(error) => {
                tracing::warn!("{what}: {}", error.reason().unwrap_or_default());
                Self::Failed
            }
        }
    }

    pub const fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::NotAsked | Self::Loading | Self::Unavailable | Self::Failed => None,
        }
    }

    pub const fn read_state(&self) -> ReadState {
        match self {
            Self::Failed => ReadState::Failed,
            Self::NotAsked | Self::Loading | Self::Unavailable | Self::Known(_) => {
                ReadState::Waiting
            }
        }
    }

    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Read<U> {
        match self {
            Self::Known(value) => Read::Known(change(value)),
            Self::NotAsked => Read::NotAsked,
            Self::Loading => Read::Loading,
            Self::Unavailable => Read::Unavailable,
            Self::Failed => Read::Failed,
        }
    }
}
