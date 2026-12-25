//! Around `queue apply`: no probe reads the lock flags, the AUR's names
//! or the loader's settings. The command line reads them here once a
//! restored change waits for them. A guard that still waits then fails
//! closed.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use toolbox_aur::AurSource;
use toolbox_cli::Exit;
use toolbox_core::domains::{AurPackages, AurWish};
use toolbox_core::features::boot::leaving_beside_default;
use toolbox_core::features::packages::aur::{AurCatalog, AurNames, may_run, needing_orders};
use toolbox_core::features::packages::queue;
use toolbox_core::features::toggles::Subject;
use toolbox_core::features::{Guard, Refusal, Refused as PageRefusal, Rejected, Unchecked};
use toolbox_core::{ChangeSet, Domain as _};
use toolbox_plan::PackageName;
use toolbox_services::aur_orders::{self, RouteProblemError};
use toolbox_services::i18n::FALLBACK;
use toolbox_services::i18n::changes::why_in;
use toolbox_services::unprobed::{Needs, UnprobedReads, joined};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::boot::CurrentLoader;
use toolbox_system::AurOrderSource;

use super::said::{say, words};
use crate::change::Refused;
use crate::out::{Out, OutputSettings, warn};
use crate::packages::{aur, kept_package};

const REJECTED_HINT: &str = "queue apply takes the change out of the queue";
const LEFT_OUT_HINT: &str = "the build stays queued, take it back with garuda-toolbox queue remove";

/// The helper's answers and the AUR's copy.
pub(super) struct HelperReads<'a> {
    /// For the note when the helper goes through sudo.
    pub settings: OutputSettings,
    pub aur: &'a dyn AurSource,
}

impl UnprobedReads for HelperReads<'_> {
    fn locks(&self) -> Option<AccountLockFlags> {
        crate::root::locks(self.settings)
    }

    fn aur_names(&self) -> Option<Arc<AurNames>> {
        self.aur
            .index()
            .inspect_err(|error| tracing::warn!("{error}"))
            .ok()
            .map(|index| Arc::new(AurCatalog::new(index).names()))
    }

    fn loader(&self) -> Option<CurrentLoader> {
        crate::boot::sdboot::read_menu(self.settings).map(|menu| CurrentLoader::from(&menu))
    }
}

/// A restored queue as it may run.
#[derive(Debug)]
pub(super) struct Checked {
    pub changes: ChangeSet,
    /// Why each AUR build stays out of this run. It stays queued, as the
    /// next one may take it.
    pub left_out: Vec<String>,
    /// What a page's rule refuses by now, without those builds.
    pub rejected: Vec<Rejected>,
}

/// The `restored` queue as it may run against `system`: met by every
/// guard, with the parts of `reads` read only for a change that waits for
/// them. The build orders are not read here, see [`filled`].
///
/// # Errors
///
/// [`Refusal::GuardsWaiting`] when a guard still waits for its part. Its
/// changes are unchecked then, so none of the queue runs.
pub(super) fn checked(
    restored: ChangeSet,
    system: &Snapshot,
    reads: &dyn UnprobedReads,
) -> Result<Checked, Refusal> {
    let mut changes = restored;
    let mut unchecked = Unchecked::all();

    // The kernels' guard never waits for the menu, so it is read before.
    let menu = Needs {
        loader: !leaving_beside_default(&changes, system).is_empty(),
        ..Needs::default()
    };

    let with_menu = joined(system, menu, reads);
    let system = with_menu.as_ref().unwrap_or(system);
    let mut rejected = unchecked.recheck(&mut changes, system);

    // No guard compares with loader.conf. `after` reads it once the run
    // changed it.
    let needs = Needs {
        loader: false,
        ..Needs::of(&changes, unchecked.holding(&changes))
    };

    let left_out = joined(system, needs, reads).map_or_else(Vec::new, |snapshot| {
        let builds: Vec<(PackageName, AurWish)> = changes.queued::<AurPackages>();
        rejected.extend(unchecked.recheck(&mut changes, &snapshot));

        builds
            .iter()
            .filter_map(|(package, wish)| {
                let refused = may_run(package, wish, &snapshot, &changes).err()?;
                Some(build_words(package, &refused))
            })
            .collect()
    });

    unchecked.ready(&changes)?;
    rejected.retain(|gone| gone.domain != AurPackages::ID);

    Ok(Checked {
        changes,
        left_out,
        rejected,
    })
}

/// Why the queued build of `package` cannot run.
fn build_words(package: &PackageName, refused: &PageRefusal<queue::Refusal, Subject>) -> String {
    if refused.refusal == queue::Refusal::Conflicts {
        kept_package(
            package.as_str(),
            refused.refusal,
            Some(refused.subject.as_str()),
        )
        .message()
        .to_owned()
    } else {
        format!("{package} is not in the AUR any more")
    }
}

