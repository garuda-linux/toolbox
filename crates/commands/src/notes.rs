//! What a change says beside its plan. The command that runs it now and
//! `queue add` both ask here, so neither knows a note the other lacks.

mod dead_link;
#[cfg(test)]
mod tests;

use core::slice;

use toolbox_catalog::ToggleCatalog;
use toolbox_cli::args::UnitChange;
use toolbox_core::domains::Packages;
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::kernels::view::{BootMenus, Listing};
use toolbox_core::features::services::{Unasked, asked_units};
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::{EntryId, PackageName, Toggle, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::aur::AurRoute;
use toolbox_state::boot::BootLoader;

use self::dead_link::dead_link;
use crate::accounts::home_note;
use crate::apply::ToRun;
use crate::change::{Refused, session_units, staying};
use crate::out::{OutputSettings, warn};
use crate::packages::{aur, left_out, still_needed, warn_unread_of};
use crate::queue::{Queueable, SystemReads};

/// What a change that runs now puts on an empty queue. Only [`Notes`] opens
/// it, so no command plans one without its notes.
#[derive(Debug)]
#[must_use = "the change does nothing until it is planned"]
pub struct Queued(ChangeSet);

#[derive(Clone, Copy)]
pub struct Notes<'a> {
    pub pages: &'a [&'a ToggleCatalog],
    pub snapshot: &'a Snapshot,
    pub system: &'a dyn SystemReads,
}

#[cfg(test)]
impl Queued {
    pub fn plan(&self) -> toolbox_plan::Plan {
        plan(&self.0)
    }
}

impl<'a> Notes<'a> {
    /// For a change that is no switch of a page.
    pub const fn new(snapshot: &'a Snapshot, system: &'a dyn SystemReads) -> Self {
        Self {
            pages: &[],
            snapshot,
            system,
        }
    }

    /// The notes of `change`, which made the queue `before` into `after`.
    pub fn of(self, change: &Queueable<'_>, before: &ChangeSet, after: &ChangeSet) -> Vec<String> {
        let snapshot = self.snapshot;

        let mut notes = match change {
            Queueable::Package(args, want) => {
                let mut notes = left_out(&args.packages, *want, snapshot, before);
                if !want.is_on() {
                    notes.extend(still_needed(&args.packages, snapshot, before));
                }

                notes
            }
            Queueable::Install(args) => {
                let mut notes = left_out(&args.packages, Toggle::On, snapshot, before);
                if args.aur {
                    let route = snapshot.part::<AurRoute>();
                    notes.extend(route.and_then(aur::old_path_note));
                }

                notes
            }
            Queueable::EditUser(args) => home_note(args).into_iter().collect(),
            Queueable::Toggle(args, want) => staying(
                self.pages,
                slice::from_ref(&args.id),
                *want,
                snapshot,
                before,
            ),
            Queueable::App(..)
            | Queueable::Unit(..)
            | Queueable::Kernel(..)
            | Queueable::DefaultKernel(_)
            | Queueable::Task(_)
            | Queueable::Dkms(_)
            | Queueable::Locale(..)
            | Queueable::SystemLocale(_)
            | Queueable::Pack(..)
            | Queueable::Lock(..)
            | Queueable::RemoveUser(_)
            | Queueable::Group(..)
            | Queueable::BootSet(_)
            | Queueable::AddParameter(_)
            | Queueable::RemoveParameter(_)
            | Queueable::Driver(..)
            | Queueable::Tweak(_)
            | Queueable::Merge(_) => Vec::new(),
        };

        notes.extend(self.default_removed(before, after));
        notes
    }

    /// Warns of the repositories that could not be read, when one of them may
    /// hold what `change` names. It comes before a refusal that it explains.
    pub fn warn_unread(self, change: &Queueable<'_>, settings: OutputSettings) {
        if change.names_packages() {
            warn_unread_of(settings, self.snapshot);
        }
    }

