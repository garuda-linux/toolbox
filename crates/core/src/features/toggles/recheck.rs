//! The guard of queued config edits. The catalog is the only source of what
//! the app writes into the user's home, and a saved file can name anything.

use toolbox_catalog::ToggleEntry;
use toolbox_plan::UserConfigEdit;
use toolbox_state::parts::{OfferedConfig, OfferedConfigs};
use toolbox_state::probes::Probe;

use crate::domains::{UserConfigWish, UserConfigs};
use crate::features::missing::{Wait, part_or_why, reject_all};
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Snapshot};

/// What a click on `entry` may queue of its `edit`.
pub fn offered(entry: &ToggleEntry, edit: &UserConfigEdit) -> OfferedConfig {
    OfferedConfig {
        entry: entry.id().clone(),
        edit: edit.clone(),
        restart: entry.restart_user_units().iter().cloned().collect(),
        reload: entry.reload(),
    }
}

/// Drops every config edit that is not what the entry it names gives: its
/// file, its content, and what it restarts and reloads. A catalog that did not
/// load stays so until the app is repaired and started again, so nothing waits
/// for it. The reason names it.
///
/// # Errors
///
/// [`Wait`] before the first probe.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let offered = snapshot.part::<OfferedConfigs>();
    let offered = match part_or_why(snapshot, offered, &[Probe::UserConfigs])? {
        Ok(offered) => offered,
        Err(why) => return Ok(reject_all::<UserConfigs>(changes, &why)),
    };

    let text = if offered.lacks_catalog {
        "changes-why-settings-unread"
    } else {
        "changes-why-setting-gone"
    };

    Ok(reject_refused::<UserConfigs>(changes, |edit, wish, _| {
        let is_offered = offered
            .configs
            .iter()
            .any(|config| gives(config, edit, wish));

        (!is_offered).then(|| Why::text(text, wish.entry.as_str()))
    }))
}

fn gives(config: &OfferedConfig, edit: &UserConfigEdit, wish: &UserConfigWish) -> bool {
    config.edit == *edit && UserConfigWish::of(config, wish.toggle) == *wish
}
