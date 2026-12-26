//! The code of a change's sentence. The UI owns the words: `as_str` is
//! the Fluent id after `change-`, and the saved queue never holds it.

#[cfg(test)]
mod tests;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, strum::IntoStaticStr, strum::EnumIter,
)]
#[strum(serialize_all = "kebab-case")]
pub enum SummaryCode {
    AccountLock,
    AccountUnlock,
    AurInstall,
    CleanPackageCache,
    ConfigMergeDiscard,
    ConfigMergeKeep,
    ConfigMergeTake,
    ConfigMergeWrite,
    DkmsBuild,
    Dns,
    DriverAllow,
    DriverBlacklist,
    FullNameClear,
    FullNameSet,
    GarudaUpdateFlagOff,
    GarudaUpdateFlagOn,
    GroupAdd,
    GroupJoin,
    GroupLeave,
    GroupRemove,
    GrubBackground,
    GrubBackgroundNone,
    GrubDefault,
    GrubDefaultFirst,
    GrubDefaultSaved,
    GrubOsProberOff,
    GrubOsProberOn,
    GrubParametersAdd,
    GrubParametersChange,
    GrubParametersRemove,
    GrubSaveDefaultOff,
    GrubSaveDefaultOn,
    GrubSubmenusOff,
    GrubSubmenusOn,
    GrubTheme,
    GrubThemeNone,
    GrubTimeout,
    GrubTimeoutKey,
    GrubTimeoutNone,
    HblockOff,
    HblockOn,
    HomeFolder,
    HomeFolderEntry,
    LoaderAutoEntriesOff,
    LoaderAutoEntriesOn,
    LoaderAutoEntriesUnset,
    LoaderAutoFirmwareOff,
    LoaderAutoFirmwareOn,
    LoaderAutoFirmwareUnset,
    LoaderDefault,
    LoaderDefaultSaved,
    LoaderDefaultUnset,
    LoaderEditorOff,
    LoaderEditorOn,
    LoaderEditorUnset,
    LoaderTimeout,
    LoaderTimeoutMenu,
    LoaderTimeoutUnset,
    LocaleDisable,
    LocaleEnable,
    LoginShell,
    PackageInstall,
    PackageRemove,
    PlymouthTheme,
    RefreshKeyring,
    RemoveDatabaseLock,
    RemoveOrphans,
    SdbootParametersAdd,
    SdbootParametersChange,
    SdbootParametersRemove,
    SdbootPlymouthTheme,
    SystemLocale,
    UnitDisable,
    UnitEnable,
    UnitMask,
    UnitUnmask,
    UpgradeSystem,
    UserConfigOff,
    UserConfigOn,
    UserRemoveKeepHome,
    UserRemoveWithHome,
    UserUnitDisable,
    UserUnitEnable,
    UserUnitMask,
    UserUnitUnmask,
    WifiBackend,
}

