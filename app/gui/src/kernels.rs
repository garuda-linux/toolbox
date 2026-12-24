//! The Kernels page's clicks, the last one it refused, and the dkms
//! reading that the build changes and the page's rows need.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::kernels::view::{BootMenus, Listing};
use toolbox_core::features::kernels::{
    self as core_kernels, install_missing_headers, set_builds, set_headers,
};
use toolbox_core::features::toggles::Subject;
use toolbox_gui_kit::Loadable;
use toolbox_plan::Toggle;
use toolbox_services::dkms::{Dkms, DkmsError};
use toolbox_state::Snapshot;
use toolbox_state::kernels::DkmsEntry;

use crate::command::{AppCommand, KernelCommand, KernelEdit};
use crate::page::PageId;
use crate::page_service::{Handled, PageService};
use crate::reader::{ReadError, ReaderHandle, Watched};
use crate::refused::{AnySlot, Refused, Slot, queue, queue_or_keep};

pub type KernelRefusal = Refused<core_kernels::Refusal, Subject>;

/// What dkms said last. It is slow, so it is no part of the snapshot.
pub type DkmsReading = Loadable<Dkms, ReadError<DkmsError>>;

#[derive(Debug, Default)]
pub struct Kernels {
    refusal: Slot<KernelRefusal>,
    /// `dkms status` runs on a blocking thread, at start and after plans.
    dkms: Watched<Dkms, DkmsError>,
}

impl Kernels {
    pub fn new(dkms: Option<ReaderHandle<Dkms, DkmsError>>) -> Self {
        Self {
            refusal: Slot::default(),
            dkms: Watched::new(dkms),
        }
    }

    pub const fn refusal(&self) -> Option<&KernelRefusal> {
        self.refusal.get()
    }

    pub fn set_refusal(&mut self, refusal: Option<KernelRefusal>) {
        self.refusal.set(refusal);
    }

    pub const fn dkms(&self) -> &DkmsReading {
        self.dkms.reading()
    }

    /// Whether dkms is asked.
    pub const fn reading(&self) -> bool {
        self.dkms.reading().is_loading()
    }

    #[cfg(feature = "testing")]
    pub const fn awaits(&self) -> bool {
        self.dkms.awaits()
    }

    /// The modules of the last answer, which stay while dkms is asked
    /// again. Empty until dkms answered.
    pub fn dkms_entries(&self) -> &[DkmsEntry] {
        self.dkms().get().map_or(&[], Dkms::entries)
    }

    /// Changes with every dkms answer, so the page knows its rows are old.
    pub const fn dkms_revision(&self) -> u64 {
        self.dkms.revision()
    }

    /// The reading a test hands the page, without a reader.
    #[cfg(any(test, feature = "testing"))]
    pub fn with_dkms(dkms: DkmsReading) -> Self {
        Self {
            dkms: Watched::loaded(dkms),
            ..Self::default()
        }
    }
}

/// dkms only changes through the app's own plans, so it is not read again
/// when the window comes back.
impl PageService for Kernels {
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::Kernels, &mut self.refusal))
    }

    /// What `dkms status` printed since the last frame.
    fn take(&mut self, _page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        self.dkms.take();
        Vec::new()
    }

    /// A plan may have installed a kernel or built a module.
    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        self.dkms.refresh();
        Vec::new()
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Kernel(asked) = command else {
            return Handled::Passed;
        };

        let edit = match asked {
            KernelCommand::Edit(edit) => edit,
            KernelCommand::Refresh => {
                self.dkms.refresh();
                return Handled::answers(vec![AppCommand::ReadSystem]);
            }
        };

        let Some(listing) = Listing::of(snapshot, BootMenus::default()) else {
            return Handled::taken();
        };

        match edit {
            KernelEdit::Toggle { kernel, on } => {
                let Some(found) = listing.kernel(kernel) else {
                    return Handled::taken();
                };

                queue_or_keep(&mut self.refusal, command.clone(), changes, |changes| {
                    core_kernels::toggle(found, *on, listing.listed(), changes, snapshot)
                })
            }
            KernelEdit::Headers { kernel, on } => {
                listing.kernel(kernel).map_or_else(Handled::taken, |found| {
                    queue(changes, |changes| {
                        set_headers(found, *on, changes, snapshot);
                    })
                })
            }
            KernelEdit::AllHeaders => queue(changes, |changes| {
                install_missing_headers(listing.kernels(), changes, snapshot);
            }),
            KernelEdit::Builds { kernel, on } => {
                listing.kernel(kernel).map_or_else(Handled::taken, |found| {
                    let builds = listing.builds(found, self.dkms_entries());
                    queue(changes, |changes| {
                        set_builds(&builds, *on, changes, snapshot);
                    })
                })
            }
            KernelEdit::AllBuilds => {
                let builds = listing.all_builds(self.dkms_entries());
                queue(changes, |changes| {
                    set_builds(&builds, Toggle::On, changes, snapshot);
                })
            }
        }
    }
}
