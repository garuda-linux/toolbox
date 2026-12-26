use super::{InvalidLoaderChangeError, LoaderChange, LoaderSetting};
use crate::sdboot::{LoaderEntry, LoaderSettings, LoaderTimeout};
use crate::testing::sdboot::{section, uki};
use crate::{LoaderDefault, Toggle};

/// `/efi/loader/loader.conf` of the Garuda Lima image, and the lines
/// garuda-common-settings' config agent rule appends to it.
const IMAGE: &str = crate::testing::sdboot::LOADER_CONF;
const COMMON_SETTINGS: &str = "auto-firmware yes\nauto-reboot yes\nauto-poweroff yes\n";

const UKI: &[u8] = crate::testing::sdboot::GARUDA_7_3_1_1_GARUDA_EFI_HEAD;
const FALLBACK: &[u8] = crate::testing::sdboot::GARUDA_7_3_1_1_GARUDA_FALLBACK_EFI_HEAD;

fn change(settings: Vec<LoaderSetting>) -> LoaderChange {
    LoaderChange::new(settings).unwrap()
}

#[test]
fn the_images_commented_timeout_is_switched_on_in_its_place() {
    let wanted = change(vec![LoaderSetting::Timeout(Some(LoaderTimeout::Seconds(
        5,
    )))]);

    assert_eq!(wanted.apply(IMAGE), "timeout 5\n#console-mode keep\n");
}

#[test]
fn a_setting_the_file_never_names_is_added_at_the_end() {
    let wanted = change(vec![LoaderSetting::Editor(Some(Toggle::Off))]);

    assert_eq!(wanted.apply(IMAGE), format!("{IMAGE}editor no\n"));
}

/// The image with garuda-common-settings' lines: only the changed one
/// differs, the others stay as the config agent wrote them.
#[test]
fn every_other_line_stays_byte_for_byte() {
    let file = format!("{IMAGE}{COMMON_SETTINGS}");
    let wanted = change(vec![LoaderSetting::AutoFirmware(Some(Toggle::Off))]);

    assert_eq!(
        wanted.apply(&file),
        format!("{IMAGE}auto-firmware no\nauto-reboot yes\nauto-poweroff yes\n")
    );
}

/// Back to systemd-boot's own default: the line stays as a comment, as
/// `/etc/default/grub` keeps an unset variable.
#[test]
fn an_unset_setting_is_commented_out() {
    let file = format!("{IMAGE}{COMMON_SETTINGS}");
    let wanted = change(vec![LoaderSetting::AutoFirmware(None)]);

    assert_eq!(
        wanted.apply(&file),
        format!("{IMAGE}#auto-firmware yes\nauto-reboot yes\nauto-poweroff yes\n")
    );
}

#[test]
fn the_written_file_reads_back_as_the_wanted_settings() {
    let wanted = change(vec![
        LoaderSetting::Timeout(Some(LoaderTimeout::MenuForce)),
        LoaderSetting::Default(Some(LoaderDefault::new("@saved").unwrap())),
        LoaderSetting::AutoEntries(Some(Toggle::On)),
    ]);

    let written = LoaderSettings::parse(&wanted.apply(IMAGE));

    assert!(wanted.0.iter().all(|setting| setting.is_met_by(&written)));
    assert_eq!(written.timeout, Some(LoaderTimeout::MenuForce));
}

#[test]
fn a_change_names_each_setting_once() {
    assert_eq!(
        LoaderChange::new(Vec::new()).unwrap_err(),
        InvalidLoaderChangeError::Empty
    );
    assert_eq!(
        LoaderChange::new(vec![
            LoaderSetting::Editor(Some(Toggle::On)),
            LoaderSetting::Editor(None),
        ])
        .unwrap_err(),
        InvalidLoaderChangeError::Repeated("editor")
    );
}

/// The image's UKIs: a default that names the kernel's flavour, not its
/// version, still finds the kernel after the next update.
#[test]
fn a_ukis_default_follows_its_kernel_through_updates() {
    let normal = uki("garuda-7.3.1-1-garuda.efi", UKI);
    let fallback = uki("garuda-7.3.1-1-garuda-fallback.efi", FALLBACK);

    assert_eq!(normal.default_pattern().as_str(), "garuda-*-garuda.efi");
    assert_eq!(
        fallback.default_pattern().as_str(),
        "garuda-*-garuda-fallback.efi"
    );
}

