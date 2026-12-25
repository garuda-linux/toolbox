//! The Boot options page's edits, which wait in the queue. A refused one
//! stays on the page until dismissed or the next edit is taken. Also the
//! menu and the file that came in.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::boot::edit::{Edit, EditCode, edit};
use toolbox_core::features::boot::{grub, set_loader};
use toolbox_plan::sdboot::LoaderSetting;
use toolbox_services::boot_menu::Menu;
use toolbox_state::Snapshot;
use toolbox_state::boot::BootLoader;
use toolbox_system::MenuRead;

use super::jobs::Answer as Dialog;
use super::{Boot, Chooser, FileKind};
use crate::command::{AppCommand, BootCommand};
use crate::page::PageId;
use crate::page_service::{Answer, Handled, PageService, answers};
use crate::refused::{AnySlot, queue_or_refuse};

impl PageService for Boot {
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::Boot, &mut self.refusal))
    }

    /// The systemd-boot settings come with the menu, and a wish the file
    /// now meets drops out of the queue. A file the user chose comes back
    /// as its edit.
    fn take(&mut self, page: PageId, snapshot: &Snapshot) -> Vec<AppCommand> {
        // The Kernels page takes its default from the same menu read.
        if matches!(page, PageId::Boot | PageId::Kernels) {
            self.open(BootLoader::is_sdboot(snapshot) || grub(snapshot).is_ok());
        }

        let before = self.menu_identity();
        let mut picked = None;
        if let Some(jobs) = self.jobs.as_mut() {
            if let Some(read) = jobs.menu_read().filter(|read| *read != MenuRead::Cancelled) {
                self.menu = Arc::new(Menu::Read(read));

                // A plan that ended during the read asked for one more.
                self.stale = self.stale && jobs.reading();
            }

            if let Some(answered) = jobs.picked() {
                self.chooser = match answered {
                    Dialog::Chose(file) => {
                        picked = Some(file);
                        Chooser::Idle
                    }
                    Dialog::Cancelled => Chooser::Idle,
                    Dialog::Failed => Chooser::Failed,
                };
            }
        }

        let menu = (self.menu_identity() != before).then_some(Answer::Recombine);
        let edit = picked.map(|picked| {
            Answer::EditBoot(match picked.kind {
                FileKind::Background => Edit::Background(Some(picked.path)),
                FileKind::Theme => Edit::Theme(Some(picked.path)),
            })
        });

        answers(menu.into_iter().chain(edit))
    }

    /// A plan may have generated the menu again.
    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        let before = self.loader();
        self.stale = *self.menu != Menu::NotAsked;
        if self.reading() {
            self.read();
        }

        answers(before.map(|_| Answer::Recombine))
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Boot(command) = command else {
            return Handled::Passed;
        };

        match command {
            BootCommand::Edit(change) => self.edit(change.clone(), changes, snapshot),
            BootCommand::Loader(setting) => self.set_loader(setting, changes, snapshot),
            BootCommand::Refresh => {
                self.refresh();
                Handled::answers(vec![AppCommand::ReadSystem])
            }
            BootCommand::Choose {
                kind,
                title,
                filter,
            } => {
                self.choose(*kind, title, filter);
                Handled::taken()
            }
            BootCommand::Propose(kernel) => {
                self.propose(Some(kernel.clone()));
                Handled::answers(vec![AppCommand::Answer(Answer::ShowPage(PageId::Boot))])
            }
            BootCommand::DropProposal => {
                self.propose(None);
                Handled::taken()
            }
        }
    }
}

impl Boot {
    /// Also for a file the chooser picked, which comes from the page's
    /// own reads.
    pub fn edit(&mut self, change: Edit, changes: &ChangeSet, snapshot: &Snapshot) -> Handled {
        let value = change.value();
        let command = AppCommand::Boot(BootCommand::Edit(change.clone()));
        queue_or_refuse(&mut self.refusal, (command, value), changes, |changes| {
            edit(change, changes, snapshot).map_err(|problem| problem.code())
        })
    }

    fn set_loader(
        &mut self,
        setting: &LoaderSetting,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let command = AppCommand::Boot(BootCommand::Loader(setting.clone()));
        let subject = setting.loader_key().into_str().to_owned();
        queue_or_refuse(&mut self.refusal, (command, subject), changes, |changes| {
            set_loader(setting.clone(), changes, snapshot).map_err(EditCode::Refused)
        })
    }
}
