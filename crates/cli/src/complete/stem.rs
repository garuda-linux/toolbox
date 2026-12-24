use toolbox_plan::UnitScope;

use super::{Masking, Names, PackState, Shade};

impl Names {
    /// The name of the file a completion cache keeps this list in, one per
    /// list and kept across releases.
    pub const fn file_stem(self) -> &'static str {
        match self {
            Self::Services(UnitScope::System, Masking::Any) => "services-system--any-",
            Self::Services(UnitScope::System, Masking::Unmasked) => "services-system--unmasked-",
            Self::Services(UnitScope::System, Masking::Masked) => "services-system--masked-",
            Self::Services(UnitScope::User, Masking::Any) => "services-user--any-",
            Self::Services(UnitScope::User, Masking::Unmasked) => "services-user--unmasked-",
            Self::Services(UnitScope::User, Masking::Masked) => "services-user--masked-",
            Self::Switches => "switches",
            Self::Apps => "apps",
            Self::Kernels => "kernels",
            Self::InstalledKernels => "installedkernels",
            Self::Locales => "locales",
            Self::Users => "users",
            Self::Groups => "groups",
            Self::ConfigFiles => "configfiles",
            Self::Tasks => "tasks",
            Self::BootEntries => "bootentries",
            Self::Drivers => "drivers",
            Self::Pages => "pages",
            Self::AppCategories => "appcategories",
            Self::Shells => "shells",
            Self::OnOff => "onoff",
            Self::LogLevels => "loglevels",
            Self::BootKeys => "bootkeys",
            Self::BootValues => "bootvalues",
            Self::SettingKeys => "settingkeys",
            Self::SettingValues => "settingvalues",
            Self::Languages => "languages",
            Self::ColourSchemes(Shade::Dark) => "colourschemes-dark-",
            Self::ColourSchemes(Shade::Light) => "colourschemes-light-",
            Self::OfferedPackages => "offeredpackages",
            Self::InstalledPackages => "installedpackages",
            Self::AurPackages => "aurpackages",
            Self::LanguagePacks(PackState::Missing) => "languagepacks-missing-",
            Self::LanguagePacks(PackState::Installed) => "languagepacks-installed-",
            Self::GuidePages => "guidepages",
            Self::SetupChoices => "setupchoices",
            Self::KernelParameters => "kernelparameters",
            Self::ResetEntries => "resetentries",
            Self::InstalledApps => "installedapps",
            Self::EnabledLocales => "enabledlocales",
            Self::PlymouthThemes => "plymouththemes",
            Self::UpdateCheckWords => "updatecheckwords",
            Self::Pictures => "pictures",
        }
    }
}
