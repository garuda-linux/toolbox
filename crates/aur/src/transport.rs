use std::fmt;
use std::io::Read;

use toolbox_https::{RequestError, Validators};

/// The server's answer to one GET.
pub enum Answer {
    /// 304: the copy is current.
    NotModified,
    /// 200 with the gzipped dump.
    Fresh {
        body: Box<dyn Read + Send>,
        validators: Validators,
    },
}

pub trait Transport: Send + Sync {
    /// # Errors
    ///
    /// [`RequestError`] when the server gave no usable answer.
    /// Any status but 200 and 304 is [`RequestError::Status`], a redirect
    /// too.
    fn get(&self, url: &str, validators: &Validators) -> Result<Answer, RequestError>;
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotModified => f.write_str("NotModified"),
            Self::Fresh {
                body: _,
                validators,
            } => f
                .debug_struct("Fresh")
                .field("validators", validators)
                .finish_non_exhaustive(),
        }
    }
}
