use std::collections::BTreeSet;
use std::process::Command;

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, LocaleArgs, LocalesList, PackArgs, ReadList};
use toolbox_plan::testing::locales::SUPPORTED;
use toolbox_plan::{LocaleEntry, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::locales::{EnabledLocales, SupportedLocales, parse_supported};
use toolbox_state::parts::{InstalledPackages, SyncPackages, UnreadRepositories};
use toolbox_state::probes::{FailedProbes, Probe};

use super::{pack, print, run_pack, switch, system_locale};
use crate::change::{DATABASES_UNREAD, Refused};
use crate::out::{Out, OutputSettings};

fn locale(name: &str) -> LocaleArgs {
    LocaleArgs {
        locale: name.parse().unwrap(),
        confirm: Confirm::default(),
    }
}

fn pack_args(name: &str) -> PackArgs {
    PackArgs {
        package: name.parse().unwrap(),
        confirm: Confirm::default(),
    }
}

/// The capture of an installed system, where only British English and
/// German are enabled.
fn installed() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(SupportedLocales(parse_supported(SUPPORTED)));
    snapshot.insert(EnabledLocales(
        ["en_GB.UTF-8 UTF-8", "de_DE.UTF-8 UTF-8"]
            .into_iter()
            .filter_map(LocaleEntry::parse)
            .collect(),
    ));
    snapshot
}

#[test]
fn a_locale_this_system_does_not_offer_is_not_available() {
    let refused = switch(&locale("xx_XX.UTF-8"), Toggle::On, &Snapshot::default()).unwrap_err();
    assert_eq!(refused.exit(), Exit::Unavailable);
}

#[test]
fn a_system_language_this_system_does_not_offer_is_not_available() {
    let refused = system_locale(&locale("xx_XX.UTF-8"), &Snapshot::default()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(refused.message().contains("locales list"), "{refused:?}");
}

#[test]
fn a_system_language_that_is_not_enabled_asks_to_enable_it_first() {
    let snapshot = installed();
    let refused = system_locale(&locale("fr_FR.UTF-8"), &snapshot).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert!(refused.message().contains("enable it first"), "{refused:?}");
}

#[test]
fn a_package_that_is_no_pack_is_named_as_unknown() {
    let mut snapshot = installed();
    snapshot.insert(SyncPackages(BTreeSet::new()));
    snapshot.insert(InstalledPackages(BTreeSet::new()));

    let refused = pack(&pack_args("firefox"), Toggle::On, &snapshot).unwrap_err();

    assert!(matches!(refused, Refused::Unknown(_)), "{refused:?}");
}

/// `locales packs list` says the same, so the name is not blamed.
#[test]
fn a_pack_without_the_package_lists_is_refused_as_unread() {
    let refused = pack(&pack_args("firefox-i18n-de"), Toggle::On, &installed()).unwrap_err();

    assert!(matches!(refused, Refused::Unavailable(_)), "{refused:?}");
    assert!(refused.message().contains(DATABASES_UNREAD), "{refused:?}");
}

/// The package, program and locale are plain names in JSON.
#[test]
fn a_pack_row_as_json_keeps_its_names_as_strings() {
    use toolbox_plan::{LocaleName, PackageName};

    use super::PackRow;

    let row = PackRow {
        package: PackageName::new("firefox-i18n-de").unwrap(),
        program: PackageName::new("firefox").unwrap(),
        locale: LocaleName::new("de_DE.UTF-8").unwrap(),
        installed: true,
    };

    assert_eq!(
        serde_json::to_string(&row).unwrap(),
        r#"{"id":"firefox-i18n-de","program":"firefox","locale":"de_DE.UTF-8","installed":true}"#
    );
}

#[test]
fn installed_packs_are_on() {
    use toolbox_cli::output::Mark;
    use toolbox_plan::{LocaleName, PackageName};

    use super::{PackRow, pack_listing};

    let row = |package: &str, installed| PackRow {
        package: PackageName::new(package).unwrap(),
        program: PackageName::new("firefox").unwrap(),
        locale: LocaleName::new("de_DE.UTF-8").unwrap(),
        installed,
    };

    let rows = [
        row("firefox-i18n-de", true),
        row("thunderbird-i18n-de", false),
    ];

    let listing = pack_listing(&rows.iter().collect::<Vec<_>>());
    let marks: Vec<Mark> = listing.rows.iter().map(|shown| shown.mark).collect();

    assert_eq!(marks, [Mark::On, Mark::Off]);
    assert_eq!(listing.head, [""; 0]);
    assert_eq!(listing.summary.as_deref(), Some("2, 1 installed"));
    assert!(listing.hint.unwrap().contains("locales packs install"));
}

/// The installed system has British English with German regional formats.
#[test]
fn a_locale_the_regional_formats_use_stays_and_the_rule_names_them() {
    use toolbox_plan::testing::locales::INSTALLED_LOCALE_CONF;
    use toolbox_plan::{category_locales, system_lang};
    use toolbox_state::locales::{CategoryLocales, CurrentSystemLocale};

    let mut snapshot = installed();
    snapshot.insert(CurrentSystemLocale(system_lang(INSTALLED_LOCALE_CONF)));
    snapshot.insert(CategoryLocales(category_locales(INSTALLED_LOCALE_CONF)));

    let refused = switch(&locale("de_DE.UTF-8"), Toggle::Off, &snapshot).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert!(
        refused.message().contains("LC_NUMERIC, LC_TIME"),
        "{refused:?}"
    );
    assert!(
        refused.message().contains("/etc/locale.conf"),
        "{refused:?}"
    );
}

#[test]
fn enabling_an_enabled_locale_says_why_there_is_nothing_to_do() {
    let snapshot = installed();
    let refused = switch(&locale("de_DE.UTF-8"), Toggle::On, &snapshot).unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: de_DE.UTF-8 is enabled already."
    );
}

