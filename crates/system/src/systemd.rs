//! The unit lists of systemd's manager (`org.freedesktop.systemd1`), for the
//! Services page: [`Systemd`] reads them over the bus a scope shares and
//! `unit_infos` turns the rows into the page's units.

mod lister;
mod signals;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

pub use lister::{Systemd, UnitList, UnitLister, ping};
pub use signals::{OnSignal, RELISTING, SystemUnitSignals, UnitSignals};
use toolbox_plan::UnitName;
use toolbox_state::services::{ActiveState, FileState, Reload, UnitInfo};
use toolbox_text::OutsideText;
use zbus::OwnedObjectPath;

const SYSTEMD_DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";

/// Services and sockets, the units a user starts and stops.
const LISTED_TYPES: [&str; 2] = [".service", ".socket"];

/// systemd's "loaded" state for a unit only referenced, without a file.
const NOT_FOUND: &str = "not-found";

/// A file that only names another unit, which is listed under its own name.
const ALIAS: &str = "alias";

/// The sub state systemd reports for a unit that is not loaded.
const DEAD: &str = "dead";

/// systemd's active state of a running unit.
const ACTIVE: &str = "active";

/// `(name, description, load_state, active_state, sub_state, following,
/// unit_path, job_id, job_type, job_path)`.
pub(crate) type ListUnitsRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

/// `(path, state)`.
pub(crate) type UnitFileRow = (String, String);

/// The unit file systemd reads for a name.
struct UnitFile {
    path: String,
    state: String,
}

#[zbus::proxy(
    interface = "org.freedesktop.systemd1.Manager",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1"
)]
trait Manager {
    /// Loaded units.
    fn list_units(&self) -> zbus::Result<Vec<ListUnitsRow>>;

    /// Every installed unit file with its state.
    fn list_unit_files(&self) -> zbus::Result<Vec<UnitFileRow>>;

    /// The manager sends its signals only to subscribed clients.
    fn subscribe(&self) -> zbus::Result<()>;
}

/// The page's rows: services and sockets that can be acted on, loaded ones
/// with their states, others from their files only, described by
/// `describe` from the path of their file. Sorted by name.
pub(crate) fn unit_infos(
    units: Vec<ListUnitsRow>,
    files: Vec<UnitFileRow>,
    describe: impl Fn(&str) -> Option<OutsideText>,
) -> Vec<UnitInfo> {
    let file_states = file_states(files);
    let mut infos: BTreeMap<UnitName, UnitInfo> = BTreeMap::new();

    for (name, description, load, active, sub, _following, _path, _job, _job_type, _job_path) in
        units
    {
        let Some(name) = listed(&name).filter(|_| load != NOT_FOUND) else {
            continue;
        };

        if let Entry::Vacant(entry) = infos.entry(name.clone()) {
            entry.insert(UnitInfo {
                file_state: file_states
                    .get(name.as_str())
                    .map_or(FileState::Unknown, |file| FileState::parse(&file.state)),
                name,
                description: toolbox_text::plain(&description),
                active: ActiveState::parse(&active),
                sub_state: sub,
                reload: Reload::Unknown,
            });
        }
    }

    for (file_name, file) in &file_states {
        let Some(name) = listed(file_name).filter(|_| file.state != ALIAS) else {
            continue;
        };

        infos.entry(name.clone()).or_insert_with(|| UnitInfo {
            name,
            description: describe(&file.path).unwrap_or_else(|| toolbox_text::plain("")),
            active: ActiveState::Inactive,
            sub_state: DEAD.to_owned(),
            file_state: FileState::parse(&file.state),
            reload: Reload::Unknown,
        });
    }

    infos.into_values().collect()
}

/// File by file name, the path of highest precedence. Equal ranks keep
/// the first answer.
fn file_states(files: Vec<UnitFileRow>) -> BTreeMap<String, UnitFile> {
    let mut states: BTreeMap<String, (u8, UnitFile)> = BTreeMap::new();

    for (path, state) in files {
        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
        let rank = precedence(&path);
        let file = UnitFile { path, state };

        match states.entry(name) {
            Entry::Vacant(entry) => {
                entry.insert((rank, file));
            }
            Entry::Occupied(mut entry) => {
                if rank < entry.get().0 {
                    entry.insert((rank, file));
                }
            }
        }
    }

    states
        .into_iter()
        .map(|(name, (_, file))| (name, file))
        .collect()
}

/// systemd reads unit files from /etc before /run before /usr. Lower
/// wins.
fn precedence(path: &str) -> u8 {
    if path.starts_with("/etc/") {
        0
    } else if path.starts_with("/run/") {
        1
    } else if path.starts_with("/usr/") {
        2
    } else {
        3
    }
}

/// The unit, when the page lists it: a valid name of a listed type and
/// not a template, which cannot start without an instance.
fn listed(name: &str) -> Option<UnitName> {
    let stem = LISTED_TYPES
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))?;

    if stem.ends_with('@') {
        return None;
    }

    UnitName::new(name)
        .map_err(|error| tracing::debug!("skipped: {error}"))
        .ok()
}

/// The running units the page lists, with their object paths: only a
/// running unit reloads, so only their `CanReload` matters.
pub(crate) fn reload_asked(units: &[ListUnitsRow]) -> Vec<(UnitName, OwnedObjectPath)> {
    units
        .iter()
        .filter(|row| row.2 != NOT_FOUND && row.3 == ACTIVE)
        .filter_map(|row| Some((listed(&row.0)?, row.6.clone())))
        .collect()
}

/// Each answer of `reloads` on its unit. The others stay unknown.
pub(crate) fn with_reloads(infos: &mut [UnitInfo], reloads: &BTreeMap<UnitName, Reload>) {
    for info in infos {
        if let Some(reload) = reloads.get(&info.name) {
            info.reload = *reload;
        }
    }
}
