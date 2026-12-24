use std::collections::BTreeSet;

use toolbox_plan::UnitScope;

use super::super::{Masking, Names, PackState, Shade};

/// Every name list with the stem of its cache file, the same in every
/// release.
const STEMS: &[(Names, &str)] = &[
    (
        Names::Services(UnitScope::System, Masking::Any),
        "services-system--any-",
    ),
    (
        Names::Services(UnitScope::System, Masking::Unmasked),
        "services-system--unmasked-",
    ),
    (
        Names::Services(UnitScope::System, Masking::Masked),
        "services-system--masked-",
    ),
    (
        Names::Services(UnitScope::User, Masking::Any),
        "services-user--any-",
    ),
    (
        Names::Services(UnitScope::User, Masking::Unmasked),
        "services-user--unmasked-",
    ),
    (
        Names::Services(UnitScope::User, Masking::Masked),
        "services-user--masked-",
    ),
    (Names::Switches, "switches"),
    (Names::Apps, "apps"),
    (Names::Kernels, "kernels"),
    (Names::InstalledKernels, "installedkernels"),
    (Names::Locales, "locales"),
    (Names::Users, "users"),
    (Names::Groups, "groups"),
    (Names::ConfigFiles, "configfiles"),
    (Names::Tasks, "tasks"),
    (Names::BootEntries, "bootentries"),
    (Names::Drivers, "drivers"),
    (Names::Pages, "pages"),
    (Names::AppCategories, "appcategories"),
    (Names::Shells, "shells"),
    (Names::OnOff, "onoff"),
    (Names::LogLevels, "loglevels"),
    (Names::BootKeys, "bootkeys"),
    (Names::BootValues, "bootvalues"),
    (Names::SettingKeys, "settingkeys"),
    (Names::SettingValues, "settingvalues"),
    (Names::Languages, "languages"),
    (Names::ColourSchemes(Shade::Dark), "colourschemes-dark-"),
    (Names::ColourSchemes(Shade::Light), "colourschemes-light-"),
    (Names::OfferedPackages, "offeredpackages"),
    (Names::InstalledPackages, "installedpackages"),
    (Names::AurPackages, "aurpackages"),
    (
        Names::LanguagePacks(PackState::Missing),
        "languagepacks-missing-",
    ),
    (
        Names::LanguagePacks(PackState::Installed),
        "languagepacks-installed-",
    ),
    (Names::GuidePages, "guidepages"),
    (Names::SetupChoices, "setupchoices"),
    (Names::KernelParameters, "kernelparameters"),
    (Names::ResetEntries, "resetentries"),
    (Names::InstalledApps, "installedapps"),
    (Names::EnabledLocales, "enabledlocales"),
    (Names::PlymouthThemes, "plymouththemes"),
    (Names::UpdateCheckWords, "updatecheckwords"),
    (Names::Pictures, "pictures"),
];

#[test]
fn every_name_list_keeps_the_stem_its_cache_file_had() {
    for &(names, stem) in STEMS {
        assert_eq!(names.file_stem(), stem, "{names:?}");
    }
}

#[test]
fn no_two_name_lists_share_a_cache_file() {
    let stems: BTreeSet<&str> = STEMS.iter().map(|&(names, _)| names.file_stem()).collect();

    assert_eq!(stems.len(), STEMS.len());
}
