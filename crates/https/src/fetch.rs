//! The seam between a cache and the network.

use std::io::Read;

use crate::{Answer, Conditional, Https, RequestError, Validators};

/// A conditional GET whose new body comes as `B`, so a cache is tested
/// without a network. [`Https`] is the real one.
pub trait Fetch<B>: Send + Sync {
    /// # Errors
    ///
    /// [`RequestError`] when the server gave no usable answer. Any status
    /// but 200 and 304 is [`RequestError::Status`], a redirect too.
    fn fetch(&self, url: &str, validators: &Validators) -> Result<Conditional<B>, RequestError>;
}

/// A body read as it arrives, for one too large to keep in memory.
pub type Streamed = Box<dyn Read + Send>;

impl Fetch<Streamed> for Https {
    fn fetch(
        &self,
        url: &str,
        validators: &Validators,
    ) -> Result<Conditional<Streamed>, RequestError> {
        self.conditional_get(url, validators)?
            .try_map(|answer| -> Result<Streamed, _> { Ok(Box::new(answer.reader())) })
    }
}

impl Fetch<Vec<u8>> for Https {
    fn fetch(
        &self,
        url: &str,
        validators: &Validators,
    ) -> Result<Conditional<Vec<u8>>, RequestError> {
        self.conditional_get(url, validators)?
            .try_map(Answer::bytes)
    }
}
