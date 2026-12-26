//! The Drivers tab: the kernel's network modules, which of them are
//! loaded and which a modprobe file blacklists.

use core::iter;
use std::collections::BTreeMap;

use toolbox_plan::{DriverKind, KernelModule, Plan, RootAction, Toggle};
use toolbox_state::network::drivers::{Category, ModuleFacts};
use toolbox_state::probes::Probe;
use toolbox_state::settings::CurrentWifiBackend;
use toolbox_text::OutsideText;

use crate::domains::ModuleBlacklist;
use crate::features::missing::{Wait, part_or_why, reject_all};
use crate::features::search::{Needle, Searchable, filter as found};
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Snapshot};

/// A loaded module that is also blacklisted counts as loaded: the blacklist
/// only keeps the kernel from loading it by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriverState {
    Loaded,
    Blacklisted,
    Available,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverRow {
    pub name: KernelModule,
    pub category: Category,
    pub state: DriverState,
    pub own: bool,
    /// Other files that blacklist it. The app shows them and leaves them
    /// alone.
    pub other_files: Vec<OutsideText>,
    pub queued: Option<Toggle>,
}

/// The ⋮ menu's item for the app's blacklist file: its text id and the
/// wish a click queues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlacklistAction {
    pub text_id: &'static str,
    pub wish: Toggle,
}

/// The line under a driver's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverDetail<'row> {
    Queued(Toggle),
    OtherFiles(&'row [OutsideText]),
}

impl DriverRow {
    pub fn loaded(&self) -> bool {
        self.state == DriverState::Loaded
    }

    /// `None` for a driver only another file blacklists: the app shows that
    /// file and leaves it alone.
    pub fn blacklist_action(&self) -> Option<BlacklistAction> {
        if !self.own && !self.other_files.is_empty() {
            return None;
        }

        let text_id = match self.queued {
            Some(_) => "network-driver-unqueue",
            None if self.own => "network-driver-allow",
            None => "network-driver-blacklist",
        };

        let wanted = self.queued.map_or(self.own, Toggle::is_on);

        Some(BlacklistAction {
            text_id,
            wish: Toggle::from_on(!wanted),
        })
    }

    /// The queued change wins over the other files that blacklist it.
    pub const fn detail(&self) -> Option<DriverDetail<'_>> {
        if let Some(toggle) = self.queued {
            return Some(DriverDetail::Queued(toggle));
        }

        if self.other_files.is_empty() {
            None
        } else {
            Some(DriverDetail::OtherFiles(self.other_files.as_slice()))
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriverFilter {
    pub search: String,
    pub state: Option<DriverState>,
    pub category: Option<Category>,
}

/// Why a blacklist click was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    /// Another modprobe file blacklists the module. The app changes only
    /// its own file.
    OtherFile,
    /// The list has no row for the module.
    NotListed,
    /// The drivers were not read yet, or could not be.
    Unavailable,
    /// A load, a start or a test that runs at once did not start, as
    /// another plan runs. Only the window says it.
    Busy,
    /// The rule a package queue meets, for the pciutils the hardware list
    /// needs and the hotspot tool. Its text is the packages' text.
    Package(crate::features::packages::queue::Refusal),
}

/// Why a load or an unload was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::EnumIter)]
pub enum SwitchRefusal {
    /// A load and an unload stop and start NetworkManager around the
    /// module, so they need it installed.
    NoNetworkManager,
    /// The list shows network drivers only.
    NotListed,
    AlreadyLoaded,
    NotLoaded,
}

impl Searchable for DriverRow {
    fn texts(&self) -> impl Iterator<Item = &str> {
        iter::once(self.name.as_str())
    }
}

/// Every network module, plus whatever the app's own file blacklists (so
/// it can be taken off again). Loaded ones first, then blacklisted ones,
/// each group by name.
pub fn driver_rows(facts: &ModuleFacts, changes: &ChangeSet) -> Vec<DriverRow> {
    let mut categories: BTreeMap<&KernelModule, Category> = facts
        .blacklists
        .iter()
        .filter(|entry| entry.own)
        .map(|entry| (&entry.module, Category::Other))
        .collect();

    categories.extend(
        facts
            .modules
            .iter()
            .map(|module| (&module.name, module.category)),
    );

    let mut rows: Vec<DriverRow> = categories
        .into_iter()
        .map(|(name, category)| {
            let listed = |own: bool| {
                facts
                    .blacklists
                    .iter()
                    .filter(move |entry| entry.own == own && entry.module == *name)
            };

            let own = listed(true).next().is_some();
            let other_files: Vec<OutsideText> =
                listed(false).map(|entry| entry.file.clone()).collect();

            DriverRow {
                name: name.clone(),
                category,
                state: if facts.loaded.contains(name) {
                    DriverState::Loaded
                } else if own || !other_files.is_empty() {
                    DriverState::Blacklisted
                } else {
                    DriverState::Available
                },
                own,
                other_files,
                queued: changes.wish::<ModuleBlacklist>(name).copied(),
            }
        })
        .collect();

    rows.sort_by(|left, right| (left.state, &left.name).cmp(&(right.state, &right.name)));
    rows
}

/// The rows `filter` lets through, in their order.
pub fn visible<'rows>(rows: &'rows [DriverRow], filter: &DriverFilter) -> Vec<&'rows DriverRow> {
    // Module names are kept in their `_` spelling, which a search with
    // a `-` would miss.
    let needle = Needle::new(&filter.search.replace('-', "_"));

    found(rows, &needle)
        .filter(|row| filter.state.is_none_or(|state| row.state == state))
        .filter(|row| {
            filter
                .category
                .is_none_or(|category| row.category == category)
        })
        .collect()
}

