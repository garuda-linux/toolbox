use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use toolbox_plan::{
    ConfigReload, EntryId, KernelModule, MergeCopy, PackageName, ShellPath, Toggle, UnitName,
    UserConfigEdit, UserName,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaskedUnits(pub BTreeSet<UnitName>);

/// The copies pacman left beside configuration files, as `pacdiff -o`
/// lists them. A copy the toolbox may not open is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeCopies(pub BTreeSet<MergeCopy>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaskedUserUnits(pub BTreeSet<UnitName>);

/// The modules the app's own modprobe file blacklists, each in its `_`
/// spelling.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnBlacklist(pub BTreeSet<KernelModule>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnabledUnits(pub BTreeSet<UnitName>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnabledUserUnits(pub BTreeSet<UnitName>);

/// Every unit systemd lists a file for, a template under its own name.
/// Empty when systemd listed none, which tells nothing about a unit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListedUnits(pub BTreeSet<UnitName>);

/// [`ListedUnits`] of the user's own service manager.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListedUserUnits(pub BTreeSet<UnitName>);

/// The units of one service manager that keep a mask from being set or lifted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaskLimits {
    /// Masked in `/run`, where no unmask of the app reaches.
    pub at_runtime: BTreeSet<UnitName>,
    /// Their own file lies where systemd puts the mask's link.
    pub own_files: BTreeSet<UnitName>,
    /// Other names of units that are listed under their own.
    pub aliases: BTreeSet<UnitName>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemMaskLimits(pub MaskLimits);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserMaskLimits(pub MaskLimits);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledPackages(pub BTreeSet<PackageName>);

/// Every package the configured sync databases offer, as last synced.
/// Catalog pages hide what can be neither installed nor removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncPackages(pub BTreeSet<PackageName>);

/// The configured repositories whose sync database is missing or broken,
/// while another one was read. [`SyncPackages`] lacks their packages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnreadRepositories(pub Vec<String>);

impl UnreadRepositories {
    /// Their names in one line, `None` when every repository was read.
    pub fn named(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| self.0.join(", "))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrentShells(pub BTreeMap<UserName, ShellPath>);

/// The shells `/etc/shells` lists, in its order. The helper refuses any
/// other, so the page offers only these.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AvailableShells(pub Vec<ShellPath>);

/// An edit of a file in the user's home that a catalog entry offers, with what
/// must read the file again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedConfig {
    pub entry: EntryId,
    pub edit: UserConfigEdit,
    pub restart: BTreeSet<UnitName>,
    pub reload: Option<ConfigReload>,
}

/// Every edit the toggle catalogs offer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfferedConfigs {
    pub configs: Arc<[OfferedConfig]>,
    /// A catalog did not load, so its edits are missing here.
    pub lacks_catalog: bool,
}

/// Whether each probed edit is on. An edit whose file could not be read
/// is missing, so its change stays queued.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserConfigStates(pub BTreeMap<UserConfigEdit, Toggle>);

impl OfferedConfigs {
    pub fn edits(&self) -> Vec<UserConfigEdit> {
        self.configs
            .iter()
            .map(|config| config.edit.clone())
            .collect()
    }
}

impl crate::Part for CurrentShells {}

impl crate::Part for EnabledUnits {}

impl crate::Part for EnabledUserUnits {}

impl crate::Part for ListedUnits {}

impl crate::Part for ListedUserUnits {}

impl crate::Part for InstalledPackages {}

impl crate::Part for OwnBlacklist {}

impl crate::Part for AvailableShells {}

impl crate::Part for MaskedUnits {}

impl crate::Part for SystemMaskLimits {}

impl crate::Part for UserMaskLimits {}

impl crate::Part for MergeCopies {}

impl crate::Part for MaskedUserUnits {}

impl crate::Part for SyncPackages {}

impl crate::Part for UnreadRepositories {}

impl crate::Part for OfferedConfigs {}

impl crate::Part for UserConfigStates {}
