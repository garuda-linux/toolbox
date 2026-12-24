//! The headers a kernel needs to build DKMS modules.

use toolbox_plan::Toggle;

use super::{Kernel, stays};
use crate::domains::Packages;
use crate::{ChangeSet, Snapshot};

/// Why the headers of `kernel` cannot be installed now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadersRefusal {
    NotInstalled,
    /// No repository offers them, as for `linux-garuda-eac`.
    Unavailable,
    /// The repository has a newer kernel, and its headers come in that
    /// version, which dkms cannot build against. An update brings both.
    Outdated,
}

pub fn headers_refusal(kernel: &Kernel) -> Option<HeadersRefusal> {
    match &kernel.installed {
        None => Some(HeadersRefusal::NotInstalled),
        Some(_) if !kernel.headers_offered && !kernel.headers_installed => {
            Some(HeadersRefusal::Unavailable)
        }
        Some(installed) if *installed != kernel.version => Some(HeadersRefusal::Outdated),
        Some(_) => None,
    }
}

/// Whether the kernel is installed without its headers, they can be
/// installed, and nothing queued changes that: DKMS modules cannot be
/// built for it.
pub fn lacks_headers(kernel: &Kernel, changes: &ChangeSet) -> bool {
    stays(kernel, changes)
        && !kernel.headers_installed
        && headers_refusal(kernel).is_none()
        && changes.wish::<Packages>(&kernel.headers) != Some(&Toggle::On)
}

pub fn install_missing_headers(kernels: &[Kernel], changes: &mut ChangeSet, snapshot: &Snapshot) {
    for kernel in kernels {
        if lacks_headers(kernel, changes) {
            changes.want::<Packages>(kernel.headers.clone(), Toggle::On, snapshot);
        }
    }
}
