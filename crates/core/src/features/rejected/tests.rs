use toolbox_plan::Protection;

use super::Why;
use crate::features::{boot, locales, packages};

#[test]
fn the_log_names_the_protected_package_and_why_it_stays() {
    let refusal = packages::queue::Refusal::TakesAlong(Protection::PackageManager);

    assert_eq!(
        Why::of(refusal, "pacman").to_string(),
        "protected-along for pacman, protected as package-manager"
    );
}

#[test]
fn the_log_lists_the_settings_that_use_a_locale() {
    let mut why = Why::of(locales::Refusal::SystemLocale, "Deutsch");
    why.variables = Some("LC_TIME".to_owned());

    assert_eq!(
        why.to_string(),
        "locales-refused-system-locale for Deutsch, used by LC_TIME"
    );
}

#[test]
fn a_rule_about_the_whole_system_names_nothing() {
    let why = Why::of(boot::Refusal::CustomCommandLine, "");

    assert_eq!(why.to_string(), "boot-refused-custom-command-line");
}
