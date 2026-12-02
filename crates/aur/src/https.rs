//! The real [`Transport`]: one conditional HTTPS GET through
//! `toolbox-https`.

#[cfg(test)]
mod tests;

use core::time::Duration;

use toolbox_https::{Conditional, RequestError, Rules, Validators};

use crate::transport::{Answer, Transport};

/// About 14 MB over a slow line. A dead server does not hold the read
/// for longer.
const TIMEOUT: Duration = Duration::from_mins(5);

/// The dump is about 14 MB gzipped. Far more is no dump of the AUR.
const MAX_GZIPPED_BYTES: u64 = 64 << 20;

const HOST: &str = "aur.archlinux.org";

/// Blocks while a request runs, so call it off the GUI thread.
#[derive(Debug)]
pub struct AurTransport {
    https: toolbox_https::Https,
}

impl AurTransport {
    #[must_use = "the transport does nothing until a request is sent"]
    pub fn new() -> Self {
        Self::with_timeout(TIMEOUT)
    }

    /// A transport that gives up on a request after `timeout`, for a
    /// caller someone waits on.
    #[must_use = "the transport does nothing until a request is sent"]
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            https: toolbox_https::Https::new(&Rules {
                host: HOST,
                timeout,
                max_body_bytes: MAX_GZIPPED_BYTES,
            }),
        }
    }
}

impl Default for AurTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for AurTransport {
    fn get(&self, url: &str, validators: &Validators) -> Result<Answer, RequestError> {
        Ok(match self.https.conditional_get(url, validators)? {
            Conditional::NotModified => Answer::NotModified,
            Conditional::Fresh { answer, validators } => Answer::Fresh {
                body: Box::new(answer.reader()),
                validators,
            },
        })
    }
}
