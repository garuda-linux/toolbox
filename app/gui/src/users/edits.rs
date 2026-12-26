//! The Users and groups page's clicks. Most edit the queue, a new account
//! and a new password run at once. A refused one stays on the page until
//! dismissed or the next click is taken. Also the lock flags that came in.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::users::account::set_account;
use toolbox_core::features::users::now::{plan_add_user, plan_set_password};
use toolbox_core::features::users::run::RunKind;
use toolbox_core::features::users::{
    self as core_users, Refusal, add_group, keep_user, remove_group, remove_user, set_groups,
};
use toolbox_plan::{Plan, UserName};
use toolbox_services::locks::Locks;
use toolbox_state::Snapshot;

use super::Users;
use crate::command::{AppCommand, UserEdit, UsersCommand};
use crate::lane::Asked;
use crate::page::PageId;
use crate::page_service::{Answer, Handled, Output, Owner, PageService, PlanOwner, Run, answers};
use crate::refused::{AnySlot, Refused, queue, queue_or_refuse};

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
                self.refusal.set(None);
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
            UsersCommand::AddUser { user, password } => {
                let plan = plan_add_user((**user).clone(), password.clone());
                self.run_now(plan, RunKind::NewAccount, &user.parts().name)
            }
            UsersCommand::SetPassword { user, password } => {
                match plan_set_password(user, password.clone(), snapshot) {
                    Ok(plan) => self.run_now(plan, RunKind::Password, user),
                    Err(refusal) => {
                        let refused = Refused::new(refusal, user.to_string());
                        self.set_refusal(Some(refused));
                        Handled::taken()
                    }
                }
            }
            UsersCommand::ShowConsole => Handled::answer(Answer::ShowConsole),
        }
    }

    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::Users, &mut self.refusal))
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

        // A plan that ended during the read asked for one more.
        self.stale = self.stale && self.reading();

        answers((before != self.flags()).then_some(Answer::Recombine))
    }

    /// A plan ended: it may have locked an account or set a password.
    fn plan_finished(&mut self, end: PlanEnd) -> Vec<AppCommand> {
        self.run = core::mem::take(&mut self.run).finished(end);
        let before = self.flags();
        self.stale = self.locks != Locks::NotAsked;
        if self.reading() {
            self.read();
        }

        answers(before.map(|_| Answer::Recombine))
    }
}

impl PlanOwner for Users {
    fn plan_started(&mut self) -> Vec<AppCommand> {
        self.run = core::mem::take(&mut self.run).started();
        Vec::new()
    }

    fn plan_refused(&mut self) -> Vec<AppCommand> {
        let (run, user) = core::mem::take(&mut self.run).refused();
        self.run = run;
        if let Some(user) = user {
            let refused = Refused::new(Refusal::Busy, user.to_string());
            self.set_refusal(Some(refused));
        }

        Vec::new()
    }
}

impl Users {
    /// The Console stays closed, as the page shows how the run went.
    fn run_now(&mut self, plan: Plan, kind: RunKind, user: &UserName) -> Handled {
        self.set_refusal(None);
        self.started(kind, user.clone());
        Handled::answer(Answer::Run(Run {
            plan,
            owner: Owner::Users,
            output: Output::Page,
        }))
    }

    fn edit(&mut self, edit: &UserEdit, changes: &ChangeSet, snapshot: &Snapshot) -> Handled {
        let subject = match edit {
            UserEdit::SetLocked { user, lock: _ }
            | UserEdit::SetGroups { user, groups: _ }
            | UserEdit::Set { user, edit: _ }
            | UserEdit::Remove { user, home: _ } => user.to_string(),
            UserEdit::AddGroup(group) | UserEdit::RemoveGroup(group) => group.to_string(),
        };

        let command = AppCommand::Users(UsersCommand::Edit(edit.clone()));
        let locks = &self.locks;
        queue_or_refuse(
            &mut self.refusal,
            command,
            subject,
            changes,
            |queued| match edit {
                UserEdit::SetLocked { user, lock } => {
                    core_users::set_locked(user, *lock, locks.of(user), queued, snapshot)
                }
                UserEdit::SetGroups { user, groups } => set_groups(user, groups, queued, snapshot),
                UserEdit::Set {
                    user,
                    edit: account,
                } => set_account(user, account.clone(), queued, snapshot),
                UserEdit::Remove { user, home } => remove_user(user, *home, queued, snapshot),
                UserEdit::AddGroup(group) => add_group(group, queued, snapshot),
                UserEdit::RemoveGroup(group) => remove_group(group, queued, snapshot),
            },
        )
    }
}
