//! The Fluent ids of an operation's name, detail, queue button and question.

use super::Operation;

impl Operation {
    /// The id of its name on the Common tab.
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::RefreshKeyring => "maintenance-op-refresh-keyring",
            Self::RemoveDatabaseLock => "maintenance-op-remove-database-lock",
            Self::UpgradeSystem => "maintenance-op-upgrade-system",
            Self::RemoveOrphans => "maintenance-op-remove-orphans",
            Self::CleanPackageCache => "maintenance-op-clean-package-cache",
        }
    }

    pub const fn detail_id(self) -> &'static str {
        match self {
            Self::RefreshKeyring => "maintenance-op-refresh-keyring-detail",
            Self::RemoveDatabaseLock => "maintenance-op-remove-database-lock-detail",
            Self::UpgradeSystem => "maintenance-op-upgrade-system-detail",
            Self::RemoveOrphans => "maintenance-op-remove-orphans-detail",
            Self::CleanPackageCache => "maintenance-op-clean-package-cache-detail",
        }
    }

    pub const fn queue_id(self) -> &'static str {
        match self {
            Self::RefreshKeyring => "maintenance-op-refresh-keyring-queue",
            Self::RemoveDatabaseLock => "maintenance-op-remove-database-lock-queue",
            Self::UpgradeSystem => "maintenance-op-upgrade-system-queue",
            Self::RemoveOrphans => "maintenance-op-remove-orphans-queue",
            Self::CleanPackageCache => "maintenance-op-clean-package-cache-queue",
        }
    }

    /// The name on the question's button and in its title, which take
    /// Title Case where the row's name takes sentence case. `None` for an
    /// operation that does not [ask first](Self::asks_first).
    pub const fn answer_id(self) -> Option<&'static str> {
        match self {
            Self::RemoveOrphans => Some("maintenance-op-remove-orphans-answer"),
            Self::CleanPackageCache => Some("maintenance-op-clean-package-cache-answer"),
            Self::RefreshKeyring | Self::RemoveDatabaseLock | Self::UpgradeSystem => None,
        }
    }

    /// `None` for an operation that does not [ask first](Self::asks_first).
    pub const fn question_id(self) -> Option<&'static str> {
        match self {
            Self::RemoveOrphans => Some("maintenance-op-remove-orphans-question"),
            Self::CleanPackageCache => Some("maintenance-op-clean-package-cache-question"),
            Self::RefreshKeyring | Self::RemoveDatabaseLock | Self::UpgradeSystem => None,
        }
    }

    /// Why it has [nothing to do](Self::needless), `None` for an
    /// operation that always has.
    pub const fn needless_id(self) -> Option<&'static str> {
        match self {
            Self::RemoveOrphans => Some("maintenance-op-remove-orphans-needless"),
            Self::RemoveDatabaseLock => Some("maintenance-op-remove-database-lock-needless"),
            Self::RefreshKeyring | Self::UpgradeSystem | Self::CleanPackageCache => None,
        }
    }
}