/// Queues `module` for the app's blacklist file (`on`) or for leaving it,
/// or takes a queued change back.
///
/// # Errors
///
/// [`Refusal::OtherFile`] when only another file blacklists the module:
/// adding it again changes nothing, and taking it off is not the app's to
/// do. [`Refusal::NotListed`] for a module the list lacks.
pub fn set_blacklisted(
    module: &KernelModule,
    wish: Toggle,
    facts: &ModuleFacts,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    if !is_listed(module, facts) {
        return Err(Refusal::NotListed);
    }

    if only_another_file(module, facts) {
        return Err(Refusal::OtherFile);
    }

    changes.want::<ModuleBlacklist>(module.clone(), wish, snapshot);
    Ok(())
}

/// [`set_blacklisted`] on the module facts the snapshot holds.
///
/// # Errors
///
/// [`Refusal::Unavailable`] while the snapshot lacks the module facts, else as
/// [`set_blacklisted`].
pub fn queue_blacklist(
    module: &KernelModule,
    wish: Toggle,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let facts = snapshot.part::<ModuleFacts>().ok_or(Refusal::Unavailable)?;

    set_blacklisted(module, wish, facts, changes, snapshot)
}

/// Drops every queued blacklist change the page would refuse: a module
/// only another modprobe file blacklists, and each without the module facts.
///
/// # Errors
///
/// [`Wait`] before the first probe.
pub fn recheck_blacklist(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<Vec<Rejected>, Wait> {
    let facts = snapshot.part::<ModuleFacts>();
    let facts = match part_or_why(snapshot, facts, &[Probe::ModuleBlacklist])? {
        Ok(facts) => facts,
        Err(why) => return Ok(reject_all::<ModuleBlacklist>(changes, &why)),
    };

    Ok(reject_refused::<ModuleBlacklist>(
        changes,
        |module, _, _| {
            only_another_file(module, facts).then(|| Why::of(Refusal::OtherFile, module.as_str()))
        },
    ))
}

/// Whether [`driver_rows`] has a row for `module`.
fn is_listed(module: &KernelModule, facts: &ModuleFacts) -> bool {
    facts.modules.iter().any(|found| found.name == *module)
        || facts
            .blacklists
            .iter()
            .any(|entry| entry.own && entry.module == *module)
}

fn only_another_file(module: &KernelModule, facts: &ModuleFacts) -> bool {
    let mut entries = facts
        .blacklists
        .iter()
        .filter(|entry| entry.module == *module)
        .peekable();

    entries.peek().is_some() && entries.all(|entry| !entry.own)
}

/// Whether a driver is loaded and unloaded here. Both stop and start
/// NetworkManager around the module. Its drop-in folder, which the read of
/// the Wi-Fi backend needs too, says that it is installed.
pub fn switches_drivers(snapshot: &Snapshot) -> bool {
    snapshot.part::<CurrentWifiBackend>().is_some()
}

/// Loads the module at once in the Console.
#[must_use = "a plan does nothing until it is run"]
pub fn plan_load(module: &KernelModule, driver: DriverKind) -> Plan {
    Plan::root(RootAction::LoadModule {
        module: module.clone(),
        driver,
    })
}

/// Whether `module` is a wireless driver by the place of its file. With
/// the modules unread it counts as one, as a load then brings up the
/// wireless stack too.
#[must_use = "the kind only picks the steps of a load"]
pub fn driver_kind(module: &KernelModule, facts: Option<&ModuleFacts>) -> DriverKind {
    let category = facts.map_or(Some(Category::Wireless), |facts| {
        facts
            .modules
            .iter()
            .find(|known| known.name == *module)
            .map(|known| known.category)
    });

    match category {
        Some(Category::Wireless) => DriverKind::Wireless,
        Some(Category::Ethernet | Category::Other) | None => DriverKind::Other,
    }
}

/// Unloads the module at once in the Console.
#[must_use = "a plan does nothing until it is run"]
pub fn plan_unload(module: &KernelModule) -> Plan {
    Plan::root(RootAction::UnloadModule {
        module: module.clone(),
    })
}

/// What the drivers list's button does for `module`: a load while it is
/// not loaded, an unload while it is.
///
/// # Errors
///
/// [`SwitchRefusal`] without NetworkManager, for a module the list lacks,
/// or one already in the wanted state.
pub fn plan_switch(
    module: &KernelModule,
    load: Toggle,
    facts: &ModuleFacts,
    snapshot: &Snapshot,
) -> Result<Plan, SwitchRefusal> {
    if !switches_drivers(snapshot) {
        return Err(SwitchRefusal::NoNetworkManager);
    }

    if !is_listed(module, facts) {
        return Err(SwitchRefusal::NotListed);
    }

    match (load, facts.loaded.contains(module)) {
        (Toggle::On, false) => Ok(plan_load(module, driver_kind(module, Some(facts)))),
        (Toggle::Off, true) => Ok(plan_unload(module)),
        (Toggle::On, true) => Err(SwitchRefusal::AlreadyLoaded),
        (Toggle::Off, false) => Err(SwitchRefusal::NotLoaded),
    }
}
