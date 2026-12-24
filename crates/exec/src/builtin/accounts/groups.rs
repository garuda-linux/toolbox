//! Whether the group or the membership a removal finds may go.

use std::path::Path;
use std::{fs, io};

use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::{FIRST_USER_ID, GROUP, PASSWD};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{
    GroupMark, GroupName, LAST_USER_ID, PEOPLE, StepId, UserName, group_entries, passwd_entries,
};

use crate::apply::EventSink;
use crate::report::{failure, note};

/// `None` without an entry, or for one whose id is no number.
///
/// # Errors
///
/// When the file cannot be read.
pub(super) fn group_id(root: &Path, group: &GroupName) -> io::Result<Option<u32>> {
    let groups = lossy(fs::read(root.join(GROUP))?);

    Ok(group_entries(&groups)
        .find(|entry| entry.name == group.as_str())
        .map(|entry| entry.gid))
}

pub(super) fn require_member(
    root: &Path,
    step: StepId,
    user: &UserName,
    group: &GroupName,
    sink: &mut dyn EventSink,
) -> Outcome {
    match is_member(root, user, group) {
        Ok(true) => note(
            step,
            sink,
            format!("{user} is in {group}"),
            Outcome::Succeeded,
        ),
        Ok(false) => note(
            step,
            sink,
            format!("{user} is not in {group} anymore"),
            Outcome::Skipped,
        ),
        Err(error) => failure(step, sink, format!("cannot read the accounts: {error}")),
    }
}

/// A primary group does not list its user and counts, so gpasswd is the
/// one to refuse it.
fn is_member(root: &Path, user: &UserName, group: &GroupName) -> io::Result<bool> {
    let groups = lossy(fs::read(root.join(GROUP))?);
    let Some(entry) = group_entries(&groups).find(|entry| entry.name == group.as_str()) else {
        return Ok(false);
    };

    let accounts = lossy(fs::read(root.join(PASSWD))?);
    let is_primary = passwd_entries(&accounts)
        .any(|account| account.name == user.as_str() && account.gid == entry.gid);

    Ok(is_primary || entry.members().any(|name| name == user.as_str()))
}

pub(super) fn require_user_group(
    root: &Path,
    step: StepId,
    (group, mark): (&GroupName, GroupMark),
    sink: &mut dyn EventSink,
) -> Outcome {
    match group_id(root, group) {
        Ok(Some(id)) if !PEOPLE.contains(&id) => failure(
            step,
            sink,
            format!(
                "{group} has the group id {id}, outside {FIRST_USER_ID} to {LAST_USER_ID}, so it stays"
            ),
        ),
        Ok(Some(id)) if mark.gid.is_some_and(|then| then != id) => failure(
            step,
            sink,
            format!(
                "{group} has another group id, {id}, than when you asked for its removal, so it stays"
            ),
        ),
        Ok(Some(id)) => note(
            step,
            sink,
            format!("{group} has the group id {id}"),
            Outcome::Succeeded,
        ),
        Ok(None) => note(
            step,
            sink,
            format!("the group {group} was removed already"),
            Outcome::Skipped,
        ),
        Err(error) => failure(step, sink, format!("cannot read /{GROUP}: {error}")),
    }
}
