//! `users lock` and `unlock`, which read the lock flags first.

use std::borrow::Cow;

use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::UserArgs;
use toolbox_core::ChangeSet;
use toolbox_core::domains::AccountLocks;
use toolbox_core::features::users::{Refusal, set_locked};
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;

use super::refused::known_user;
use crate::act::run_change;
use crate::change::Refused;
use crate::notes::{Queued, fresh};
use crate::out::Out;
use crate::queue::Queueable;

pub(super) fn lock_now(
    args: &UserArgs,
    locked: Toggle,
    snapshot: &Snapshot,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let read = || crate::root::locks(out.settings());
    let queued = with_lock_flags(args, locked, snapshot, &ChangeSet::default(), read)
        .and_then(|snapshot| lock(args, locked, &snapshot));

    let change = Queueable::Lock(args, locked);
    run_change(&change, queued, (snapshot, args.confirm), runtime, out)
}

/// # Errors
///
/// [`Refused`] for an unknown user or what the page refuses.
pub fn lock(args: &UserArgs, locked: Toggle, snapshot: &Snapshot) -> Result<Queued, Refused> {
    fresh(
        || format!("{} is as asked already", args.user),
        |changes| lock_onto(args, locked, snapshot, changes),
    )
}

/// `snapshot` with the lock flags of `read`, which say whether a lock or
/// an unlock changes anything and which a lock of an admin waits for. A
/// change that is queued already needs none. `queue apply` reads them the
/// same way.
///
/// # Errors
///
/// What [`lock`] refuses whatever the flags are, before `read` may ask for a
/// password.
pub fn with_lock_flags<'a>(
    args: &UserArgs,
    locked: Toggle,
    snapshot: &'a Snapshot,
    changes: &ChangeSet,
    read: impl FnOnce() -> Option<AccountLockFlags>,
) -> Result<Cow<'a, Snapshot>, Refused> {
    let queued = changes.wish::<AccountLocks>(&args.user) == Some(&locked);

    if queued || snapshot.part::<AccountLockFlags>().is_some() {
        return Ok(Cow::Borrowed(snapshot));
    }

    match set_locked(&args.user, locked, None, &mut changes.clone(), snapshot) {
        Ok(()) | Err(Refusal::LockStateUnknown) => {}
        Err(refusal) => return Err(known_user(refusal, &args.user, snapshot)),
    }

    let Some(flags) = read() else {
        return Ok(Cow::Borrowed(snapshot));
    };

    let mut joined = snapshot.clone();
    joined.insert(flags);
    Ok(Cow::Owned(joined))
}

/// # Errors
///
/// As [`lock`].
pub fn lock_onto(
    args: &UserArgs,
    locked: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let user = &args.user;
    let known = snapshot
        .part::<AccountLockFlags>()
        .and_then(|flags| flags.is_locked(user));

    let queued = changes.wish::<AccountLocks>(user).copied();

    // `set_locked` takes a second click back, a repeated command is none.
    if queued == Some(locked) {
        return Ok(());
    }

    set_locked(user, locked, known, changes, snapshot)
        .map_err(|refusal| known_user(refusal, user, snapshot))?;

    if queued.is_none() && known == Some(locked) {
        let state = if locked.is_on() {
            "locked already"
        } else {
            "not locked"
        };

        return Err(Refused::nothing(format_args!("{user} is {state}")));
    }

    Ok(())
}
