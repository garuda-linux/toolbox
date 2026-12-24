mod nested;
mod quoting;
mod stem;
mod values;

use core::sync::atomic::{AtomicUsize, Ordering};
use std::ffi::OsString;
use std::panic;

use clap_complete::engine::complete;
use toolbox_plan::UnitScope;

use super::{
    Masking, Names, PLACES, PackState, Quoting, Shade, command, matching, registration,
    requested_shell, wanted,
};

static HOOK_RUNS: AtomicUsize = AtomicUsize::new(0);

fn fake(names: Names) -> Vec<String> {
    let found: &[&str] = match names {
        Names::Switches => &["pipewire-support", "bluetooth-support", "pipewire-support"],
        Names::Services(UnitScope::System, _) => &["sshd.service", "bluetooth.service"],
        Names::Services(UnitScope::User, _) => &["pipewire.service"],
        Names::Pages => &["maintenance", "kernels"],
        Names::Shells => &["/bin/sh", "/usr/bin/fish"],
        Names::AppCategories => &["internet", "games"],
        Names::BootKeys => &["default", "quiet", "timeout"],
        Names::SettingKeys => &["language", "log-level"],
        Names::OnOff => &["on", "off"],
        Names::LogLevels => &["debug", "info"],
        Names::Apps => panic!("a broken source"),
        Names::OfferedPackages => &["gimp", "git", "firefox"],
        Names::InstalledPackages => &["git", "glibc"],
        Names::AurPackages => &["paru", "paru-bin"],
        Names::LanguagePacks(PackState::Missing) => &["firefox-i18n-de"],
        Names::LanguagePacks(PackState::Installed) => &["thunderbird-i18n-de"],
        Names::GuidePages => &["kernels", "packages"],
        Names::SetupChoices => &["firefox", "strawberry-player"],
        Names::KernelParameters => &["quiet", "nowatchdog"],
        Names::ResetEntries => &["bash", "fish"],
        Names::Kernels => &["linux", "linux-lts", "linux-zen"],
        Names::InstalledKernels => &["linux", "linux-lts"],
        Names::Languages => &["system", "de-DE", "en-US"],
        Names::EnabledLocales => &["de_DE.UTF-8"],
        Names::InstalledApps => &["firefox"],
        Names::PlymouthThemes => &["bgrt"],
        Names::UpdateCheckWords => &["never"],
        Names::Locales
        | Names::Users
        | Names::Groups
        | Names::ConfigFiles
        | Names::Tasks
        | Names::BootEntries
        | Names::Drivers
        | Names::BootValues
        | Names::SettingValues
        | Names::ColourSchemes(_)
        | Names::Pictures => &[],
    };

    found.iter().map(|name| (*name).to_owned()).collect()
}

