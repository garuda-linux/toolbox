use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{
    KernelModule, MergeCopy, PackageName, ShellPath, Toggle, UnitName, UserConfigEdit, UserName,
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledPackages(pub BTreeSet<PackageName>);

/// Every package the configured sync databases offer, as last synced.
/// Catalog pages hide what can be neither installed nor removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncPackages(pub BTreeSet<PackageName>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrentShells(pub BTreeMap<UserName, ShellPath>);

/// The shells `/etc/shells` lists, in its order. The helper refuses any
/// other, so the page offers only these.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AvailableShells(pub Vec<ShellPath>);

/// Whether each probed edit is on. An edit whose file could not be read
/// is missing, so its change stays queued.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserConfigStates(pub BTreeMap<UserConfigEdit, Toggle>);

impl crate::Part for CurrentShells {}

impl crate::Part for EnabledUnits {}

impl crate::Part for EnabledUserUnits {}

impl crate::Part for InstalledPackages {}

impl crate::Part for OwnBlacklist {}

impl crate::Part for AvailableShells {}

impl crate::Part for MaskedUnits {}

impl crate::Part for MergeCopies {}

impl crate::Part for MaskedUserUnits {}

impl crate::Part for SyncPackages {}

impl crate::Part for UserConfigStates {}

impl crate::SetPart for MaskedUnits {
    type Of = UnitName;

    fn set(&self) -> &BTreeSet<UnitName> {
        &self.0
    }
}

impl crate::SetPart for MaskedUserUnits {
    type Of = UnitName;

    fn set(&self) -> &BTreeSet<UnitName> {
        &self.0
    }
}

impl crate::SetPart for OwnBlacklist {
    type Of = KernelModule;

    fn set(&self) -> &BTreeSet<KernelModule> {
        &self.0
    }
}

impl crate::SetPart for EnabledUnits {
    type Of = UnitName;

    fn set(&self) -> &BTreeSet<UnitName> {
        &self.0
    }
}

impl crate::SetPart for EnabledUserUnits {
    type Of = UnitName;

    fn set(&self) -> &BTreeSet<UnitName> {
        &self.0
    }
}

impl crate::SetPart for InstalledPackages {
    type Of = PackageName;

    fn set(&self) -> &BTreeSet<PackageName> {
        &self.0
    }
}
