use toolbox_cli::args::BootKey;
use toolbox_plan::sdboot::{LoaderSetting, LoaderSettings, LoaderTimeout, SdBootMenu};
use toolbox_plan::testing::sdboot::uki;
use toolbox_plan::{KernelRelease, LoaderDefault, PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::boot::{CmdlineSource, KernelCmdline, SdBootKernel};
use toolbox_state::kernels::KernelReleases;

use super::{default_kernel, is_kernel_key, loader_setting, queue, rows, view};
use crate::change::Refused;

/// Files of the Garuda Lima image.
const LOADER_CONF: &str = toolbox_plan::testing::sdboot::LOADER_CONF;
const KERNEL_CMDLINE: &str = toolbox_state::testing::boot::KERNEL_CMDLINE;
/// `/proc/cmdline` of the Garuda live ISO.
const LIVE_CMDLINE: &str = toolbox_plan::testing::host::LIVE_PROC_CMDLINE;
const UKI: &[u8] = toolbox_plan::testing::sdboot::GARUDA_7_3_1_1_GARUDA_EFI_HEAD;
const FALLBACK: &[u8] = toolbox_plan::testing::sdboot::GARUDA_7_3_1_1_GARUDA_FALLBACK_EFI_HEAD;

fn image_menu(conf: &str) -> SdBootMenu {
    SdBootMenu {
        settings: LoaderSettings::parse(conf),
        entries: vec![
            uki("garuda-7.3.1-1-garuda-fallback.efi", FALLBACK),
            uki("garuda-7.3.1-1-garuda.efi", UKI),
        ],
        ..SdBootMenu::default()
    }
}

fn kernel(line: &str) -> SdBootKernel {
    SdBootKernel {
        cmdline: KernelCmdline::read(line, CmdlineSource::KernelFile),
        theme: None,
    }
}

#[test]
fn the_images_menu_shows_systemd_boots_defaults_and_its_command_line() {
    let shown = serde_json::to_value(view(
        &image_menu(LOADER_CONF),
        Some(&kernel(KERNEL_CMDLINE)),
    ))
    .unwrap();

    assert_eq!(shown["loader"], "systemd-boot");
    assert!(
        shown["timeout"].is_null() && shown["default"].is_null(),
        "{shown}"
    );
    assert_eq!(shown["parameters"][5], "console=tty0");
    assert!(shown["plymouth"].is_null(), "{shown}");
}

#[test]
fn the_live_command_line_shows_word_by_word() {
    let shown = view(&image_menu(LOADER_CONF), Some(&kernel(LIVE_CMDLINE)));

    assert_eq!(
        shown.parameters.unwrap()[0],
        "initrd=\\garuda\\amd-ucode.img"
    );
}

#[test]
fn the_switches_and_plymouth_are_no_loader_conf_settings() {
    for key in [
        BootKey::Quiet,
        BootKey::Splash,
        BootKey::MitigationsOff,
        BootKey::Sysrq,
        BootKey::Plymouth,
    ] {
        assert!(is_kernel_key(key), "{key:?}");
        loader_setting(key, "on", &image_menu(LOADER_CONF)).unwrap_err();
    }

    assert!(!is_kernel_key(BootKey::Editor));
}

/// The image's `loader.conf` with its commented timeout switched on.
#[test]
fn a_set_timeout_is_shown_as_loader_conf_spells_it() {
    let conf = LOADER_CONF.replace("#timeout", "timeout");

    let view = view(&image_menu(&conf), None);

    assert_eq!(view.timeout, Some(LoaderTimeout::Seconds(3)));
    assert_eq!(serde_json::to_value(&view).unwrap()["timeout"], "3");
}

#[test]
fn both_ukis_of_the_image_can_be_the_default() {
    let shown: Vec<(String, String)> = rows(&image_menu(LOADER_CONF))
        .into_iter()
        .map(|row| (row.entry.as_str().to_owned(), row.title.into_string()))
        .collect();

    assert_eq!(
        shown,
        [
            (
                "garuda-7.3.1-1-garuda-fallback.efi".to_owned(),
                "Garuda Linux (fallback initramfs)".to_owned()
            ),
            (
                "garuda-7.3.1-1-garuda.efi".to_owned(),
                "Garuda Linux".to_owned()
            ),
        ]
    );
}

/// The image's kernel picked by its id: the default follows the kernel
/// through updates instead of naming this one version.
#[test]
fn a_picked_kernel_becomes_a_default_that_survives_updates() {
    let setting = loader_setting(
        BootKey::Default,
        "garuda-7.3.1-1-garuda.efi",
        &image_menu(LOADER_CONF),
    )
    .unwrap();

    assert_eq!(
        setting,
        LoaderSetting::Default(Some(LoaderDefault::new("garuda-*-garuda.efi").unwrap()))
    );
}

#[test]
fn the_words_of_the_menu_settings_are_taken() {
    let menu = image_menu(LOADER_CONF);
    let set = |key, value| loader_setting(key, value, &menu).unwrap();

    assert_eq!(
        set(BootKey::Timeout, "menu-force"),
        LoaderSetting::Timeout(Some(LoaderTimeout::MenuForce))
    );
    assert_eq!(set(BootKey::Timeout, "none"), LoaderSetting::Timeout(None));
    assert_eq!(
        set(BootKey::Remember, "on"),
        LoaderSetting::Default(Some(LoaderDefault::new("@saved").unwrap()))
    );
    assert_eq!(
        set(BootKey::Editor, "off"),
        LoaderSetting::Editor(Some(Toggle::Off))
    );
    assert_eq!(
        set(BootKey::AutoFirmware, "none"),
        LoaderSetting::AutoFirmware(None)
    );
}

#[test]
fn an_entry_the_menu_lacks_and_grubs_own_settings_are_refused() {
    let menu = image_menu(LOADER_CONF);

    let refused = |key, value| loader_setting(key, value, &menu).unwrap_err();

    assert!(matches!(
        refused(BootKey::Default, "garuda-6.1.0-1-lts.efi"),
        Refused::Unknown(_)
    ));
    assert!(matches!(refused(BootKey::Submenus, "on"), Refused::Rule(_)));
    for value in ["301", "menu-disabled"] {
        assert!(matches!(
            refused(BootKey::Timeout, value),
            Refused::Usage(_)
        ));
    }

    assert!(matches!(refused(BootKey::Editor, "yes"), Refused::Usage(_)));
}

/// The releases of the Lima image's kernels, from `pacman -Qo` of their
/// module folders.
fn releases() -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(KernelReleases(
        [
            ("linux-garuda", "7.3.1-1-garuda"),
            ("linux-lts", "6.18.60-1-lts"),
        ]
        .into_iter()
        .map(|(kernel, release)| {
            (
                PackageName::new(kernel).unwrap(),
                KernelRelease::new(release).unwrap(),
            )
        })
        .collect(),
    ));
    snapshot
}

