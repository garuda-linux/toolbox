//! The Users and groups page's clicks that edit the queue. A refused one
//! stays on the page until dismissed or the next click is taken. Also the
//! lock flags that came in and the runs the page sent.

#[cfg(test)]
mod tests;

use toolbox_core::features::users::account::set_account;
use toolbox_core::features::users::{
    self as core_users, add_group, keep_user, remove_group, remove_user, set_groups,
};
use toolbox_core::{ChangeSet, Snapshot};
use toolbox_plan::Toggle;
use toolbox_services::locks::Locks;

use super::Users;
use crate::command::{AppCommand, UserEdit, UsersCommand};
use crate::lane::Asked;
use crate::page::PageId;
use crate::page_service::{Answer, Handled, PageService, PlanEnd, answers, dismissed};
use crate::refused::{queue, queue_or_refuse};

impl PageService for Users {
    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Users(command) = command else {
            return Handled::Passed;
        };

        match command {
            UsersCommand::Keep(user) => {
                self.refusal = None;
                queue(changes, |changes| keep_user(user, changes))
            }
            UsersCommand::Edit(edit) => self.edit(edit, changes, snapshot),
            UsersCommand::Refresh => {
                self.refresh();
                Handled::answers(vec![AppCommand::ReadSystem])
            }
            UsersCommand::DismissRun => {
                self.dismiss_run();
                Handled::taken()
            }
            UsersCommand::AddUser {
                user: _,
                password: _,
            }
            | UsersCommand::SetPassword {
                user: _,
                password: _,
            }
            | UsersCommand::ShowConsole => Handled::Passed,
        }
    }

    fn dismiss_refusal(&mut self, page: PageId) -> bool {
        dismissed(page, PageId::Users, || self.set_refusal(None))
    }

    /// The answers since the last frame. New lock flags join the snapshot
    /// the pages share.
    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        if page == PageId::Users {
            self.open();
        }

        let Some(answer) = self.reads.as_mut().and_then(Asked::take) else {
            return Vec::new();
        };

        if let Err(problem) = &answer {
            tracing::info!("the lock state of accounts is unknown: {problem:?}");
        }

        let before = self.flags();
        self.locks = Locks::from(answer);

        answers((before != self.flags()).then_some(Answer::Recombine))
    }

    fn plan_started(&mut self) -> Vec<AppCommand> {
        self.run = core::mem::take(&mut self.run).started();
        Vec::new()
    }

    fn plan_refused(&mut self) -> Vec<AppCommand> {
        self.run = core::mem::take(&mut self.run).refused();
        Vec::new()
    }

    /// A plan ended: it may have locked an account or set a password.
    fn plan_finished(&mut self, end: PlanEnd) -> Vec<AppCommand> {
        self.run = core::mem::take(&mut self.run).finished(end.succeeded());
        if self.locks != Locks::NotAsked {
            self.read();
        }

        Vec::new()
    }
}

impl Users {
    fn edit(&mut self, edit: &UserEdit, changes: &ChangeSet, snapshot: &Snapshot) -> Handled {
        let subject = match edit {
            UserEdit::SetLocked { user, locked: _ }
            | UserEdit::SetGroups { user, groups: _ }
            | UserEdit::Set { user, edit: _ }
            | UserEdit::Remove { user, home: _ } => user.to_string(),
            UserEdit::AddGroup(group) | UserEdit::RemoveGroup(group) => group.to_string(),
        };

        let locks = &self.locks;
        queue_or_refuse(&mut self.refusal, subject, changes, |queued| match edit {
            UserEdit::SetLocked { user, locked } => {
                let wish = Toggle::from_on(*locked);
                core_users::set_locked(user, wish, locks.of(user), queued, snapshot)
            }
            UserEdit::SetGroups { user, groups } => set_groups(user, groups, queued, snapshot),
            UserEdit::Set {
                user,
                edit: account,
            } => set_account(user, account.clone(), queued, snapshot),
            UserEdit::Remove { user, home } => remove_user(user, *home, queued, snapshot),
            UserEdit::AddGroup(group) => add_group(group, queued, snapshot),
            UserEdit::RemoveGroup(group) => remove_group(group, queued, snapshot),
        })
    }
}
