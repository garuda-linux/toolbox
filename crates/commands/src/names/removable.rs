//! The names a command that takes something away offers: only what is
//! there to take.

use toolbox_core::ChangeSet;
use toolbox_core::features::discover::Apps;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_system::{Libalpm, PackageSource as _};

use crate::lists;

/// The apps of `apps` that `snapshot`'s packages have installed.
pub fn installed_app_ids(apps: &Apps, snapshot: &Snapshot) -> Vec<String> {
    lists::apps(apps, None, snapshot)
        .into_iter()
        .filter(|row| row.state == Some(Toggle::On))
        .map(|row| row.id.to_string())
        .collect()
}

/// The enabled locales as the locales commands take them, `de_DE.UTF-8`.
pub fn enabled_locale_names(snapshot: &Snapshot) -> Vec<String> {
    toolbox_core::features::locales::all_rows(snapshot, &ChangeSet::default())
        .into_iter()
        .filter(|row| row.enabled)
        .map(|row| row.entry.locale.to_string())
        .collect()
}

pub fn installed_apps() -> Vec<String> {
    installed_app_ids(
        &crate::catalogs().apps.apps,
        &super::with(Libalpm::system().installed()),
    )
}
