use std::collections::BTreeSet;

use strum::IntoEnumIterator as _;
use toolbox_catalog::Requires;
use toolbox_core::features::boot::Refusal as BootRefusal;
use toolbox_core::features::boot::edit::BootEditError;
use toolbox_core::features::bootrepair::Refusal as RepairRefusal;
use toolbox_core::features::locales::Refusal as LocaleRefusal;
use toolbox_core::features::network::{Refusal as Driver, SwitchRefusal};
use toolbox_core::features::users::Refusal as AccountRefusal;
use toolbox_plan::{EntryId, GrubPicture, KernelParameter, MenuEntryId, PlymouthTheme};

use super::{
    account, boot_edit, driver, driver_switch, locale, membership, repair, switch_unknown,
    switch_unmet,
};

fn one_line(text: &str) {
    assert!(!text.contains('\n'), "{text}");
    assert!(!text.contains(';'), "{text}");
    assert!(!text.contains("see the window"), "{text}");
    assert!(
        text.chars()
            .next()
            .is_some_and(|first| !first.is_uppercase()),
        "starts lower-case: {text}"
    );
}

/// The enums name their own refusals, so a new one is read here without a
/// change to the test. A line may repeat between two kinds, as "busy" does.
/// `NeedsConfirm` asks for `--force` on a second line, so it is not here.
#[test]
fn every_refusal_has_its_own_english_line() {
    let module = "r8169".parse().unwrap();
    let boot = BootRefusal::iter()
        .map(BootEditError::Refused)
        .chain([BootEditError::OutOfRange]);

    let kinds: [Vec<String>; 7] = [
        RepairRefusal::iter()
            .map(|refusal| repair(refusal).into_owned())
            .collect(),
        AccountRefusal::iter()
            .map(|refusal| account(refusal).into_owned())
            .collect(),
        LocaleRefusal::iter()
            .map(|refusal| locale(refusal).into_owned())
            .collect(),
        Driver::iter()
            .map(|refusal| driver(refusal, &module))
            .collect(),
        SwitchRefusal::iter()
            .map(|refusal| driver_switch(refusal, &module))
            .collect(),
        boot.map(|problem| boot_edit(&problem, "x")).collect(),
        vec![
            switch_unknown().into_owned(),
            switch_unmet(&Requires::All(vec![EntryId::new("x").unwrap()])),
        ],
    ];

    for lines in kinds {
        for line in &lines {
            one_line(line);
        }

        let unique: BTreeSet<&String> = lines.iter().collect();
        assert_eq!(unique.len(), lines.len(), "{lines:?}");
    }
}

#[test]
fn a_system_on_a_disk_in_use_says_so() {
    assert_eq!(
        repair(RepairRefusal::InUse),
        "the running system uses this disk, so nothing is written to it"
    );
}

#[test]
fn the_last_admin_says_why_it_stays() {
    assert_eq!(
        account(AccountRefusal::LastAdmin),
        "this is the last administrator, \
         without one nobody could administer this system"
    );
}

#[test]
fn a_bad_boot_value_names_the_value() {
    let invalid = GrubPicture::new("/boot/../x.png").unwrap_err();
    let line = boot_edit(&BootEditError::Invalid(invalid), "/boot/../x.png");
    one_line(&line);
    assert_eq!(line, "`/boot/../x.png` is not a full path to a file");

    let theme = boot_edit(&BootEditError::Refused(BootRefusal::UnknownTheme), "spin");
    assert_eq!(theme, "`spin` is not an installed Plymouth theme");

    assert_eq!(
        boot_edit(&BootEditError::OutOfRange, "9000"),
        "`9000` is no number of seconds, 0 to 300, or -1 to wait for a key"
    );
}

#[test]
fn a_membership_names_the_account_it_keeps() {
    let line = membership(AccountRefusal::SystemGroup, "docker");

    one_line(&line);
    assert_eq!(
        line,
        "`docker`: this is a system group, installed programs rely on it"
    );
}

/// A relative path or a theme name with a path in it says what is wrong,
/// not which characters are refused.
#[test]
fn a_bad_start_of_a_boot_value_says_what_is_wrong() {
    let picture = GrubPicture::new("../../etc/passwd").unwrap_err();
    let theme = PlymouthTheme::new("../../etc").unwrap_err();

    assert_eq!(
        boot_edit(&BootEditError::Invalid(picture), "../../etc/passwd"),
        "`../../etc/passwd` is not a full path to a file"
    );
    assert_eq!(
        boot_edit(&BootEditError::Invalid(theme), "../../etc"),
        "`../../etc` must start with a letter or a digit"
    );

    let parameter = KernelParameter::new("=x").unwrap_err();
    let entry = MenuEntryId::new("-x").unwrap_err();

    assert_eq!(
        boot_edit(&BootEditError::Invalid(parameter), "=x"),
        "`=x` must start with a letter, a digit or one of `_.,:/@+%!~^[]`"
    );
    assert_eq!(
        boot_edit(&BootEditError::Invalid(entry), "-x"),
        "`-x` must not start with `-`"
    );
}