fn unread(probe: Probe) -> Snapshot {
    let mut snapshot = Snapshot::default();

    if probe != Probe::SupportedLocales {
        snapshot.insert(SupportedLocales(parse_supported(SUPPORTED)));
    }

    snapshot.insert(FailedProbes::new([probe]));
    snapshot
}

#[test]
fn no_locale_changes_while_the_enabled_ones_could_not_be_read() {
    let snapshot = unread(Probe::EnabledLocales);
    let french = locale("fr_FR.UTF-8");
    let firefox = PackArgs {
        package: "firefox-i18n-de".parse().unwrap(),
        confirm: Confirm::default(),
    };

    for refused in [
        switch(&french, Toggle::On, &snapshot),
        switch(&french, Toggle::Off, &snapshot),
        system_locale(&french, &snapshot),
        pack(&firefox, Toggle::On, &snapshot),
    ] {
        assert_eq!(
            refused.unwrap_err(),
            Refused::Unavailable("not available: /etc/locale.gen could not be read".to_owned())
        );
    }
}

/// Only what the system uses is not known then, which no new locale needs.
#[test]
fn an_unread_locale_conf_keeps_a_locale_from_going() {
    let snapshot = unread(Probe::SystemLocale);
    let french = locale("fr_FR.UTF-8");

    switch(&french, Toggle::On, &snapshot).unwrap();

    for refused in [
        switch(&french, Toggle::Off, &snapshot),
        system_locale(&french, &snapshot),
    ] {
        assert_eq!(
            refused.unwrap_err(),
            Refused::Unavailable("not available: /etc/locale.conf could not be read".to_owned())
        );
    }
}

#[test]
fn the_list_is_not_shown_while_a_file_of_it_could_not_be_read() {
    let list = LocalesList {
        enabled: false,
        read: ReadList::default(),
    };

    for probe in [Probe::SupportedLocales, Probe::EnabledLocales] {
        let mut stdout = Vec::new();
        let mut out = Out::new(&mut stdout, OutputSettings::default());

        assert_eq!(print(&list, &unread(probe), &mut out), Exit::Unavailable);
        drop(out);
        assert_eq!(stdout, b"");
    }
}

/// The note goes straight to standard error, so a copy of this test binary
/// runs the command.
#[test]
fn a_direct_pack_command_names_the_unread_repositories() {
    let copy = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "locales::tests::a_pack_command_without_a_repository",
            "--ignored",
            "--nocapture",
        ])
        .output()
        .unwrap();

    let said = String::from_utf8(copy.stderr).unwrap();

    assert!(copy.status.success(), "{said}");
    assert!(said.contains("missing or broken for: extra"), "{said}");
}

#[test]
#[ignore = "run by a_direct_pack_command_names_the_unread_repositories"]
fn a_pack_command_without_a_repository() {
    let mut snapshot = installed();
    snapshot.insert(UnreadRepositories(vec!["extra".to_owned()]));

    let args = pack_args("firefox-i18n-de");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut stdout = Vec::new();
    let mut out = Out::new(&mut stdout, OutputSettings::default());
    let exit = run_pack(&args, Toggle::On, &snapshot, &runtime, &mut out);

    assert_eq!(exit, Exit::Unavailable);
}
