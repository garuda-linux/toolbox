//! What a change says beside its plan. The command that runs it now and
//! `queue add` both ask here, so neither knows a note the other lacks.

#[cfg(test)]
mod tests;

use core::slice;

use toolbox_catalog::ToggleCatalog;
use toolbox_core::domains::Packages;
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::kernels::view::{BootMenus, Listing};
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::{PackageName, Plan, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::aur::AurRoute;
use toolbox_state::boot::BootLoader;

use crate::accounts::home_note;
use crate::change::{Refused, staying};
use crate::out::{OutputSettings, warn};
use crate::packages::{aur, left_out, still_needed};
use crate::queue::{Queueable, SystemReads};

#[derive(Clone, Copy)]
pub struct Notes<'a> {
    pub pages: &'a [&'a ToggleCatalog],
    pub snapshot: &'a Snapshot,
    pub system: &'a dyn SystemReads,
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

    /// The plan of `change`, which runs now, after its notes. `queued` is
    /// what it puts on an empty queue. A refused one gives none.
    ///
    /// # Errors
    ///
    /// The refusal in `queued`.
    pub fn planned(
        self,
        change: &Queueable<'_>,
        queued: Result<ChangeSet, Refused>,
        settings: OutputSettings,
    ) -> Result<Plan, Refused> {
        let queued = queued?;
        for note in self.of(change, &ChangeSet::default(), &queued) {
            warn(settings, &note);
        }

        Ok(plan(&queued))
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