    /// `refused` of `change`, or what [`Self::dead_link`] says in its place
    /// when there was nothing to do.
    pub fn refused(self, change: &Queueable<'_>, refused: Refused) -> Refused {
        if matches!(refused, Refused::NothingToDo(_) | Refused::Unknown(_)) {
            self.dead_link(change).unwrap_or(refused)
        } else {
            refused
        }
    }

    /// The links a deleted unit file left behind, when `change` switches that
    /// unit off.
    pub fn dead_link(self, change: &Queueable<'_>) -> Option<Refused> {
        let Queueable::Unit(UnitChange::Disable, args) = change else {
            return None;
        };

        let scope = UnitScope::from_user(args.user);
        dead_link(
            scope,
            &args.unit,
            &self.system.links_left(scope, &args.unit),
        )
    }

    /// The plan of `change`, which runs now, after its notes, with what its
    /// question wants typed. A refused one prints only that a package database
    /// was not read.
    ///
    /// # Errors
    ///
    /// The refusal in `queued`, or [`Self::refused`] in its place.
    pub fn planned(
        self,
        change: &Queueable<'_>,
        queued: Result<Queued, Refused>,
        settings: OutputSettings,
    ) -> Result<ToRun, Refused> {
        self.warn_unread(change, settings);
        let Queued(queued) = queued.map_err(|refused| self.refused(change, refused))?;

        for note in self.of(change, &ChangeSet::default(), &queued) {
            warn(settings, &note);
        }

        let to_run = to_run(&queued);
        Ok(ToRun {
            typed: to_run.typed.or_else(|| change.typed(self.snapshot)),
            plan: to_run.plan,
        })
    }

    /// [`Self::planned`] of the choices `ids` of the Setup Assistant, which
    /// never wait in the queue.
    ///
    /// # Errors
    ///
    /// The refusal in `queued`.
    pub fn planned_choices(
        self,
        ids: &[EntryId],
        queued: Result<Queued, Refused>,
        settings: OutputSettings,
    ) -> Result<ToRun, Refused> {
        let Queued(queued) = queued?;
        let empty = ChangeSet::default();

        for note in staying(self.pages, ids, Toggle::On, self.snapshot, &empty) {
            warn(settings, &note);
        }

        Ok(to_run(&queued))
    }

    /// As on the Kernels page. The GRUB menu is read only once the change
    /// takes a kernel away.
    fn default_removed(self, before: &ChangeSet, after: &ChangeSet) -> Option<String> {
        let leaves = |kernel: &PackageName| {
            let is_off = |queue: &ChangeSet| queue.wish::<Packages>(kernel) == Some(&Toggle::Off);
            is_off(after) && !is_off(before)
        };

        let (kernels, _) = kernels_of(self.snapshot)?;
        if BootLoader::is_sdboot(self.snapshot)
            || !kernels.iter().any(|kernel| leaves(&kernel.name))
        {
            return None;
        }

        let menu = self.system.grub_menu();
        let menus = BootMenus {
            grub: menu.as_ref(),
            sdboot: None,
        };

        let listing = Listing::of(self.snapshot, menus)?;
        let kernel = listing.default_removed(after).filter(|name| leaves(name))?;

        Some(format!(
            "GRUB_DEFAULT names the entry of {kernel}, GRUB will start the first entry after the removal"
        ))
    }
}

/// The plan of `queue`. One that touches what the session lives on wants the
/// names of those units typed.
pub fn to_run(queue: &ChangeSet) -> ToRun {
    let (plan, asks) = Unasked::of(queue).into_parts();

    ToRun {
        plan,
        typed: session_units(&asked_units(&asks)),
    }
}

/// A change built onto an empty queue, for a command that carries it out now.
///
/// # Errors
///
/// What `build` refused, or [`Refused::NothingToDo`] with the reason
/// `nothing` gives when the system is as asked already.
pub fn fresh(
    nothing: impl FnOnce() -> String,
    build: impl FnOnce(&mut ChangeSet) -> Result<(), Refused>,
) -> Result<Queued, Refused> {
    let mut changes = ChangeSet::default();
    build(&mut changes)?;

    if plan(&changes).is_empty() {
        return Err(Refused::nothing(nothing()));
    }

    Ok(Queued(changes))
}
