mod background;
mod command_line;
mod switches;

use super::{
    DefaultEntry, GrubKey, GrubSetting, GrubSettings, GrubState, InvalidGrubSettingsError,
};
use crate::testing::grub::adds;
use crate::{
    GrubPicture, GrubThemeFile, GrubTimeout, KernelParameter, KernelParameters, MenuEntryId, Toggle,
};

/// `/etc/default/grub` of the Garuda Lima image, close to GRUB's stock file.
const LIMA: &str = crate::testing::grub::LIMA_DEFAULT_GRUB;
/// `/etc/default/grub` of a used Garuda Mokka install.
const INSTALLED: &str = crate::testing::grub::INSTALLED_DEFAULT_GRUB;
const LIMA_THEME: &str = "/usr/share/grub/themes/garuda/theme.txt";
const INSTALLED_THEME: &str = "/usr/share/grub/themes/catppuccin-mocha/theme.txt";

fn parameters(words: &str) -> KernelParameters {
    KernelParameters::parse(words).unwrap()
}

fn timeout(seconds: i64) -> GrubSetting {
    GrubSetting::Timeout(GrubTimeout::new(seconds).unwrap())
}

fn entry(id: &str) -> GrubSetting {
    GrubSetting::Default(DefaultEntry::Entry(MenuEntryId::new(id).unwrap()))
}

fn changed_lines(before: &str, after: &str) -> Vec<String> {
    assert_eq!(before.lines().count(), after.lines().count());

    before
        .lines()
        .zip(after.lines())
        .filter(|(old, new)| old != new)
        .map(|(_, new)| new.to_owned())
        .collect()
}

#[test]
fn the_lima_file_reads_with_its_theme_and_os_prober() {
    assert_eq!(
        GrubState::read(LIMA),
        GrubState {
            default: Ok(DefaultEntry::Entry(MenuEntryId::new("0").unwrap())),
            timeout: GrubTimeout::new(5).ok(),
            kernel_parameters: Ok(parameters("loglevel=3 quiet")),
            submenus: Toggle::On,
            save_default: Toggle::Off,
            os_prober: Toggle::On,
            background: None,
            menu_picture: None,
            theme: Some(Ok(GrubThemeFile::new(LIMA_THEME).unwrap())),
        }
    );
}

#[test]
fn the_installed_file_reads_with_its_single_quoted_command_line() {
    let state = GrubState::read(INSTALLED);

    assert_eq!(
        state.default,
        Ok(DefaultEntry::Entry(MenuEntryId::new("0").unwrap()))
    );
    assert_eq!(
        state.theme,
        Some(Ok(GrubThemeFile::new(INSTALLED_THEME).unwrap()))
    );
    assert_eq!(
        state.kernel_parameters.as_ref().map(ToString::to_string),
        Ok("quiet loglevel=3".to_owned())
    );
    assert_eq!(state.os_prober, Toggle::On);
    assert_eq!(state.submenus, Toggle::On);
    assert!(state.kernel_parameters.as_ref().unwrap().contains("quiet"));
    assert!(!state.kernel_parameters.as_ref().unwrap().contains("splash"));
}

#[test]
fn an_empty_file_reads_as_grubs_defaults() {
    let state = GrubState::read("");

    assert_eq!(
        state.default,
        Ok(DefaultEntry::Entry(MenuEntryId::new("0").unwrap()))
    );
    assert_eq!(state.timeout, GrubTimeout::new(5).ok());
    assert_eq!(state.kernel_parameters, Ok(KernelParameters::default()));
    assert!(state.submenus.is_on() && !state.save_default.is_on() && !state.os_prober.is_on());
}

#[test]
fn a_command_line_with_quotes_is_not_taken_apart() {
    let state = GrubState::read("GRUB_CMDLINE_LINUX_DEFAULT='quiet acpi_osi=\"Windows 2015\"'\n");

    assert_eq!(
        state.kernel_parameters,
        Err(toolbox_text::plain("quiet acpi_osi=\"Windows 2015\""))
    );
    assert_eq!(GrubState::read("GRUB_TIMEOUT=soon\n").timeout, None);
    assert_eq!(
        GrubState::read("GRUB_TIMEOUT=-5\n").timeout,
        Some(GrubTimeout::WaitForKey)
    );
    assert_eq!(
        GrubState::read("GRUB_TIMEOUT=500\n").timeout,
        GrubTimeout::new(300).ok()
    );
}

