//! Which probes of a snapshot delivered nothing. Pages and the guards of
//! a restored queue read it to tell a part the probes did not read yet
//! from one they could not read.

#[cfg(test)]
mod tests;

use crate::Snapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Probe {
    Packages,
    SyncPackages,
    PackageGraph,
    Units,
    UserUnits,
    MaskedUnits,
    MaskedUserUnits,
    Accounts,
    LoginShells,
    AvailableShells,
    Dns,
    Hblock,
    WifiBackend,
    GarudaUpdate,
    ModuleBlacklist,
    Merges,
    BootLoader,
    Grub,
    KernelCmdline,
    Plymouth,
    VirtualMachine,
    UserConfigs,
    LinuxPackages,
    RunningKernel,
    KernelReleases,
    SupportedLocales,
    EnabledLocales,
    SystemLocale,
    User,
    LiveIso,
    Desktops,
    Edition,
    RebootPending,
}

/// A snapshot without this part was not probed yet. [`Read::of`] tells
/// why another part is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FailedProbes(Vec<Probe>);

/// What became of a value the probes read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Known,
    /// The first probe has not ended yet.
    NotYet,
    /// Its probe failed, so the value may still be there.
    Failed,
    /// The system lacks the thing.
    Absent,
}

impl Read {
    /// `current` is what `snapshot` holds of the value, `probes` are the
    /// ones that deliver it.
    pub fn of<T>(snapshot: &Snapshot, current: Option<&T>, probes: &[Probe]) -> Self {
        if current.is_some() {
            return Self::Known;
        }

        match snapshot.part::<FailedProbes>() {
            None => Self::NotYet,
            Some(failed) if probes.iter().any(|probe| failed.contains(*probe)) => Self::Failed,
            Some(_) => Self::Absent,
        }
    }
}

impl Probe {
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

impl FailedProbes {
    pub fn new<I>(failed: I) -> Self
    where
        I: IntoIterator<Item = Probe>,
    {
        Self(failed.into_iter().collect())
    }

    pub fn contains(&self, probe: Probe) -> bool {
        self.0.contains(&probe)
    }
}

impl crate::Part for FailedProbes {}
