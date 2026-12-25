//! Whether the account a removal finds is the one it was asked for, and
//! whether its home folder may go with it.

use std::path::{Path, PathBuf};
use std::{fs, io};

use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::PASSWD;
use toolbox_plan::{
    HomeDirectory, HomeFolder, PasswdEntry, UserId, UserName, UserRemoval, passwd_entries,
};
use toolbox_text::OutsideText;

use super::below;
use super::mounted::MountTable;

/// Why an account and its home folder are not removed.
#[derive(Debug, thiserror::Error)]
pub(super) enum KeptAccountError {
    #[error(
        "{user} has the user id {now} and had {then} when you asked for its removal. \
         This is another account, so it stays"
    )]
    Id {
        user: UserName,
        now: u32,
        then: UserId,
    },
    #[error(
        "the home folder of {user} changed to {now} since you asked for its removal, \
         so {user} and the folder stay"
    )]
    Home { user: UserName, now: OutsideText },
    #[error(
        "only a home folder below /home or /srv is deleted, and {user} has \"{now}\". \
         Queue the removal again and keep the folder"
    )]
    NotDeletable { user: UserName, now: OutsideText },
    #[error(
        "{other} has its home folder in {now}, so {user} and the folder stay. \
         Queue the removal again and keep the folder"
    )]
    HoldsAnother {
        user: UserName,
        now: OutsideText,
        other: OutsideText,
    },
    #[error(
        "{point} is mounted inside {now} and its files would be deleted too, \
         so {user} and the folder stay. Unmount it, or queue the removal again and keep the folder"
    )]
    HoldsMount {
        user: UserName,
        now: OutsideText,
        point: OutsideText,
    },
    #[error(
        "{now} is itself a mount and its files would be deleted too, \
         so {user} and the folder stay. Unmount it, or queue the removal again and keep the folder"
    )]
    Mounted { user: UserName, now: OutsideText },
    #[error(
        "{now} cannot be looked at ({error}), so what it holds is unknown. \
         {user} and the folder stay. Queue the removal again and keep the folder"
    )]
    HomeUnknown {
        user: UserName,
        now: OutsideText,
        error: io::Error,
    },
    #[error(
        "the mount table cannot be read ({error}), so other files may be mounted in \
         {now}. {user} and the folder stay. Queue the removal again and keep the folder"
    )]
    MountsUnknown {
        user: UserName,
        now: OutsideText,
        error: io::Error,
    },
}

/// What a removal finds.
pub(super) enum Found {
    /// The marked account, or any of the name for a removal without a mark.
    /// A folder to delete is a [`HomeDirectory`].
    Removable,
    Kept(KeptAccountError),
    Gone,
}

/// # Errors
///
/// When `/etc/passwd` cannot be read.
pub(super) fn find(root: &Path, user: &UserName, removal: &UserRemoval) -> io::Result<Found> {
    let passwd = lossy(fs::read(root.join(PASSWD))?);

    let Some(entry) = passwd_entries(&passwd).find(|entry| entry.name == user.as_str()) else {
        return Ok(Found::Gone);
    };

    let mark = removal.account.as_ref();
    if let Some(mark) = mark
        && entry.uid != mark.uid.get()
    {
        return Ok(Found::Kept(KeptAccountError::Id {
            user: user.clone(),
            now: entry.uid,
            then: mark.uid,
        }));
    }

    if removal.home == HomeFolder::Keep {
        return Ok(Found::Removable);
    }

    let now = toolbox_text::plain(entry.home);

    let Ok(home) = HomeDirectory::new(entry.home) else {
        return Ok(Found::Kept(KeptAccountError::NotDeletable {
            user: user.clone(),
            now,
        }));
    };

    if mark.is_some_and(|mark| mark.home.as_ref() != Some(&home)) {
        return Ok(Found::Kept(KeptAccountError::Home {
            user: user.clone(),
            now,
        }));
    }

    Ok(
        require_unshared(root, user, &home, &passwd)
            .map_or_else(Found::Kept, |()| Found::Removable),
    )
}

/// Fails when a deletion of `home` would take the files of another account
/// or of something mounted inside.
fn require_unshared(
    root: &Path,
    user: &UserName,
    home: &HomeDirectory,
    passwd: &str,
) -> Result<(), KeptAccountError> {
    let now = || toolbox_text::plain(home.as_str());
    let others = || passwd_entries(passwd).filter(|other| other.name != user.as_str());

    let holds = |other: &PasswdEntry<'_>| KeptAccountError::HoldsAnother {
        user: user.clone(),
        now: now(),
        other: toolbox_text::plain(other.name),
    };

    // userdel would remove the account first and then keep the folder.
    if let Some(other) = others().find(|other| Path::new(other.home).starts_with(home.as_str())) {
        return Err(holds(&other));
    }

    let folder = match fs::canonicalize(below(root, home.as_str())) {
        Ok(folder) => folder,
        // Nothing is deleted where no folder is.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(KeptAccountError::HomeUnknown {
                user: user.clone(),
                now: now(),
                error,
            });
        }
    };

    // The lookup sets off automounts, so the table is read after it.
    let homes: Vec<_> = others()
        .filter_map(|other| Some((other, nearest(&below(root, other.home))?)))
        .collect();

    let table = MountTable::read(root).map_err(|error| KeptAccountError::MountsUnknown {
        user: user.clone(),
        now: now(),
        error,
    })?;

    let deleted = table.place(&folder);

    if let Some((other, _)) = homes
        .iter()
        .find(|(_, real)| real.starts_with(&folder) || table.place(real).lies_in(&deleted))
    {
        return Err(holds(other));
    }

    // userdel deletes what is mounted there before it fails on the mount
    // point (`remove_tree` of shadow 4.20).
    if table.is_point(&folder) {
        return Err(KeptAccountError::Mounted {
            user: user.clone(),
            now: now(),
        });
    }

    table.point_inside(&folder).map_or(Ok(()), |point| {
        Err(KeptAccountError::HoldsMount {
            user: user.clone(),
            now: now(),
            point: toolbox_text::plain(&point.to_string_lossy()),
        })
    })
}

/// `path`, or the part of it that is there, once its links are followed.
fn nearest(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        // toolbox-lint: allow(lost-read-error) The folder above stands for a part that cannot be resolved, for whatever reason.
        .find_map(|part| fs::canonicalize(part).ok())
}
