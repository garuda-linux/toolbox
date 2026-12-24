use crate::{GroupName, HostName, LocaleName, MenuEntryId, PackageName, UnitName, UserName};

#[test]
fn an_account_name_with_a_wrong_start_names_the_rule() {
    assert_eq!(
        UserName::new("Bad User").unwrap_err().to_string(),
        "invalid user name `Bad User`: it must start with a lowercase letter or `_`"
    );
    assert_eq!(
        GroupName::new("1st").unwrap_err().to_string(),
        "invalid group name `1st`: it must start with a lowercase letter or `_`"
    );
}

/// A value of one refused character would only repeat itself as the start
/// it must not have, so every kind names the characters it may start with.
#[test]
fn a_wrong_start_names_the_characters_a_value_may_start_with() {
    assert_eq!(
        PackageName::new("ä").unwrap_err().to_string(),
        "invalid package name `ä`: it must start with a letter, a digit, `@`, `_` or `+`"
    );
    assert_eq!(
        UnitName::new("-a.service").unwrap_err().to_string(),
        "invalid unit name `-a.service`: it must start with a letter, a digit, `_` or `@`"
    );
    assert_eq!(
        LocaleName::new("1en_US").unwrap_err().to_string(),
        "invalid locale name `1en_US`: it must start with a letter"
    );
    assert_eq!(
        HostName::new("-x").unwrap_err().to_string(),
        "invalid host name or address `-x`: it must start with a letter, a digit or `:`"
    );
    assert_eq!(
        MenuEntryId::new("-x").unwrap_err().to_string(),
        "invalid boot menu entry `-x`: it must not start with `-`"
    );
}

#[test]
fn a_template_is_told_from_its_instances() {
    let template = |name: &str| UnitName::new(name).unwrap().is_template();

    assert!(template("getty@.service"));
    assert!(template("systemd-journald@.socket"));
    assert!(!template("getty@tty1.service"));
    assert!(!template("sshd.service"));
}
