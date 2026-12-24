//! The real [`Transport`]: one conditional HTTPS GET through
//! `toolbox-https`.

use core::time::Duration;
use std::io::Read;

use toolbox_https::{RequestError, Rules, Validators};

use crate::HOST;
use crate::transport::{Answer, Transport};

/// About 14 MB over a slow line. A dead server does not hold the read
/// for longer.
const TIMEOUT: Duration = Duration::from_mins(5);

/// The dump is about 14 MB gzipped. Far more is no dump of the AUR.
const MAX_GZIPPED_BYTES: u64 = 64 << 20;

/// Blocks while a request runs, so call it off the GUI thread.
#[derive(Debug)]
pub struct AurTransport {
    https: toolbox_https::Https,
}

impl AurTransport {
    #[must_use = "the transport does nothing until a request is sent"]
    pub fn new() -> Self {
        Self {
            https: toolbox_https::Https::new(&Rules {
                host: HOST,
                timeout: TIMEOUT,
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
        self.https
            .conditional_get(url, validators)?
            .try_map(|answer| -> Result<Box<dyn Read + Send>, _> { Ok(Box::new(answer.reader())) })
    }
}
