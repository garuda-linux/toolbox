use std::io::Read;

use toolbox_https::{Conditional, RequestError, Validators};

/// The server's answer to one GET, with the gzipped dump.
pub type Answer = Conditional<Box<dyn Read + Send>>;

pub trait Transport: Send + Sync {
    /// # Errors
    ///
    /// [`RequestError`] when the server gave no usable answer. Any status
    /// but 200 and 304 is [`RequestError::Status`], a redirect too.
    fn get(&self, url: &str, validators: &Validators) -> Result<Answer, RequestError>;
}