impl SummaryCode {
    pub fn as_str(self) -> &'static str {
        self.into()
    }

    /// Applying it takes away something the user has or can reach, so a
    /// queue with one shows before it is applied.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per code, a new code fails to compile until it says whether it takes something away"
    )]
    pub const fn destructive(self) -> bool {
        match self {
            Self::ConfigMergeDiscard
            | Self::ConfigMergeTake
            | Self::DriverBlacklist
            | Self::GroupLeave
            | Self::GroupRemove
            | Self::PackageRemove
            | Self::UnitMask
            | Self::UserRemoveKeepHome
            | Self::UserRemoveWithHome
            | Self::UserUnitMask => true,
            Self::AccountLock
            | Self::AccountUnlock
            | Self::AurInstall
            | Self::CleanPackageCache
            | Self::ConfigMergeKeep
            | Self::ConfigMergeWrite
            | Self::DkmsBuild
            | Self::Dns
            | Self::DriverAllow
            | Self::FullNameClear
            | Self::FullNameSet
            | Self::GarudaUpdateFlagOff
            | Self::GarudaUpdateFlagOn
            | Self::GroupAdd
            | Self::GroupJoin
            | Self::GrubBackground
            | Self::GrubBackgroundNone
            | Self::GrubDefault
            | Self::GrubDefaultFirst
            | Self::GrubDefaultSaved
            | Self::GrubOsProberOff
            | Self::GrubOsProberOn
            | Self::GrubParametersAdd
            | Self::GrubParametersChange
            | Self::GrubParametersRemove
            | Self::GrubSaveDefaultOff
            | Self::GrubSaveDefaultOn
            | Self::GrubSubmenusOff
            | Self::GrubSubmenusOn
            | Self::GrubTheme
            | Self::GrubThemeNone
            | Self::GrubTimeout
            | Self::GrubTimeoutKey
            | Self::GrubTimeoutNone
            | Self::HblockOff
            | Self::HblockOn
            | Self::HomeFolder
            | Self::HomeFolderEntry
            | Self::LoaderAutoEntriesOff
            | Self::LoaderAutoEntriesOn
            | Self::LoaderAutoEntriesUnset
            | Self::LoaderAutoFirmwareOff
            | Self::LoaderAutoFirmwareOn
            | Self::LoaderAutoFirmwareUnset
            | Self::LoaderDefault
            | Self::LoaderDefaultSaved
            | Self::LoaderDefaultUnset
            | Self::LoaderEditorOff
            | Self::LoaderEditorOn
            | Self::LoaderEditorUnset
            | Self::LoaderTimeout
            | Self::LoaderTimeoutMenu
            | Self::LoaderTimeoutUnset
            | Self::LocaleDisable
            | Self::LocaleEnable
            | Self::LoginShell
            | Self::PackageInstall
            | Self::PlymouthTheme
            | Self::RefreshKeyring
            | Self::RemoveDatabaseLock
            | Self::RemoveOrphans
            | Self::SdbootParametersAdd
            | Self::SdbootParametersChange
            | Self::SdbootParametersRemove
            | Self::SdbootPlymouthTheme
            | Self::SystemLocale
            | Self::UnitDisable
            | Self::UnitEnable
            | Self::UnitUnmask
            | Self::UpgradeSystem
            | Self::UserConfigOff
            | Self::UserConfigOn
            | Self::UserUnitDisable
            | Self::UserUnitEnable
            | Self::UserUnitUnmask
            | Self::WifiBackend => false,
        }
    }

    /// The names of the sentence's values, in their order. One value is
    /// called `name`, or `count` when the sentence picks its plural by it.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per code, a new code fails to compile until it names its values"
    )]
    pub const fn argument_names(self) -> &'static [&'static str] {
        match self {
            Self::GroupJoin | Self::GroupLeave => &["user", "group"],
            Self::FullNameSet => &["user", "name"],
            Self::GrubParametersChange | Self::SdbootParametersChange => &["added", "removed"],
            Self::HomeFolder | Self::HomeFolderEntry => &["user", "folder"],
            Self::LoginShell => &["user", "shell"],
            Self::DkmsBuild => &["module", "kernel"],
            Self::ConfigMergeDiscard
            | Self::ConfigMergeKeep
            | Self::ConfigMergeTake
            | Self::ConfigMergeWrite => &["copy", "file"],
            Self::GrubTimeout | Self::LoaderTimeout => &["count"],
            Self::AccountLock
            | Self::AccountUnlock
            | Self::AurInstall
            | Self::CleanPackageCache
            | Self::Dns
            | Self::DriverAllow
            | Self::DriverBlacklist
            | Self::FullNameClear
            | Self::GarudaUpdateFlagOff
            | Self::GarudaUpdateFlagOn
            | Self::GroupAdd
            | Self::GroupRemove
            | Self::GrubBackground
            | Self::GrubBackgroundNone
            | Self::GrubDefault
            | Self::GrubDefaultFirst
            | Self::GrubDefaultSaved
            | Self::GrubOsProberOff
            | Self::GrubOsProberOn
            | Self::GrubParametersAdd
            | Self::GrubParametersRemove
            | Self::GrubSaveDefaultOff
            | Self::GrubSaveDefaultOn
            | Self::GrubSubmenusOff
            | Self::GrubSubmenusOn
            | Self::GrubTheme
            | Self::GrubThemeNone
            | Self::GrubTimeoutKey
            | Self::GrubTimeoutNone
            | Self::HblockOff
            | Self::HblockOn
            | Self::LoaderAutoEntriesOff
            | Self::LoaderAutoEntriesOn
            | Self::LoaderAutoEntriesUnset
            | Self::LoaderAutoFirmwareOff
            | Self::LoaderAutoFirmwareOn
            | Self::LoaderAutoFirmwareUnset
            | Self::LoaderDefault
            | Self::LoaderDefaultSaved
            | Self::LoaderDefaultUnset
            | Self::LoaderEditorOff
            | Self::LoaderEditorOn
            | Self::LoaderEditorUnset
            | Self::LoaderTimeoutMenu
            | Self::LoaderTimeoutUnset
            | Self::LocaleDisable
            | Self::LocaleEnable
            | Self::PackageInstall
            | Self::PackageRemove
            | Self::PlymouthTheme
            | Self::RefreshKeyring
            | Self::RemoveDatabaseLock
            | Self::RemoveOrphans
            | Self::SdbootParametersAdd
            | Self::SdbootParametersRemove
            | Self::SdbootPlymouthTheme
            | Self::SystemLocale
            | Self::UnitDisable
            | Self::UnitEnable
            | Self::UnitMask
            | Self::UnitUnmask
            | Self::UpgradeSystem
            | Self::UserConfigOff
            | Self::UserConfigOn
            | Self::UserRemoveKeepHome
            | Self::UserRemoveWithHome
            | Self::UserUnitDisable
            | Self::UserUnitEnable
            | Self::UserUnitMask
            | Self::UserUnitUnmask
            | Self::WifiBackend => &["name"],
        }
    }
}