fn completed(line: &[&str]) -> Vec<String> {
    let mut cmd = command(fake, Quoting::AsIs);
    cmd.build();
    let args: Vec<OsString> = line.iter().map(OsString::from).collect();

    complete(&mut cmd, args, line.len() - 1, None)
        .unwrap()
        .iter()
        .map(|candidate| candidate.get_value().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn every_place_names_a_real_argument() {
    let mut top = crate::command();
    top.build();

    for (path, arg, _) in PLACES {
        let sub = path.iter().fold(&top, |command, name| {
            command
                .find_subcommand(name)
                .unwrap_or_else(|| panic!("no subcommand {path:?}"))
        });

        assert!(
            sub.get_arguments().any(|known| known.get_id() == arg),
            "{path:?} has no argument {arg}"
        );
    }
}

#[test]
fn an_argument_completes_the_names_of_its_kind() {
    assert_eq!(
        completed(&["garuda-toolbox", "toggle", "on", "pipe"]),
        ["pipewire-support"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "--page", "ma"]),
        ["maintenance"]
    );
}

#[test]
fn a_broken_source_completes_nothing() {
    assert_eq!(
        completed(&["garuda-toolbox", "apps", "install", "fi"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_broken_source_leaves_the_panic_hook_as_it_found_it() {
    panic::set_hook(Box::new(|_| {
        HOOK_RUNS.fetch_add(1, Ordering::SeqCst);
    }));

    completed(&["garuda-toolbox", "apps", "install", "fi"]);
    assert_eq!(HOOK_RUNS.load(Ordering::SeqCst), 0);

    panic::catch_unwind(|| panic!("a later panic")).unwrap_err();
    assert_eq!(HOOK_RUNS.load(Ordering::SeqCst), 1);
}

#[test]
fn user_services_come_with_user() {
    let words = ["services", "start", "--user", "pi"].map(String::from);

    assert_eq!(
        wanted(Names::Services(UnitScope::System, Masking::Masked), &words),
        Some(Names::Services(UnitScope::User, Masking::Masked))
    );
    assert_eq!(
        wanted(
            Names::Services(UnitScope::System, Masking::Masked),
            &words[..2]
        ),
        Some(Names::Services(UnitScope::System, Masking::Masked))
    );
}

#[test]
fn boot_entries_only_for_the_default_entry() {
    let default = ["boot", "set", "default", ""].map(String::from);
    let timeout = ["boot", "set", "timeout", ""].map(String::from);

    assert_eq!(
        wanted(Names::BootEntries, &default),
        Some(Names::BootEntries)
    );
    assert_eq!(wanted(Names::BootEntries, &timeout), None);
}

#[test]
fn categories_shells_and_keys_complete() {
    assert_eq!(
        completed(&["garuda-toolbox", "apps", "list", "--category", "in"]),
        ["internet"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "users", "add", "ada", "--shell", "/usr"]),
        ["/usr/bin/fish"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "boot", "set", "qu"]),
        ["quiet"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "settings", "set", "la"]),
        ["language"]
    );
}

#[test]
fn a_boot_setting_offers_its_own_values() {
    let quiet = ["boot", "set", "quiet", ""].map(String::from);
    let timeout = ["boot", "set", "timeout", ""].map(String::from);

    assert_eq!(wanted(Names::BootValues, &quiet), Some(Names::OnOff));
    assert_eq!(wanted(Names::BootValues, &timeout), None);
}

#[test]
fn a_setting_offers_its_own_values() {
    let log = ["settings", "set", "log-level", ""].map(String::from);
    let language = ["settings", "set", "language", ""].map(String::from);

    assert_eq!(wanted(Names::SettingValues, &log), Some(Names::LogLevels));
    assert_eq!(
        wanted(Names::SettingValues, &language),
        Some(Names::Languages)
    );

    let dark = ["settings", "set", "dark-scheme", ""].map(String::from);
    let light = ["settings", "set", "light-scheme", ""].map(String::from);
    assert_eq!(
        wanted(Names::SettingValues, &dark),
        Some(Names::ColourSchemes(Shade::Dark))
    );
    assert_eq!(
        wanted(Names::SettingValues, &light),
        Some(Names::ColourSchemes(Shade::Light))
    );
}

#[test]
fn only_install_offers_kernels_that_are_not_installed() {
    assert_eq!(
        completed(&["garuda-toolbox", "kernels", "install", "linux-"]),
        ["linux-lts", "linux-zen"]
    );

    for line in [
        &["garuda-toolbox", "kernels", "headers", "linux-"][..],
        &["garuda-toolbox", "kernels", "remove", "linux-"],
        &["garuda-toolbox", "kernels", "default", "linux-"],
        &["garuda-toolbox", "dkms", "build", "--kernel", "linux-"],
    ] {
        assert_eq!(completed(line), ["linux-lts"], "{line:?}");
    }
}

#[test]
fn matching_names_start_with_the_word_and_come_once() {
    let found = ["linux", "linux-lts", "linux", "zfs"]
        .map(String::from)
        .to_vec();

    assert_eq!(matching(found, "lin"), ["linux", "linux-lts"]);
}

#[test]
fn install_offers_the_repositories_and_remove_the_installed() {
    assert_eq!(
        completed(&["garuda-toolbox", "packages", "install", "gi"]),
        ["gimp", "git"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "packages", "remove", "g"]),
        ["git", "glibc"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "packages", "show", "gl"]),
        ["glibc"]
    );
}

