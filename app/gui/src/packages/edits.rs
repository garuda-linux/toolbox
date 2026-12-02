//! The Packages page's clicks: the installs and removals, which wait in
//! the queue, and the package or AUR list it shows. A refused one stays
//! on the page until dismissed or the next is taken. Also the reads that
//! came in.

#[cfg(test)]
mod tests;

use toolbox_core::features::packages::aur;
use toolbox_core::features::packages::queue::toggle;
use toolbox_core::{ChangeSet, Snapshot};
use toolbox_services::aur_orders::Ask;

use super::{Landed, Packages, PackagesRefusal, UpgradeRead};
use crate::command::{AppCommand, PackagesCommand};
use crate::page::PageId;
use crate::page_service::{Answer, Handled, PageService, PlanEnd, answers, dismissed};
use crate::refused::queue_or_keep;

impl Packages {
    pub const fn refusal(&self) -> Option<&PackagesRefusal> {
        self.refusal.as_ref()
    }

    pub fn set_refusal(&mut self, refusal: Option<PackagesRefusal>) {
        self.refusal = refusal;
    }
}

impl PageService for Packages {
    fn dismiss_refusal(&mut self, page: PageId) -> bool {
        dismissed(page, PageId::Packages, || self.set_refusal(None))
    }

    /// An answer for a package the view left is dropped. A new copy of
    /// the AUR joins the snapshot the pages share.
    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        if page == PageId::Packages {
            self.open();
        }

        let landed = self.jobs.as_ref().map(|jobs| jobs.lane.landed());
        let mut aur_landed = false;
        for result in landed.into_iter().flatten() {
            match result {
                Landed::Index(index) => {
                    self.index = index;
                    self.reads.index = false;
                }
                Landed::Aur(aur, names) => {
                    self.aur = aur;
                    if names.is_some() {
                        self.aur_names = names;
                        aur_landed = true;
                    }
                }
                Landed::Info(package, info) => {
                    self.reads.info = false;
                    self.change_shown(&package, |shown| shown.info = *info);
                }
                Landed::History(package, lines) => {
                    self.reads.history = false;
                    self.change_shown(&package, |shown| shown.history = lines);
                }
                Landed::Orders(landing) => self.landing = Some(landing),
                Landed::Upgrade(plan) => self.upgrade = UpgradeRead::Planned(plan),
            }
        }

        answers(aur_landed.then_some(Answer::Recombine))
    }

    /// A plan may have installed or removed packages, but changed nothing
    /// of the AUR. Reads again once the page was opened.
    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        if self.opened {
            self.read_local();
        }

        Vec::new()
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Packages(command) = command else {
            return Handled::Passed;
        };

        match command {
            PackagesCommand::Toggle { package, wish } => {
                queue_or_keep(&mut self.refusal, changes, |changes| {
                    toggle(package, *wish, snapshot, changes)
                })
            }
            PackagesCommand::ToggleAur { package, wish } => {
                queue_or_keep(&mut self.refusal, changes, |changes| {
                    aur::toggle(package, *wish, snapshot, changes)
                })
            }
            PackagesCommand::Show(package) => {
                self.show(package);
                Handled::taken()
            }
            PackagesCommand::OpenAur => {
                self.open_aur();
                Handled::taken()
            }
            PackagesCommand::ReadOrders => {
                self.ask_orders(changes, snapshot, Ask::Every);
                Handled::taken()
            }
            PackagesCommand::CancelApply => {
                self.end_apply();
                Handled::taken()
            }
            // Home's status and facts count packages too, which App reads.
            PackagesCommand::Refresh => Handled::Passed,
        }
    }
}