#[test]
fn settings_write_their_variables_and_values() {
    let cases = [
        (
            GrubSetting::Default(DefaultEntry::Saved),
            "GRUB_DEFAULT",
            Some("saved"),
        ),
        (entry("a>b"), "GRUB_DEFAULT", Some("a>b")),
        (timeout(0), "GRUB_TIMEOUT", Some("0")),
        (
            GrubSetting::KernelParameters(adds("quiet  splash")),
            "GRUB_CMDLINE_LINUX_DEFAULT",
            Some("quiet splash"),
        ),
        (
            GrubSetting::Submenus(Toggle::Off),
            "GRUB_DISABLE_SUBMENU",
            Some("y"),
        ),
        (
            GrubSetting::Submenus(Toggle::On),
            "GRUB_DISABLE_SUBMENU",
            Some("n"),
        ),
        (
            GrubSetting::SaveDefault(Toggle::On),
            "GRUB_SAVEDEFAULT",
            Some("true"),
        ),
        (
            GrubSetting::SaveDefault(Toggle::Off),
            "GRUB_SAVEDEFAULT",
            Some("false"),
        ),
        (
            GrubSetting::OsProber(Toggle::On),
            "GRUB_DISABLE_OS_PROBER",
            Some("false"),
        ),
        (
            GrubSetting::OsProber(Toggle::Off),
            "GRUB_DISABLE_OS_PROBER",
            Some("true"),
        ),
        (GrubSetting::Background(None), "GRUB_BACKGROUND", None),
        (
            GrubSetting::Theme(Some(GrubThemeFile::new("/t/theme.txt").unwrap())),
            "GRUB_THEME",
            Some("/t/theme.txt"),
        ),
    ];

    for (setting, variable, value) in cases {
        assert_eq!(setting.key().variable(), variable);
        assert_eq!(setting.value("").unwrap().as_deref(), value, "{setting:?}");
    }
}

#[test]
fn a_setting_changes_its_line_and_is_met_afterwards() {
    let settings = [
        entry("gnulinux-advanced-1>gnulinux-linux-lts-1"),
        timeout(12),
        GrubSetting::KernelParameters(adds("quiet splash mitigations=off")),
        GrubSetting::Submenus(Toggle::Off),
        GrubSetting::SaveDefault(Toggle::On),
        GrubSetting::OsProber(Toggle::Off),
        GrubSetting::Background(Some(GrubPicture::new("/usr/share/my-wall.png").unwrap())),
        GrubSetting::Theme(Some(
            GrubThemeFile::new("/usr/share/grub/themes/x/theme.txt").unwrap(),
        )),
    ];

    for setting in settings {
        assert!(!setting.is_met_by(&GrubState::read(LIMA)), "{setting:?}");

        let after = setting.apply(LIMA).unwrap();

        assert_eq!(changed_lines(LIMA, &after).len(), 1, "{setting:?}");
        assert!(setting.is_met_by(&GrubState::read(&after)), "{setting:?}");
        assert_eq!(setting.apply(&after).unwrap(), after);
    }
}

#[test]
fn what_the_file_or_grubs_default_already_says_is_met() {
    let state = GrubState::read(LIMA);

    for setting in [
        entry("0"),
        timeout(5),
        GrubSetting::KernelParameters(adds("loglevel=3 quiet")),
        GrubSetting::Submenus(Toggle::On),
        GrubSetting::SaveDefault(Toggle::Off),
        GrubSetting::OsProber(Toggle::On),
        GrubSetting::Background(None),
        GrubSetting::Theme(Some(GrubThemeFile::new(LIMA_THEME).unwrap())),
    ] {
        assert!(setting.is_met_by(&state), "{setting:?}");
    }
}

#[test]
fn clearing_the_theme_comments_it_out() {
    let after = GrubSetting::Theme(None).apply(INSTALLED).unwrap();

    assert_eq!(
        changed_lines(INSTALLED, &after),
        [format!("#GRUB_THEME=\"{INSTALLED_THEME}\"")]
    );
    assert_eq!(GrubState::read(&after).theme, None);
}

#[test]
fn several_settings_are_one_edit_with_the_rest_untouched() {
    let settings = GrubSettings::new(vec![
        GrubSetting::Default(DefaultEntry::Saved),
        GrubSetting::SaveDefault(Toggle::On),
        timeout(3),
    ])
    .unwrap();

    let after = settings.apply(INSTALLED).unwrap();

    assert_eq!(
        changed_lines(INSTALLED, &after),
        [
            "GRUB_DEFAULT=saved",
            "GRUB_TIMEOUT=3",
            "GRUB_SAVEDEFAULT=true"
        ]
    );
    assert_eq!(
        settings.to_string(),
        "GRUB_DEFAULT=saved, GRUB_SAVEDEFAULT=true, GRUB_TIMEOUT=3"
    );
}

#[test]
fn a_list_must_set_something_and_no_variable_twice() {
    assert_eq!(
        GrubSettings::new(Vec::new()).unwrap_err(),
        InvalidGrubSettingsError::Empty
    );
    assert_eq!(
        GrubSettings::new(vec![timeout(1), timeout(2)]).unwrap_err(),
        InvalidGrubSettingsError::Repeated("GRUB_TIMEOUT")
    );
    serde_json::from_str::<GrubSettings>("[]").unwrap_err();
    serde_json::from_str::<GrubSettings>(
        r#"[{"key":"timeout","value":1},{"key":"timeout","value":2}]"#,
    )
    .unwrap_err();
}

