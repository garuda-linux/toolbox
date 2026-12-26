use crate::testing::grub::adds;
use crate::{GrubSetting, GrubSettings, GrubTimeout};

/// `/etc/default/grub` of a used Garuda Mokka install.
const INSTALLED: &str = crate::testing::grub::INSTALLED_DEFAULT_GRUB;

fn replaced(config: &str, settings: Vec<GrubSetting>) -> Vec<String> {
    GrubSettings::new(settings)
        .unwrap()
        .replaced(config)
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn timeout(seconds: i64) -> GrubSetting {
    GrubSetting::Timeout(GrubTimeout::new(seconds).unwrap())
}

#[test]
fn a_value_set_since_the_change_was_queued_is_named() {
    let edited = INSTALLED.replacen("\nGRUB_TIMEOUT=5\n", "\nGRUB_TIMEOUT=9\n", 1);

    assert_ne!(edited, INSTALLED);
    assert_eq!(
        replaced(&edited, vec![timeout(7)]),
        ["GRUB_TIMEOUT=7 replaces 9"]
    );
}

#[test]
fn a_value_is_named_as_the_file_has_it() {
    assert_eq!(
        replaced(
            INSTALLED,
            vec![GrubSetting::KernelParameters(adds("splash"))]
        ),
        ["GRUB_CMDLINE_LINUX_DEFAULT=\"quiet loglevel=3 splash\" replaces 'quiet loglevel=3'"]
    );
    assert_eq!(
        replaced("GRUB_TIMEOUT=$MINE\n", vec![timeout(7)]),
        ["GRUB_TIMEOUT=7 replaces $MINE"],
        "only a shell knows the value"
    );
}

#[test]
fn a_variable_that_gets_commented_out_names_its_last_value() {
    let config = "GRUB_THEME=/a/theme.txt\nGRUB_THEME=/b/theme.txt\n";

    assert_eq!(
        replaced(config, vec![GrubSetting::Theme(None)]),
        ["GRUB_THEME is commented out, it was /b/theme.txt"]
    );
}

#[test]
fn nothing_is_named_that_was_unset_or_stays() {
    assert_eq!(replaced("", vec![timeout(7)]), [""; 0]);
    assert_eq!(replaced("GRUB_TIMEOUT='7'\n", vec![timeout(7)]), [""; 0]);
    assert_eq!(
        replaced("#GRUB_THEME=/a\n", vec![GrubSetting::Theme(None)]),
        [""; 0]
    );
}

#[test]
fn an_extended_value_is_named_with_every_line_of_it() {
    assert_eq!(
        replaced(
            "GRUB_TIMEOUT=3\nGRUB_TIMEOUT=5\nGRUB_TIMEOUT+=0\n",
            vec![timeout(7)]
        ),
        ["GRUB_TIMEOUT=7 replaces GRUB_TIMEOUT=5 GRUB_TIMEOUT+=0"]
    );
}
