//! The unit lists of systemd's manager (`org.freedesktop.systemd1`), for the
//! Services page: [`Systemd`] reads them over the bus a scope shares and
//! `unit_infos` turns the rows into the page's units.

mod lister;
mod signals;
#[cfg(test)]
mod tests;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub use lister::{Systemd, UnitList, UnitLister, ping};
pub use signals::{OnSignal, RELISTING, SystemUnitSignals, UnitSignals};
use toolbox_plan::UnitName;
use toolbox_state::packages::template_of;
use toolbox_state::services::{
    ActiveState, FileState, Reload, USER_UNIT_FOLDER, UnitInfo, unit_description,
};
use toolbox_text::OutsideText;
use zbus::OwnedObjectPath;

const SYSTEMD_DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";

/// Services, sockets and timers, the units a user starts and stops.
const LISTED_TYPES: [&str; 3] = [".service", ".socket", ".timer"];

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

    /// The path of a loaded unit.
    fn get_unit(&self, name: &str) -> zbus::Result<OwnedObjectPath>;

    /// Every installed unit file with its state.
    fn list_unit_files(&self) -> zbus::Result<Vec<UnitFileRow>>;

    /// The manager sends its signals only to subscribed clients.
    fn subscribe(&self) -> zbus::Result<()>;
}

/// The page's rows: loaded units with their states, others from their files
/// only, described by `describe` from the path of their file. Sorted by name.
/// A template is among them, as an instance systemd has not loaded is known
/// only by it. Whoever shows the units leaves templates out.
///
/// `started` are the enabled instances. The files name none.
pub(crate) fn unit_infos(
    units: Vec<ListUnitsRow>,
    files: Vec<UnitFileRow>,
    started: &BTreeSet<UnitName>,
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
            let file = file_states.get(name.as_str());

            entry.insert(UnitInfo {
                file_state: file.map_or_else(
                    || instance_state(&name, started, &file_states),
                    |file| FileState::parse(&file.state),
                ),
                file: file.map(|file| PathBuf::from(&file.path)),
                name,
                description: unit_description(&description),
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
            file: Some(PathBuf::from(&file.path)),
            ..unloaded(name, FileState::parse(&file.state), describe(&file.path))
        });
    }

    for name in started {
        let template = template_of(name).and_then(|name| file_states.get(name.as_str()));
        let (Some(name), Some(template)) = (listed(name.as_str()), template) else {
            continue;
        };

        infos.entry(name.clone()).or_insert_with(|| {
            let state = instance_state(&name, started, &file_states);
            unloaded(name, state, describe(&template.path))
        });
    }

    infos.into_values().collect()
}

fn unloaded(name: UnitName, file_state: FileState, description: Option<OutsideText>) -> UnitInfo {
    UnitInfo {
        name,
        description: description.unwrap_or_else(|| toolbox_text::plain("")),
        active: ActiveState::Inactive,
        sub_state: DEAD.to_owned(),
        file_state,
        reload: Reload::Unknown,
        file: None,
    }
}

/// The state of a unit without a file of its own, as `systemctl is-enabled`
/// tells it for an instance: an enabled template says nothing about it.
fn instance_state(
    unit: &UnitName,
    started: &BTreeSet<UnitName>,
    files: &BTreeMap<String, UnitFile>,
) -> FileState {
    let Some(template) = template_of(unit).and_then(|name| files.get(name.as_str())) else {
        return FileState::Unknown;
    };

    let state = FileState::parse(&template.state);

    if !state.mask().is_on() && started.contains(unit) {
        FileState::Enabled
    } else if state == FileState::Enabled {
        FileState::Disabled
    } else {
        state
    }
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

/// systemd reads unit files from /etc and the user's own folder before
/// /run before /usr. Lower wins.
fn precedence(path: &str) -> u8 {
    let own = Path::new(path)
        .parent()
        .is_some_and(|folder| folder.ends_with(USER_UNIT_FOLDER));

    if own || path.starts_with("/etc/") {
        0
    } else if path.starts_with("/run/") {
        1
    } else if path.starts_with("/usr/") {
        2
    } else {
        3
    }
}

fn is_listed_type(unit: &str) -> bool {
    LISTED_TYPES.iter().any(|suffix| unit.ends_with(suffix))
}

/// The unit, when the list has it: a valid name of a listed type.
fn listed(name: &str) -> Option<UnitName> {
    if !is_listed_type(name) {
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
