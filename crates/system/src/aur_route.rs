//! Whether the helper accepts the calling user's way to the build folder.
//! The answer is one snapshot part, which the split path reads before it
//! queues a build.

use std::io;
use std::path::PathBuf;

use rustix::io::Errno;
use toolbox_exec::{RouteProblemError, route, route_user_id};
use toolbox_state::aur::{AurRoute, RouteKind};

/// The route check of the helper, for the user who runs the app.
pub trait RouteSource: Send + Sync {
    /// # Errors
    ///
    /// [`RouteProblemError`] for the first folder on the way the helper refuses.
    fn route(&self) -> Result<(), RouteProblemError>;
}

/// The route the helper takes for `uid` below `root`, as the root helper
/// checks it.
#[derive(Clone, Debug)]
pub struct SystemRoute {
    root: PathBuf,
    uid: u32,
}

impl SystemRoute {
    pub fn system() -> Self {
        Self {
            root: PathBuf::from("/"),
            uid: rustix::process::getuid().as_raw(),
        }
    }
}

impl RouteSource for SystemRoute {
    fn route(&self) -> Result<(), RouteProblemError> {
        route(&self.root, route_user_id(self.uid)?).map(|_held| ())
    }
}

/// The route of a self-test build's dry run: the helper accepts the user.
#[cfg(any(feature = "selftest", feature = "testing"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct SampleRoute;

#[cfg(any(feature = "selftest", feature = "testing"))]
impl RouteSource for SampleRoute {
    fn route(&self) -> Result<(), RouteProblemError> {
        Ok(())
    }
}

/// The snapshot part for the answer of `source`.
pub fn probe_route(source: &dyn RouteSource) -> AurRoute {
    match source.route() {
        Ok(()) => AurRoute::Accepted,
        Err(problem) => {
            tracing::warn!("the helper would refuse the AUR build folder: {problem}");
            AurRoute::Refused(kind_of(&problem))
        }
    }
}

fn kind_of(problem: &RouteProblemError) -> RouteKind {
    match problem {
        RouteProblemError::NoAccount(_) => RouteKind::NoAccount,
        RouteProblemError::SystemAccount(_) => RouteKind::SystemAccount,
        RouteProblemError::Home { home: _, error }
        | RouteProblemError::Cache(error)
        | RouteProblemError::Folder { name: _, error } => linked_or_other(error),
        RouteProblemError::Shared(_) => RouteKind::Shared,
        RouteProblemError::Passwd(_) | RouteProblemError::Foreign(_) => RouteKind::Other,
    }
}

/// A link, no folder or a missing one where a folder should be. A folder
/// that cannot be examined is another problem.
fn linked_or_other(error: &io::Error) -> RouteKind {
    match Errno::from_io_error(error) {
        Some(Errno::LOOP | Errno::NOTDIR | Errno::NOENT) => RouteKind::Linked,
        _ => RouteKind::Other,
    }
}

#[cfg(test)]
mod tests;
