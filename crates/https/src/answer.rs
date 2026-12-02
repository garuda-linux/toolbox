//! A server's 2xx answer, whose body is never read past the agent's cap.

use std::io::Read;
use std::sync::Arc;

use ureq::Body;
use ureq::http::{HeaderMap, Response, StatusCode};

use crate::RequestError;

/// The response stays inside, so no caller reaches its body uncapped.
#[derive(Debug)]
pub struct Answer {
    response: Response<Body>,
    max_body_bytes: u64,
}

impl Answer {
    pub(crate) const fn new(response: Response<Body>, max_body_bytes: u64) -> Self {
        Self {
            response,
            max_body_bytes,
        }
    }

    pub fn status(&self) -> StatusCode {
        self.response.status()
    }

    pub fn headers(&self) -> &HeaderMap {
        self.response.headers()
    }

    /// The body, failing at the first byte past the cap.
    pub fn reader(self) -> impl Read + Send + 'static {
        self.response
            .into_body()
            .into_with_config()
            .limit(self.max_body_bytes)
            .reader()
    }

    /// # Errors
    ///
    /// [`RequestError::Unreadable`] for a body past the cap or not UTF-8.
    pub fn text(mut self) -> Result<String, RequestError> {
        self.response
            .body_mut()
            .with_config()
            .limit(self.max_body_bytes)
            .read_to_string()
            .map_err(|error| RequestError::Unreadable(Arc::new(error)))
    }

    /// # Errors
    ///
    /// [`RequestError::Unreadable`] for a body past the cap.
    pub fn bytes(mut self) -> Result<Vec<u8>, RequestError> {
        self.response
            .body_mut()
            .with_config()
            .limit(self.max_body_bytes)
            .read_to_vec()
            .map_err(|error| RequestError::Unreadable(Arc::new(error)))
    }
}