#[test]
fn settings_round_trip_through_json_and_check_their_values() {
    let setting = GrubSetting::KernelParameters(adds("quiet splash"));
    let json = serde_json::to_string(&setting).unwrap();

    assert_eq!(
        json,
        r#"{"key":"kernel-parameters","value":{"add":["quiet","splash"],"remove":[]}}"#
    );
    assert_eq!(serde_json::from_str::<GrubSetting>(&json).unwrap(), setting);
    assert_eq!(
        serde_json::to_string(&GrubSetting::Default(DefaultEntry::Saved)).unwrap(),
        r#"{"key":"default","value":"saved"}"#
    );
    assert_eq!(
        serde_json::to_string(&entry("a>b")).unwrap(),
        r#"{"key":"default","value":{"entry":"a>b"}}"#
    );
    assert_eq!(
        serde_json::to_string(&GrubSetting::Background(None)).unwrap(),
        r#"{"key":"background","value":null}"#
    );

    for hostile in [
        r#"{"key":"timeout","value":301}"#,
        r#"{"key":"timeout","value":-2}"#,
        r#"{"key":"kernel-parameters","value":{"add":["quiet\" ; reboot ; \""],"remove":[]}}"#,
        r#"{"key":"kernel-parameters","value":{"add":[],"remove":["a b"]}}"#,
        r#"{"key":"default","value":{"entry":"$(reboot)"}}"#,
        r#"{"key":"background","value":"/etc/../a.png"}"#,
        r#"{"key":"theme","value":"/a\nGRUB_DEFAULT=x/theme.txt"}"#,
        r#"{"key":"GRUB_PRELOAD_MODULES","value":"x"}"#,
    ] {
        serde_json::from_str::<GrubSetting>(hostile).unwrap_err();
    }
}

#[test]
fn the_parameter_list_adds_once_removes_all_and_is_bounded() {
    let quiet = parameters("quiet splash quiet");
    let splash = KernelParameter::new("splash").unwrap();

    assert_eq!(quiet.clone().with(splash).unwrap(), quiet);
    assert_eq!(quiet.clone().without("quiet").to_string(), "splash");
    assert_eq!(
        quiet
            .with(KernelParameter::new("nowatchdog").unwrap())
            .unwrap()
            .to_string(),
        "quiet splash quiet nowatchdog"
    );

    let many: Vec<String> = (0_u32..129_u32)
        .map(|number| format!("p{number}"))
        .collect();

    assert_eq!(KernelParameters::parse(&many.join(" ")), None);
    assert!(KernelParameters::parse(&many[..128].join(" ")).is_some());
    assert_eq!(KernelParameters::parse("a \"b c\""), None);
}

#[test]
fn the_parameter_list_holds_at_most_1024_bytes_joined() {
    let values = [255, 255, 255, 254]
        .map(|length| "a".repeat(length))
        .join(" ");

    let fits = format!("{values} b");

    assert_eq!(fits.len(), 1024);
    assert_eq!(parameters(&fits).to_string(), fits);
    assert_eq!(KernelParameters::parse(&format!("{fits}c")), None);
    parameters(&fits)
        .with(KernelParameter::new("d").unwrap())
        .unwrap_err();
}

#[test]
fn keys_have_stable_ids() {
    let all = [
        GrubKey::Default,
        GrubKey::Timeout,
        GrubKey::KernelParameters,
        GrubKey::Submenus,
        GrubKey::SaveDefault,
        GrubKey::OsProber,
        GrubKey::Background,
        GrubKey::Theme,
    ];

    assert_eq!(
        all.map(<&str>::from),
        [
            "default",
            "timeout",
            "kernel-parameters",
            "submenus",
            "save-default",
            "os-prober",
            "background",
            "theme"
        ]
    );

    for key in all {
        assert_eq!(
            serde_json::to_string(&key).unwrap(),
            format!("\"{}\"", key.into_str())
        );
    }
}

#[test]
fn the_review_names_an_unset_variable_with_a_hash() {
    let settings = GrubSettings::new(vec![GrubSetting::Theme(None), timeout(3)]).unwrap();

    assert_eq!(settings.to_string(), "#GRUB_THEME, GRUB_TIMEOUT=3");
}

#[test]
fn a_default_entry_shows_as_written() {
    assert_eq!(DefaultEntry::Saved.to_string(), "saved");
    assert_eq!(
        DefaultEntry::Entry(MenuEntryId::new("gnulinux-a>gnulinux-b").unwrap()).to_string(),
        "gnulinux-a>gnulinux-b"
    );
}
