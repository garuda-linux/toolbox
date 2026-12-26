//! The rules of the one request to the AUR.

use core::time::Duration;

use toolbox_https::{Https, Rules};

use crate::HOST;

/// About 14 MB over a slow line. A dead server does not hold the read
/// for longer.
const TIMEOUT: Duration = Duration::from_mins(5);

/// The dump is about 14 MB gzipped. Far more is no dump of the AUR.
const MAX_GZIPPED_BYTES: u64 = 64 << 20;

pub fn aur_https() -> Https {
    Https::new(&Rules {
        host: HOST,
        timeout: TIMEOUT,
        max_body_bytes: MAX_GZIPPED_BYTES,
    })
}
