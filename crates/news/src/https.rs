//! The real [`Transport`]: one conditional HTTPS GET through
//! `toolbox-https`.

use core::time::Duration;

use toolbox_https::{RequestError, Rules};

use crate::{Answer, Source, Transport, Validators};

/// The feed is a few dozen KiB. A dead server does not hold Home's read
/// for longer.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Far more than any feed of a few posts.
const MAX_BYTES: u64 = 1 << 20;

/// Blocks while a request runs, so call it off the GUI thread.
#[derive(Debug)]
pub struct NewsTransport {
    https: toolbox_https::Https,
}

impl NewsTransport {
    /// A transport that reaches only the host of `source`'s feed.
    #[must_use = "the transport does nothing until a request is sent"]
    pub fn new(source: Source) -> Self {
        Self {
            https: toolbox_https::Https::new(&Rules {
                host: source.host(),
                timeout: TIMEOUT,
                max_body_bytes: MAX_BYTES,
            }),
        }
    }
}

impl Transport for NewsTransport {
    fn get(&self, url: &str, validators: &Validators) -> Result<Answer, RequestError> {
        self.https
            .conditional_get(url, validators)?
            .try_map(toolbox_https::Answer::bytes)
    }
}
