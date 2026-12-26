use std::fs;

use toolbox_plan::procedure::RootBuiltin;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{LocaleEntry, LocaleName};

use super::outcome_of;
use crate::test_support::assert_failed;

/// `/etc/locale.gen` of the Lima Garuda image, only `en_US.UTF-8` enabled.
const LOCALE_GEN: &str = toolbox_plan::testing::locales::LOCALE_GEN;

fn locale_root() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("etc")).unwrap();
    fs::write(root.path().join("etc/locale.gen"), LOCALE_GEN).unwrap();
    root
}

#[test]
fn switching_a_locale_line_is_one_step() {
    let root = locale_root();
    let builtin = RootBuiltin::EditLocaleGen {
        entry: LocaleEntry::parse("en_US.UTF-8 UTF-8").unwrap(),
        on: toolbox_plan::Toggle::Off,
    };

    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Succeeded);
    assert_eq!(
        fs::read_to_string(root.path().join("etc/locale.gen")).unwrap(),
        LOCALE_GEN.replace("\nen_US.UTF-8", "\n#en_US.UTF-8")
    );

    let bare = tempfile::tempdir().unwrap();

    assert_failed(outcome_of(bare.path(), &builtin));
}

#[test]
fn the_system_locale_is_one_step() {
    let root = locale_root();
    let builtin = RootBuiltin::SetSystemLocale(LocaleName::new("en_US.UTF-8").unwrap());

    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Succeeded);
    assert_eq!(
        fs::read_to_string(root.path().join("etc/locale.conf")).unwrap(),
        toolbox_plan::testing::locales::LOCALE_CONF
    );

    let unwanted = RootBuiltin::SetSystemLocale(LocaleName::new("de_DE.UTF-8").unwrap());

    assert_failed(outcome_of(root.path(), &unwanted));
}
