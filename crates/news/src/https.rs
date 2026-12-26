//! The rules of the requests for the feeds.

use core::time::Duration;

use toolbox_https::{Https, Rules};

use crate::Source;

/// The feed is a few dozen KiB. A dead server does not hold Home's read
/// for longer.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Far more than any feed of a few posts.
const MAX_BYTES: u64 = 1 << 20;

/// Reaches only the host of `source`'s feed.
pub fn feed_https(source: Source) -> Https {
    Https::new(&Rules {
        host: source.host(),
        timeout: TIMEOUT,
        max_body_bytes: MAX_BYTES,
    })
}