/// The image's UKI without its `.uname`: without the kernel release the
/// version cannot be told apart, so the default names the entry itself.
#[test]
fn an_entry_without_a_kernel_release_is_named_exactly() {
    let bare =
        LoaderEntry::uki("garuda-7.3.1-1-garuda.efi", &section(UKI, ".osrel"), None).unwrap();

    assert_eq!(bare.default_pattern().as_str(), "garuda-7.3.1-1-garuda.efi");
}

/// The helper and the saved queue read a switch as `true`, `false` or `null`.
#[test]
fn a_switch_keeps_its_boolean_or_null_wire_form() {
    assert_eq!(
        serde_json::to_string(&LoaderSetting::Editor(Some(Toggle::On))).unwrap(),
        r#"{"key":"editor","value":true}"#
    );
    assert_eq!(
        serde_json::to_string(&LoaderSetting::AutoFirmware(None)).unwrap(),
        r#"{"key":"auto-firmware","value":null}"#
    );
    assert_eq!(
        serde_json::from_str::<LoaderSetting>(r#"{"key":"auto-entries","value":false}"#).unwrap(),
        LoaderSetting::AutoEntries(Some(Toggle::Off))
    );

    let settings = LoaderSettings {
        editor: Some(Toggle::On),
        auto_firmware: Some(Toggle::Off),
        ..LoaderSettings::default()
    };

    assert_eq!(
        serde_json::to_string(&settings).unwrap(),
        r#"{"timeout":null,"default":null,"editor":true,"auto_entries":null,"auto_firmware":false}"#
    );
    assert_eq!(
        serde_json::from_str::<LoaderSettings>(r#"{"editor":true,"auto_firmware":false}"#).unwrap(),
        settings
    );
}

/// Edit: comments put before the image's `#timeout 3`.
#[test]
fn a_comment_sentence_that_starts_with_a_setting_stays() {
    let prose = "# default entry, see loader.conf(5)\n# timeout 3 is too short\n# editor settings\n#auto-entries\n";
    let file = format!("{prose}{IMAGE}");
    let wanted = change(vec![
        LoaderSetting::Default(Some(LoaderDefault::new("arch.conf").unwrap())),
        LoaderSetting::Timeout(Some(LoaderTimeout::Seconds(5))),
        LoaderSetting::Editor(Some(Toggle::Off)),
        LoaderSetting::AutoEntries(Some(Toggle::Off)),
    ]);

    assert_eq!(
        wanted.apply(&file),
        format!(
            "{prose}timeout 5\n#console-mode keep\ndefault arch.conf\neditor no\nauto-entries no\n"
        )
    );
}

#[test]
fn a_setting_commented_out_with_a_note_is_switched_on_in_its_place() {
    let wanted = change(vec![LoaderSetting::Editor(Some(Toggle::Off))]);

    assert_eq!(
        wanted.apply("  # editor yes  # why\n#console-mode keep\n"),
        "editor no\n#console-mode keep\n"
    );
}

#[test]
fn a_setting_the_app_commented_out_is_found_again() {
    for on in [
        LoaderSetting::Timeout(Some(LoaderTimeout::MenuForce)),
        LoaderSetting::Default(Some(LoaderDefault::new("@saved").unwrap())),
        LoaderSetting::Default(Some(LoaderDefault::new("garuda-*-garuda.efi").unwrap())),
        LoaderSetting::AutoEntries(Some(Toggle::On)),
    ] {
        let off = match &on {
            LoaderSetting::Timeout(_) => LoaderSetting::Timeout(None),
            LoaderSetting::Default(_) => LoaderSetting::Default(None),
            LoaderSetting::Editor(_) => LoaderSetting::Editor(None),
            LoaderSetting::AutoEntries(_) => LoaderSetting::AutoEntries(None),
            LoaderSetting::AutoFirmware(_) => LoaderSetting::AutoFirmware(None),
        };

        let written = change(vec![on.clone()]).apply(COMMON_SETTINGS);
        let commented = change(vec![off]).apply(&written);

        assert_ne!(commented, written);
        assert_eq!(change(vec![on]).apply(&commented), written);
    }
}
