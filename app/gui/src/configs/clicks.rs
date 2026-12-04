//! The Config Files page's clicks. A step that runs in the Console goes
//! back to App as an [`super::Act`]. A refused open, edit or view stays on the
//! page until dismissed or the next one is taken. Also the work that came
//! in and the steps a plan's run brings.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::configs::session::Phase;
use toolbox_core::features::configs::{ConfigKey, Refusal};
use toolbox_state::Snapshot;

use super::jobs::{Jobs, Landed};
use super::{Act, Configs};
use crate::command::{AppCommand, ConfigsCommand};
use crate::page::PageId;
use crate::page_service::{Answer, Handled, PageService, answers, dismissed};
use crate::refused::Refused;

impl PageService for Configs {
    fn dismiss_refusal(&mut self, page: PageId) -> bool {
        dismissed(page, PageId::Configs, || self.set_refusal(None))
    }

    /// The page looks for its files once it shows, and takes what its
    /// work brought. An edit that needs the user again, with changes to
    /// review or how it ended, brings the page back.
    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        if page == PageId::Configs {
            self.open();
        }

        let landed = self.jobs.as_ref().map(Jobs::landed).unwrap_or_default();
        let mut acts = Vec::new();
        for result in landed {
            let work = match result {
                Landed::Listed(listing) => {
                    self.listing = Some(listing);
                    self.revision = self.revision.wrapping_add(1);
                    self.listing_asked = false;
                    None
                }
                Landed::Fetched(result) => self.session.fetched(result),
                Landed::Compared(result) => {
                    self.compared = self.compared.wrapping_add(1);
                    self.session.compared(result)
                }
                Landed::Viewed(number, result) => {
                    self.viewing.read(number, result);
                    None
                }
            };

            acts.extend(work.and_then(|work| self.perform(work)));
        }

        let phase = self.session.phase();
        let review = phase != core::mem::replace(&mut self.seen, phase)
            && matches!(
                phase,
                Phase::Review | Phase::Saved | Phase::Unchanged | Phase::Failed
            );

        let review = review.then_some(Answer::CloseConsole);
        answers(acts.into_iter().map(Answer::Configs).chain(review))
    }

    fn plan_started(&mut self) -> Vec<AppCommand> {
        let work = self.session.plan_started();
        act_answers(work.and_then(|next| self.perform(next)))
    }

    /// A plan was refused because another one runs.
    fn plan_refused(&mut self) -> Vec<AppCommand> {
        let work = self.session.plan_refused();
        act_answers(work.and_then(|next| self.perform(next)))
    }

    /// A plan ended. Any plan may have added or removed a file of the
    /// catalog, so the page looks again once it looked at all.
    fn plan_finished(&mut self, end: PlanEnd) -> Vec<AppCommand> {
        if self.listing.is_some() {
            self.list();
        }

        let work = self.session.plan_finished(end);
        act_answers(work.and_then(|next| self.perform(next)))
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        _changes: &ChangeSet,
        _snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Configs(command) = command else {
            return Handled::Passed;
        };

        let act = match command {
            ConfigsCommand::Refresh => {
                self.refresh();
                None
            }
            ConfigsCommand::Open(key) => {
                let result = self.open_home(key);
                self.refuse(result, key);
                None
            }
            ConfigsCommand::Edit(key) => {
                let (result, act) = match self.edit(key) {
                    Ok(act) => (Ok(()), act),
                    Err(code) => (Err(code), None),
                };

                self.refuse(result, key);
                act
            }
            ConfigsCommand::View(key) => {
                let result = self.view(key);
                self.refuse(result, key);
                None
            }
            ConfigsCommand::CloseView => {
                self.close_view();
                None
            }
            ConfigsCommand::Apply => self.apply(),
            ConfigsCommand::Reread => self.reread(),
            ConfigsCommand::Discard => self.discard(),
            ConfigsCommand::Dismiss => {
                self.dismiss();
                None
            }
            // The Console is App's.
            ConfigsCommand::ShowConsole => return Handled::Passed,
        };

        Handled::answers(act_answers(act))
    }
}

impl Configs {
    fn refuse(&mut self, result: Result<(), Refusal>, key: &ConfigKey) {
        let refusal = result
            .err()
            .map(|refusal| Refused::new(refusal, key.to_string()));

        self.set_refusal(refusal);
    }
}

fn act_answers(act: Option<Act>) -> Vec<AppCommand> {
    answers(act.map(Answer::Configs))
}
