//! Why a package stays as it is, in the command line's words.

use toolbox_core::features::packages::queue::Refusal;
use toolbox_plan::Protection;

use super::Refused;

/// The protected list and the Kernels page's rules, for a removal asked
/// on another page. `along` is what stands in the way: a package, or the
/// service of a [`Refusal::ServiceQueued`].
pub fn kept_package(package: &str, refusal: Refusal, along: Option<&str>) -> Refused {
    let along = along.unwrap_or("another package");
    Refused::Rule(match refusal {
        Refusal::Protected(why) => format!("{package} stays installed: {}", protection(why)),
        Refusal::Conflicts => {
            format!("{package} conflicts with the installed {along}. Remove {along} first.")
        }
        Refusal::NeedsConflicting => format!(
            "{package} needs the first of {along}, which conflicts with the second, \
             and that one stays installed."
        ),
        Refusal::MakesRoom => format!(
            "{package} has to go, as the queued {along} conflicts with it. \
             Take {along} back first."
        ),
        Refusal::ConflictsQueued => format!(
            "{package} conflicts with {along}, which is to be installed as well. \
             Leave one of them out."
        ),
        Refusal::NeedsLeaving => format!(
            "{package} needs {along}, which waits for its removal. Take that removal back first."
        ),
        Refusal::NeededBy => format!(
            "{package} is needed by {along}, which is queued for install. Take {along} back first."
        ),
        Refusal::ServiceQueued => format!(
            "{package} brings {along}, which is queued to start at boot. Take that back first."
        ),
        Refusal::OwnerLeaving => format!(
            "{package} comes from {along}, which waits for its removal. \
             Take that removal back first."
        ),
        Refusal::Twice => format!(
            "{package} is queued already, from the AUR or from a repository. \
             Take that change back first."
        ),
        Refusal::TakesAlong(why) => format!(
            "{package} stays installed: removing it would also remove {along}, and {}",
            protection(why)
        ),
        Refusal::RunningKernel => format!(
            "{package} runs right now, so it stays. Restart with another kernel to remove it."
        ),
        Refusal::LastKernel => {
            format!("{package} is the last installed kernel. Install another one first.")
        }
        Refusal::DefaultQueued => format!(
            "the boot entry of {package} is queued as the default. Take that change back first."
        ),
        Refusal::Unread => format!(
            "{package} is left as it is: the installed packages and what they need \
             could not be read. Try again."
        ),
        Refusal::NotOffered => {
            format!("no configured repository offers {package}, so it cannot be installed.")
        }
        Refusal::RunningUnknown => format!(
            "{package} stays: the kernel that runs right now is not known. Restart and try again."
        ),
    })
}

const fn protection(why: Protection) -> &'static str {
    match why {
        Protection::Boot => "the system needs it to start",
        Protection::Root => "it gives administrator rights",
        Protection::Login => "it is needed to log in",
        Protection::Network => "it keeps the network connection",
        Protection::PackageManager => "it installs and updates software",
        Protection::Desktop => "the desktop needs it",
    }
}
