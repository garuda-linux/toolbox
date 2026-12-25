use std::borrow::Cow;

use egui::Context;
use toolbox_core::features::RefusalText as _;
use toolbox_core::features::users::input::InputProblem;
use toolbox_core::features::users::rows::QueuedForUser;
use toolbox_core::features::users::run::{PageRun, RunKind, RunPhase};
use toolbox_plan::{InvalidFullNameError, InvalidPasswordError, Toggle};
use toolbox_services::locks::Locks;
use toolbox_system::pkexec::Refusal;

use crate::i18n;
use crate::i18n::Arg;

/// Why a change or a typed value was refused. `name` names the account
/// or group a refusal is about.
pub fn problem(ctx: &Context, problem: InputProblem, name: &str) -> Cow<'static, str> {
    problem.text_id().map_or_else(Cow::default, |id| {
        i18n::text_with(ctx, id, &[("name", Arg::from(name))])
    })
}

pub(super) fn full_name_problem(ctx: &Context, rule: InvalidFullNameError) -> Cow<'static, str> {
    InputProblem::FullName(rule)
        .text_id()
        .map_or_else(Cow::default, |id| i18n::text(ctx, id))
}

/// What is wrong with a typed password.
pub(super) fn password_problem(ctx: &Context, problem: InvalidPasswordError) -> Cow<'static, str> {
    i18n::text(ctx, password_id(problem))
}

pub(super) fn mismatch(ctx: &Context) -> Cow<'static, str> {
    i18n::text(ctx, "users-password-mismatch")
}

const fn password_id(problem: InvalidPasswordError) -> &'static str {
    match problem {
        InvalidPasswordError::Empty => "users-password-empty",
        InvalidPasswordError::Blank => "users-password-blank",
        InvalidPasswordError::TooLong { max: _ } => "users-password-too-long",
        InvalidPasswordError::ControlCharacter => "users-password-control-character",
    }
}

/// The note on why the lock flags are missing, `None` once they are known
/// or before the page asked.
pub fn locks(ctx: &Context, locks: &Locks) -> Option<Cow<'static, str>> {
    match locks {
        Locks::NotAsked | Locks::Known(_) => None,
        Locks::Loading => Some(i18n::text(ctx, "users-locks-loading")),
        Locks::Refused(refusal) => Some(i18n::text(ctx, refused_lock_id(*refusal))),
        Locks::Unknown => Some(i18n::text(ctx, "users-locks-unknown")),
    }
}

pub const fn refused_lock_id(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Dismissed => "users-locks-dismissed",
        Refusal::Denied => "users-locks-denied",
        Refusal::NoAgent => "users-locks-no-agent",
        Refusal::HelperMissing => "users-locks-helper-missing",
        Refusal::Broken => "users-locks-broken",
    }
}

/// The words of the state beside a user's name for what waits in the queue.
pub(super) fn queued(ctx: &Context, queued: &QueuedForUser) -> Option<Cow<'static, str>> {
    let id = match (queued.removal, queued.lock, queued.count()) {
        (_, _, 0) => return None,
        (Some(_), _, _) => "users-tag-removal",
        (None, Some(Toggle::On), 1) => "users-tag-lock",
        (None, Some(Toggle::Off), 1) => "users-tag-unlock",
        (None, _, count) => {
            let count = [("count", Arg::from(count))];
            return Some(i18n::text_with(ctx, "users-tag-queued", &count));
        }
    };

    Some(i18n::text(ctx, id))
}

pub fn run(ctx: &Context, run: &PageRun) -> Option<Cow<'static, str>> {
    let PageRun::Run { kind, user, phase } = run else {
        return None;
    };

    let id = match (kind, phase) {
        (RunKind::Password, RunPhase::Sent | RunPhase::Running) => "users-run-password-running",
        (RunKind::NewAccount, RunPhase::Sent | RunPhase::Running) => {
            "users-run-new-account-running"
        }
        (RunKind::Password, RunPhase::Done) => "users-run-password-done",
        (RunKind::NewAccount, RunPhase::Done) => "users-run-new-account-done",
        (RunKind::Password, RunPhase::Failed) => "users-run-password-failed",
        (RunKind::NewAccount, RunPhase::Failed) => "users-run-new-account-failed",
    };

    Some(i18n::text_with(
        ctx,
        id,
        &[("user", Arg::from(user.as_str()))],
    ))
}

pub fn list(ctx: &Context, names: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let separator = i18n::text(ctx, "users-list-separator");
    let mut text = String::new();
    for (index, name) in names.into_iter().enumerate() {
        if index > 0 {
            text.push_str(&separator);
        }

        text.push_str(name.as_ref());
    }

    text
}