#[test]
fn the_aur_gets_its_own_names() {
    let aur = ["packages", "install", "--aur", ""].map(String::from);
    let show = ["packages", "show", "--aur", ""].map(String::from);
    let repo = ["packages", "install", ""].map(String::from);

    assert_eq!(
        wanted(Names::OfferedPackages, &aur),
        Some(Names::AurPackages)
    );
    assert_eq!(
        wanted(Names::InstalledPackages, &show),
        Some(Names::AurPackages)
    );
    assert_eq!(
        wanted(Names::OfferedPackages, &repo),
        Some(Names::OfferedPackages)
    );
}

#[test]
fn packs_pages_choices_and_parameters_complete() {
    assert_eq!(
        completed(&["garuda-toolbox", "locales", "packs", "install", "fi"]),
        ["firefox-i18n-de"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "locales", "packs", "remove", "th"]),
        ["thunderbird-i18n-de"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "guide", "show", "ke"]),
        ["kernels"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "setup", "apply", "st"]),
        ["strawberry-player"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "boot", "param", "remove", "no"]),
        ["nowatchdog"]
    );
}

#[test]
fn reset_offers_the_settings_for_each_entry() {
    assert_eq!(
        completed(&["garuda-toolbox", "maintenance", "reset", "fi"]),
        ["fish"]
    );
    assert_eq!(
        completed(&["garuda-toolbox", "maintenance", "reset", "fish", "ba"]),
        ["bash"]
    );
}

#[test]
fn the_registration_asks_the_binary_for_the_names() {
    for shell in [
        clap_complete::Shell::Bash,
        clap_complete::Shell::Elvish,
        clap_complete::Shell::Fish,
        clap_complete::Shell::PowerShell,
        clap_complete::Shell::Zsh,
    ] {
        let mut text = Vec::new();
        registration(shell, &mut text).unwrap();
        let text = String::from_utf8(text).unwrap();

        assert!(text.contains("COMPLETE"), "{shell} sets no COMPLETE");
        assert!(text.contains("garuda-toolbox"), "{shell} calls no binary");
    }
}

#[test]
fn the_zsh_registration_answers_its_first_tab_when_autoloaded() {
    let mut text = Vec::new();
    registration(clap_complete::Shell::Zsh, &mut text).unwrap();
    let text = String::from_utf8(text).unwrap();

    assert!(text.starts_with("#compdef garuda-toolbox"));
    assert!(text.contains("_clap_dynamic_completer_garuda_toolbox \"$@\""));
}

/// A registration that cannot be written says so, so a full disk does not
/// leave a script cut short with success.
#[test]
fn a_registration_that_cannot_be_written_is_an_error() {
    struct Full;

    impl std::io::Write for Full {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::StorageFull.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let result = registration(clap_complete::Shell::Bash, &mut Full);

    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::StorageFull);
}

/// clap reports an unknown shell as a failed write, which exits 1.
#[test]
fn an_unknown_shell_is_a_usage_error() {
    let unknown = requested_shell(&OsString::from("bogus")).unwrap_err();

    assert_eq!(unknown.kind(), clap::error::ErrorKind::InvalidValue);
    assert!(
        unknown.to_string().contains("unknown shell `bogus`"),
        "{unknown}"
    );

    for known in ["bash", "/usr/bin/fish", "zsh"] {
        requested_shell(&OsString::from(known)).unwrap();
    }
}

#[test]
fn diagnostics_completes_no_json() {
    assert!(
        !completed(&["garuda-toolbox", "diagnostics", "all", "--"]).contains(&"--json".to_owned())
    );
}

#[test]
fn diagnostics_offers_its_reports() {
    assert_eq!(
        completed(&["garuda-toolbox", "diagnostics", "sys"]),
        ["systemd-analyze"]
    );
    assert_eq!(completed(&["garuda-toolbox", "diagnostics", "a"]), ["all"]);
}
