//! The Kernels page's other clicks: a kernel's headers and the DKMS
//! builds it lacks.

use toolbox_plan::{DkmsBuild, KernelRelease, Toggle};

use super::{
    DkmsEntry, Kernel, KernelReleases, Refusal, builds, headers_of, is_base, lacks_headers,
};
use crate::domains::{DkmsBuilds, Packages};
use crate::features::Refused;
use crate::features::packages::queue;
use crate::features::toggles::Subject;
use crate::{ChangeSet, Queued, Snapshot};

/// The release dkms builds for: only an installed kernel with its
/// headers, since dkms needs both.
pub fn build_release<'releases>(
    kernel: &Kernel,
    releases: &'releases KernelReleases,
) -> Option<&'releases KernelRelease> {
    (kernel.is_installed() && kernel.headers_installed)
        .then(|| releases.0.get(&kernel.name))
        .flatten()
}

/// The builds dkms lacks for `kernel`, none for one [`build_release`]
/// rules out.
pub fn builds_for(
    kernel: &Kernel,
    releases: &KernelReleases,
    entries: &[DkmsEntry],
) -> Vec<DkmsBuild> {
    build_release(kernel, releases)
        .map(|release| builds(release, entries))
        .unwrap_or_default()
}

/// Queues the headers of an installed kernel that lacks them, or takes
/// the queued ones back. Returns whether the queue changed.
pub fn set_headers(
    kernel: &Kernel,
    wish: Toggle,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> bool {
    let queued = changes.wish::<Packages>(&kernel.headers) == Some(&Toggle::On);

    match (wish.is_on(), queued) {
        (true, false) if lacks_headers(kernel, changes) => {
            changes.want::<Packages>(kernel.headers.clone(), Toggle::On, snapshot);
            true
        }
        (false, true) => {
            changes.remove::<Packages>(&kernel.headers);
            true
        }
        (true | false, _) => false,
    }
}

/// Queues `builds`, or takes them back.
pub fn set_builds(
    builds: &[DkmsBuild],
    wish: Toggle,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) {
    for build in builds {
        if wish.is_on() {
            changes.want::<DkmsBuilds>(build.clone(), Queued, snapshot);
        } else {
            changes.remove::<DkmsBuilds>(build);
        }
    }
}

/// Takes back the headers of each kernel `before` queued and `changes`
/// does not any more, as [`super::toggle`] does.
pub fn follow(before: &ChangeSet, changes: &mut ChangeSet) {
    for (kernel, wish) in before.queued::<Packages>() {
        if !is_base(&kernel) || changes.wish::<Packages>(&kernel).is_some() {
            continue;
        }

        if let Some(headers) = headers_of(&kernel)
            && changes.wish::<Packages>(&headers) == Some(&wish)
        {
            changes.remove::<Packages>(&headers);
        }
    }
}

pub(super) fn unqueue(kernel: &Kernel, headers_wish: Toggle, changes: &mut ChangeSet) {
    changes.remove::<Packages>(&kernel.name);

    if changes.wish::<Packages>(&kernel.headers) == Some(&headers_wish) {
        changes.remove::<Packages>(&kernel.headers);
    }
}

/// A rule of the Packages page that keeps a kernel or its headers.
pub(super) fn package_rule(refused: Refused<queue::Refusal, Subject>) -> Refused<Refusal, Subject> {
    Refused::new(Refusal::Package(refused.refusal), refused.subject)
}
