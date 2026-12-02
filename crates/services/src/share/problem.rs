#[cfg(test)]
mod tests;

use toolbox_privatebin::UploadError;
use toolbox_state::diagnostics::UploadFailure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadProblem {
    pub kind: UploadFailure,
    /// Plain text the UI shows only as such.
    pub detail: Option<String>,
}

impl UploadProblem {
    pub const fn stopped() -> Self {
        Self {
            kind: UploadFailure::Stopped,
            detail: None,
        }
    }
}

impl From<UploadError> for UploadProblem {
    fn from(error: UploadError) -> Self {
        let (kind, detail) = match error {
            UploadError::Transport(reason) => (UploadFailure::Network, Some(reason.to_string())),
            UploadError::Refused(message) => (UploadFailure::Refused, Some(message.into_string())),
            UploadError::BadAnswer => (UploadFailure::BadAnswer, None),
            UploadError::Seal(reason) => (UploadFailure::Seal, Some(reason.to_string())),
        };

        Self { kind, detail }
    }
}
