//! The Languages page's clicks, which all edit the queue, and the last one
//! it refused.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::locales::view::{add_missing_packs, toggle_pack};
use toolbox_core::features::locales::{self as core_locales, choose_system};
use toolbox_services::queue::clicked::on_copy;
use toolbox_state::Snapshot;

use crate::command::{AppCommand, LocaleCommand};
use crate::page::PageId;
use crate::page_service::{Handled, PageService};
use crate::refused::{AnySlot, Refused, Slot, queue_or_keep, queue_or_refuse};

pub type LocaleRefusal = Refused<core_locales::Refusal>;

#[derive(Debug, Default)]
pub struct Locales {
    refusal: Slot<LocaleRefusal>,
}

impl Locales {
    pub const fn refusal(&self) -> Option<&LocaleRefusal> {
        self.refusal.get()
    }

    pub fn set_refusal(&mut self, refusal: Option<LocaleRefusal>) {
        self.refusal.set(refusal);
    }
}

impl PageService for Locales {
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::Locales, &mut self.refusal))
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Locale(locale) = command else {
            return Handled::Passed;
        };

        match locale {
            LocaleCommand::Toggle { entry, on } => {
                let subject = entry.locale.as_str().to_owned();
                queue_or_refuse(
                    &mut self.refusal,
                    command.clone(),
                    subject,
                    changes,
                    |changes| core_locales::toggle(entry, *on, changes, snapshot),
                )
            }
            LocaleCommand::System(locale) => {
                let subject = locale.as_str().to_owned();
                queue_or_refuse(
                    &mut self.refusal,
                    command.clone(),
                    subject,
                    changes,
                    |changes| choose_system(locale.clone(), changes, snapshot),
                )
            }
            LocaleCommand::TogglePack { package, on } => {
                queue_or_keep(&mut self.refusal, command.clone(), changes, |changes| {
                    toggle_pack(package, *on, changes, snapshot).map_err(|refused| {
                        Refused::new(refused.refusal, refused.subject.as_str().to_owned())
                    })
                })
            }
            LocaleCommand::AddMissingPacks { search } => {
                let (edit, added) = on_copy(changes, |changes| {
                    add_missing_packs(search, changes, snapshot)
                });

                tracing::debug!("queued {added} missing language packs");
                Handled::edit(edit)
            }
            LocaleCommand::Refresh => Handled::answers(vec![AppCommand::ReadSystem]),
        }
    }
}