/// Names what stays out of the run. When nothing else is queued, that is
/// why nothing runs.
pub(super) fn say_left_out(checked: &Checked, out: &mut Out<'_>) -> Option<Exit> {
    let rejected = checked.rejected.iter().map(rejected_words);
    let mut left_out = checked
        .left_out
        .iter()
        .map(|why| (why.clone(), LEFT_OUT_HINT))
        .chain(rejected.map(|why| (why, REJECTED_HINT)))
        .peekable();

    left_out.peek()?;

    if checked.changes.is_empty() {
        for (why, hint) in left_out {
            say(out, &why, hint);
        }

        return Some(Exit::PageRule);
    }

    for (why, _) in left_out {
        warn(out.settings(), &format!("left out: {why}"));
    }

    None
}

/// The change and why a page's rule refuses it by now.
pub(super) fn rejected_words(rejected: &Rejected) -> String {
    format!(
        "{}. {}",
        words()(&rejected.summary),
        why_in(&FALLBACK, &rejected.why)
    )
}

/// `system` with the AUR's names while `changes` holds a build that may
/// conflict with another package. `None` when none does, or the names
/// cannot be read.
pub(super) fn beside_builds(
    changes: &ChangeSet,
    system: &Snapshot,
    reads: &dyn UnprobedReads,
) -> Option<Snapshot> {
    let needs = Needs {
        aur: !needing_orders(changes).is_empty(),
        ..Needs::default()
    };

    joined(system, needs, reads)
}

/// Refuses an AUR build that waits for the window, when the command line
/// starts the helper through sudo.
///
/// # Errors
///
/// [`Refused::Unavailable`] naming the waiting builds.
fn sudo_waits(changes: &ChangeSet, through_sudo: bool) -> Result<(), Refused> {
    let waiting = needing_orders(changes);
    if !through_sudo || waiting.is_empty() {
        return Ok(());
    }

    Err(Refused::Unavailable(format!(
        "{} need the window or a polkit agent, sudo cannot start their build\napply the queue in the window, or run this where pkexec can ask",
        names(&waiting)
    )))
}

/// The checks an apply makes before its plan: a sudo run takes no waiting
/// build, and every build's order is read and filled. The AUR's names tell
/// which queued removal makes room for a build.
///
/// # Errors
///
/// As [`sudo_waits`] and [`filled`].
pub(super) fn prepared(
    changes: &mut ChangeSet,
    (system, reads): (&Snapshot, &dyn UnprobedReads),
    through_sudo: bool,
    route: Result<(), RouteProblemError>,
    orders: &dyn AurOrderSource,
) -> Result<(), Refused> {
    sudo_waits(changes, through_sudo)?;
    let named = beside_builds(changes, system, reads);
    filled(changes, named.as_ref().unwrap_or(system), route, orders)
}

/// Reads and fills the build orders of the queued AUR builds before the
/// plan, as the window does before every Apply. Nothing builds on a
/// queue that is not all built.
///
/// # Errors
///
/// [`Refused::Unavailable`] naming the first build without its order.
pub fn filled(
    changes: &mut ChangeSet,
    system: &Snapshot,
    route: Result<(), RouteProblemError>,
    orders: &dyn AurOrderSource,
) -> Result<(), Refused> {
    aur::filled(changes, system, orders, route, aur_orders::run_counter())
}

pub fn names(packages: &[PackageName]) -> String {
    toolbox_text::joined(packages)
}

/// `probed` after the run of `changes`, with the parts their domains
/// compare with, so what the run met leaves the queue.
pub fn after(probed: Snapshot, changes: &ChangeSet, reads: &dyn UnprobedReads) -> Snapshot {
    joined(&probed, Needs::of(changes, []), reads).unwrap_or(probed)
}

pub fn refused(refusal: Refusal, out: &mut Out<'_>) -> Exit {
    match refusal {
        Refusal::GuardsWaiting { guard } => {
            let (error, hint) = guard_words(guard);
            say(out, error, hint);
        }
        Refusal::OrderWaits { names: waiting } => say(
            out,
            &format!("no build order yet for {}", names(&waiting)),
            "take the AUR builds out of the queue with garuda-toolbox queue remove, then apply the rest",
        ),
    }

    Exit::Unavailable
}

const fn guard_words(guard: Guard) -> (&'static str, &'static str) {
    match guard {
        Guard::UserLocks => (
            "a queued account change waits for the lock state of the accounts",
            "the helper did not answer: try again, or take the change back with garuda-toolbox queue remove",
        ),
        Guard::AurPackages => (
            "a queued AUR build waits for the package list of the AUR",
            "the list could not be read: try again later, or take the build back with garuda-toolbox queue remove",
        ),
        Guard::Users | Guard::Memberships => (
            "a queued account change waits, as the accounts of this system could not be read",
            "try again, or take the change back with garuda-toolbox queue remove",
        ),
        Guard::Kernels
        | Guard::Locales
        | Guard::LanguagePacks
        | Guard::PackageRemovals
        | Guard::Plymouth
        | Guard::Grub
        | Guard::ModuleBlacklist
        | Guard::NewGroups
        | Guard::Hblock
        | Guard::WifiBackend
        | Guard::Services => (
            "a queued change waits for a part of the system that could not be read",
            "try again, or take the change back with garuda-toolbox queue remove",
        ),
    }
}
