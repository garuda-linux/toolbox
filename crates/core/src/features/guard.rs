//! Each page's checks of changes that did not come through the page. The
//! variants run in their written order, and a new page that queues changes adds
//! its own.

#[cfg(test)]
mod tests;

use super::{Recheck, boot, kernels, locales, missing, network, packages, services, users};
use crate::Domain as _;
use crate::domains::{
    AccountLocks, AurPackages, FullNames, Groups, GrubDefaults, Hblock, HomeFolders,
    LoaderSettingsDomain, Locales, LoginShells, ModuleBlacklist, NewGroups, Packages,
    PlymouthThemes, RemovedGroups, RemovedUsers, SdBootKernelDomain, SystemLocales, SystemUnits,
    UserUnits, WifiBackends,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, strum::EnumIter)]
pub enum Guard {
    Users,
    Memberships,
    /// Apart from the users: the lock flags come from the helper once the
    /// Users page asks, long after the account files.
    UserLocks,
    /// Before the kernels, as a queued default entry keeps its kernel.
    Grub,
    Kernels,
    Locales,
    LanguagePacks,
    /// After the kernels and language packs, so the batch it checks holds
    /// only the removals they kept.
    PackageRemovals,
    Plymouth,
    ModuleBlacklist,
    NewGroups,
    Hblock,
    WifiBackend,
    /// Waits for the AUR's copy, which the window reads only on demand.
    AurPackages,
    /// After every guard that may drop an install, as an install that
    /// waits keeps the services it may bring.
    Services,
}

/// How a read a guard waits for came out. Apply's text tells a failed read
/// from one still due, and every other state of a read counts as due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadState {
    Failed,
    Waiting,
}

/// The state of each read whose failure Apply's text names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadStates {
    /// As [`users::read_state`] tells it of the snapshot.
    pub accounts: ReadState,
    pub locks: ReadState,
    pub aur: ReadState,
}

impl Guard {
    /// The domains whose changes it may drop, so a plan of them waits
    /// for it. The locks are not dropped by the users' guard, yet their own
    /// cannot run before it.
    pub const fn domains(self) -> &'static [&'static str] {
        match self {
            Self::Users => &[
                RemovedUsers::ID,
                Groups::ID,
                LoginShells::ID,
                FullNames::ID,
                HomeFolders::ID,
                AccountLocks::ID,
            ],
            Self::Memberships => &[Groups::ID, RemovedGroups::ID],
            Self::UserLocks => &[RemovedUsers::ID, Groups::ID, AccountLocks::ID],
            Self::Kernels | Self::LanguagePacks | Self::PackageRemovals => &[Packages::ID],
            Self::Locales => &[Locales::ID, SystemLocales::ID],
            Self::Plymouth => &[PlymouthThemes::ID, SdBootKernelDomain::ID],
            Self::Grub => &[
                GrubDefaults::ID,
                SdBootKernelDomain::ID,
                LoaderSettingsDomain::ID,
            ],
            Self::ModuleBlacklist => &[ModuleBlacklist::ID],
            Self::NewGroups => &[NewGroups::ID],
            Self::Hblock => &[Hblock::ID],
            Self::WifiBackend => &[WifiBackends::ID],
            Self::AurPackages => &[AurPackages::ID],
            Self::Services => &[SystemUnits::ID, UserUnits::ID],
        }
    }

    pub(crate) fn recheck(self) -> Recheck {
        match self {
            Self::Users => users::recheck,
            Self::Memberships => users::recheck_groups,
            Self::UserLocks => users::recheck_locks,
            Self::Kernels => kernels::recheck,
            Self::Locales => locales::recheck,
            Self::LanguagePacks => locales::view::recheck_packs,
            Self::PackageRemovals => packages::recheck::recheck,
            Self::Plymouth => boot::recheck,
            Self::Grub => boot::recheck_grub,
            Self::ModuleBlacklist => network::recheck_blacklist,
            Self::NewGroups => missing::recheck_new_groups,
            Self::Hblock => missing::recheck_hblock,
            Self::WifiBackend => missing::recheck_wifi_backend,
            Self::AurPackages => packages::aur::recheck,
            Self::Services => services::recheck,
        }
    }

    /// Why Apply waits for this guard. Only the accounts, the locks and the
    /// AUR read name their own part, the other guards wait for the system as
    /// a whole.
    pub fn hold(self, reads: ReadStates) -> GuardHold {
        match self {
            Self::UserLocks => GuardHold::Part(ReadPart::Locks, reads.locks),
            Self::AurPackages => GuardHold::Part(ReadPart::Aur, reads.aur),
            Self::Users | Self::Memberships if reads.accounts == ReadState::Failed => {
                GuardHold::AccountsUnread
            }
            Self::Users
            | Self::Memberships
            | Self::Kernels
            | Self::Locales
            | Self::LanguagePacks
            | Self::PackageRemovals
            | Self::Plymouth
            | Self::Grub
            | Self::ModuleBlacklist
            | Self::NewGroups
            | Self::Hblock
            | Self::WifiBackend
            | Self::Services => GuardHold::System,
        }
    }
}

/// A part of the system no probe reads. It is read when a page or a queued
/// change needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadPart {
    Locks,
    Aur,
}

/// Why Apply waits for a guard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardHold {
    /// A part read on demand, failed or still due.
    Part(ReadPart, ReadState),
    /// The last read of the system could not read the accounts.
    AccountsUnread,
    /// The read of the system as a whole.
    System,
}

impl GuardHold {
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::Part(ReadPart::Locks, ReadState::Failed) => "changes-unread-locks",
            Self::Part(ReadPart::Locks, ReadState::Waiting) => "changes-wait-locks",
            Self::Part(ReadPart::Aur, ReadState::Failed) => "changes-unread-aur",
            Self::Part(ReadPart::Aur, ReadState::Waiting) => "changes-wait-aur",
            Self::AccountsUnread => "changes-unread-accounts",
            Self::System => "changes-wait-read",
        }
    }
}
