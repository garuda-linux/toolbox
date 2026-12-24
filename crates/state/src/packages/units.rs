//! Which installed package a systemd unit comes from.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use toolbox_plan::{PackageName, UnitName, UnitScope};

/// The installed packages that own a unit file below `/usr/lib/systemd`.
/// A unit of `/etc/systemd` belongs to no package and is not listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitOwners {
    pub system: BTreeMap<UnitName, PackageName>,
    pub user: BTreeMap<UnitName, PackageName>,
}

impl crate::Part for UnitOwners {}

impl UnitOwners {
    /// The package `unit` comes from. An instance such as
    /// `getty@tty1.service` comes from its template.
    pub fn owner(&self, scope: UnitScope, unit: &UnitName) -> Option<&PackageName> {
        let units = match scope {
            UnitScope::System => &self.system,
            UnitScope::User => &self.user,
        };

        units.get(unit).or_else(|| units.get(&template_of(unit)?))
    }
}

/// `getty@.service` for `getty@tty1.service`, `None` for a unit that is no
/// instance.
pub fn template_of(unit: &UnitName) -> Option<UnitName> {
    let (stem, kind) = unit.as_str().rsplit_once('.')?;
    let (template, _instance) = stem.split_once('@')?;

    UnitName::new(format!("{template}@.{kind}")).ok()
}
