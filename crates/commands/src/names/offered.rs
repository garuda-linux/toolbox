//! The switches and apps the pages show here, without what no repository
//! offers or another desktop needs.

use toolbox_cli::args::TogglePage;
use toolbox_core::features::discover::Apps;
use toolbox_state::Snapshot;
use toolbox_system::{Libalpm, PackageSource as _, SyncSource as _};

use crate::lists::{self, ToggleRow};
use crate::switches;

pub fn switches(page: Option<TogglePage>) -> Vec<String> {
    ids(switches::rows(&crate::catalogs(), page, &packages()))
}

pub fn apps() -> Vec<String> {
    app_ids(&crate::catalogs().apps.apps, &packages())
}

pub fn app_ids(apps: &Apps, snapshot: &Snapshot) -> Vec<String> {
    ids(lists::apps(apps, None, snapshot))
}

fn ids(rows: Vec<ToggleRow>) -> Vec<String> {
    rows.into_iter().map(|row| row.id.to_string()).collect()
}

/// The packages the databases offer and have installed.
pub fn packages() -> Snapshot {
    let alpm = Libalpm::system();
    let mut snapshot = Snapshot::default();

    if let Ok(offered) = alpm.offered() {
        snapshot.insert(offered);
    }

    if let Ok(installed) = alpm.installed() {
        snapshot.insert(installed);
    }

    snapshot
}