#[test]
fn a_kernels_default_names_its_flavour_so_updates_keep_it() {
    let setting = default_kernel(
        &PackageName::new("linux-garuda").unwrap(),
        &image_menu(LOADER_CONF),
        &releases(),
    )
    .unwrap();

    assert_eq!(
        setting,
        LoaderSetting::Default(Some(LoaderDefault::new("garuda-*-garuda.efi").unwrap()))
    );
}

/// linux-lts is installed, but the image has no UKI of it.
#[test]
fn a_kernel_without_an_image_is_refused() {
    let refused = default_kernel(
        &PackageName::new("linux-lts").unwrap(),
        &image_menu(LOADER_CONF),
        &releases(),
    )
    .unwrap_err();

    assert!(
        matches!(&refused, Refused::Unknown(text) if text.starts_with("systemd-boot has no image of `linux-lts`")),
        "{refused:?}"
    );
}

/// Scripts read the switches as `true`, `false` or `null` in JSON.
#[test]
fn the_loader_switches_keep_their_boolean_or_null_json() {
    let view = super::SdBootView {
        loader: "systemd-boot",
        timeout: None,
        default: None,
        editor: Some(Toggle::Off),
        auto_entries: None,
        auto_firmware: Some(Toggle::On),
        parameters: None,
        plymouth: None,
    };

    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"loader":"systemd-boot","timeout":null,"default":null,"editor":false,"auto_entries":null,"auto_firmware":true,"parameters":null,"plymouth":null}"#
    );
}

/// The image's `loader.conf` with the last entry remembered.
fn remembering() -> SdBootMenu {
    image_menu(&format!("{LOADER_CONF}\ndefault @saved\n"))
}

#[test]
fn a_kernels_default_is_refused_while_the_last_entry_is_remembered() {
    let menu = remembering();
    let kernel = PackageName::new("linux-garuda").unwrap();

    let refused = default_kernel(&kernel, &menu, &releases())
        .and_then(|setting| queue(setting, &menu, &releases()))
        .unwrap_err();

    assert!(
        matches!(&refused, Refused::Rule(text) if text.contains("`boot set remember off`")),
        "{refused:?}"
    );
}

#[test]
fn remember_off_and_default_none_are_taken_while_it_is_on() {
    let menu = remembering();

    for (setting, value) in [(BootKey::Remember, "off"), (BootKey::Default, "none")] {
        let setting = loader_setting(setting, value, &menu).unwrap();
        drop(queue(setting, &menu, &Snapshot::default()).unwrap());
    }
}
