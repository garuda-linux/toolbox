//! Where accounts live: the home folder and user id a new account asks
//! for, and a new home folder for an existing one.

use std::path::Path;

use toolbox_plan::{AccountKind, HomeChange, HomeDirectory, HomeFiles, UserId, UserName};
use toolbox_state::accounts::{Accounts, User};

use super::guards::{in_user_range, is_current};
use super::{Refusal, accounts, editable};
use crate::domains::HomeFolders;
use crate::{ChangeSet, Snapshot};

/// Whether a new account of the given kind may ask for `uid`.
///
/// # Errors
///
/// [`Refusal::UidOutOfRange`], [`Refusal::UidInUse`] or
/// [`Refusal::Unavailable`].
pub fn check_uid(
    uid: Option<UserId>,
    kind: AccountKind,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;
    let Some(uid) = uid else {
        return Ok(());
    };

    if uid.is_system() != (kind == AccountKind::Service) {
        return Err(Refusal::UidOutOfRange);
    }

    if accounts.users.iter().any(|user| user.uid == uid.get()) {
        return Err(Refusal::UidInUse);
    }

    Ok(())
}

/// Whether the home folder of `user` may move at all, before a path is
/// typed, so the Edit dialog can say so on the field.
///
/// # Errors
///
/// [`Refusal`] for root, an account outside the user ids of people, an
/// unknown user and the app's own user (usermod refuses an account that
/// runs programs).
pub fn home_movable(user: &UserName, snapshot: &Snapshot) -> Result<(), Refusal> {
    in_user_range(editable(user, accounts(snapshot)?)?)?;

    if is_current(user, snapshot) {
        return Err(Refusal::CurrentUserHome);
    }

    Ok(())
}

/// Whether `change` may be queued for `user`.
///
/// # Errors
///
/// As [`home_movable`], and [`Refusal`] for the home folder of another
/// account, or files that would move into it or to a folder above it, or
/// into or around their own.
pub(crate) fn check_home(
    user: &UserName,
    change: &HomeChange,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    home_movable(user, snapshot)?;

    let accounts = accounts(snapshot)?;
    home_refusal(&change.home, change.files, Some(user), accounts, changes).map_or(Ok(()), Err)
}

/// Why `home` cannot belong to `owner`, or to a new account without one.
/// A home queued in `changes` for another account counts as taken too.
/// The helper makes a folder, or moves files, only where no folder on the
/// way belongs to another user. It moves files only to a folder that does
/// not exist yet, so to none with a home in it. Nor do they move into the
/// home they lie in, as usermod writes the new path before it moves.
pub(super) fn home_refusal(
    home: &HomeDirectory,
    files: HomeFiles,
    owner: Option<&UserName>,
    accounts: &Accounts,
    changes: &ChangeSet,
) -> Option<Refusal> {
    let others = || {
        accounts
            .users
            .iter()
            .filter(|user| Some(&user.name) != owner)
    };

    let queued = || {
        changes
            .queued_iter::<HomeFolders>()
            .filter(|(user, _)| Some(*user) != owner)
            .map(|(_, change)| change)
    };

    let new = Path::new(home.as_str());
    let holds = |other: &Path| new.starts_with(other);
    let inside = |user: &User| user.is_regular() && lives_in(user).is_some_and(holds);

    let held = |other: &Path| other.starts_with(new);
    let around = |user: &User| lives_in(user).is_some_and(held);
    let moves_in =
        |other: &HomeChange| other.files == HomeFiles::Move && held(Path::new(other.home.as_str()));

    let overlaps =
        |user: &User| lives_in(user).is_some_and(|now| now != new && (holds(now) || held(now)));

    let moves = files == HomeFiles::Move;

    if others().any(|user| lives_in(user) == Some(new)) || queued().any(|other| other.home == *home)
    {
        Some(Refusal::HomeTaken)
    } else if moves
        && (others().any(inside) || queued().any(|other| holds(Path::new(other.home.as_str()))))
    {
        Some(Refusal::HomeInsideAnother)
    } else if moves && owner.is_some() && (others().any(around) || queued().any(moves_in)) {
        Some(Refusal::HomeAroundAnother)
    } else if moves
        && owner
            .and_then(|name| accounts.user(name))
            .is_some_and(overlaps)
    {
        Some(Refusal::HomeOverlapsOwn)
    } else {
        None
    }
}

/// The home folder of `user` by its parts, as `/etc/passwd` may list one
/// with a trailing slash, which is no [`HomeDirectory`].
pub(super) fn lives_in(user: &User) -> Option<&Path> {
    Some(user.home_text())
        .filter(|home| !home.is_empty())
        .map(Path::new)
}
