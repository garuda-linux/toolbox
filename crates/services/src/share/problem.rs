#[cfg(test)]
mod tests;

use toolbox_privatebin::UploadError;
use toolbox_state::diagnostics::UploadFailure;

/// Why an upload failed. The words are plain text the UI shows only as
/// such.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadProblem {
    Network(String),
    Refused(String),
    BadAnswer,
    Seal(String),
    Stopped,
}

impl UploadProblem {
    pub const fn kind(&self) -> UploadFailure {
        match self {
            Self::Network(_) => UploadFailure::Network,
            Self::Refused(_) => UploadFailure::Refused,
            Self::BadAnswer => UploadFailure::BadAnswer,
            Self::Seal(_) => UploadFailure::Seal,
            Self::Stopped => UploadFailure::Stopped,
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Network(words) | Self::Refused(words) | Self::Seal(words) => Some(words),
            Self::BadAnswer | Self::Stopped => None,
        }
    }
}

impl From<UploadError> for UploadProblem {
    fn from(error: UploadError) -> Self {
        match error {
            UploadError::Transport(reason) => Self::Network(reason.to_string()),
            UploadError::Refused(message) => Self::Refused(message.into_string()),
            UploadError::Status(status) => Self::Refused(format!("status {status}")),
            UploadError::BadAnswer => Self::BadAnswer,
            UploadError::Seal(reason) => Self::Seal(reason.to_string()),
        }
    }
}
