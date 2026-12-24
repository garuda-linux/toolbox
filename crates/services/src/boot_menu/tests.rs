use toolbox_core::{Summary, SummaryCode};
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::testing::sdboot::{
    GARUDA_7_3_1_1_GARUDA_EFI_HEAD, GARUDA_7_3_1_1_GARUDA_FALLBACK_EFI_HEAD, uki,
};
use toolbox_plan::{GrubMenu, GrubPlatform, MenuEntryId, PackageName};
use toolbox_system::MenuRead;
use toolbox_system::pkexec::{HelperError, Refusal};

use super::Menu;

/// A used Garuda Mokka install, every UUID masked.
const GRUB_CFG: &str = toolbox_plan::testing::grub::INSTALLED_GRUB_CFG;
/// The Lima image with `linux-garuda` and `linux-lts`.
const LIMA_GRUB_CFG: &str = toolbox_plan::testing::grub::LIMA_GRUB_CFG;
const MASKED: &str = "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx";

fn known(config: &str) -> Menu {
    Menu::Read(MenuRead::Known(GrubMenu::for_platform(
        config,
        GrubPlatform::Efi,
    )))
}

#[test]
fn the_menu_states_have_no_entries_unless_known() {
    for menu in [
        Menu::NotAsked,
        Menu::Loading,
        Menu::Read(MenuRead::Missing),
        Menu::Read(MenuRead::Unknown(HelperError::Unreadable)),
        Menu::Read(MenuRead::Refused(Refusal::Dismissed)),
        Menu::Read(MenuRead::Refused(Refusal::HelperMissing)),
    ] {
        assert_eq!(menu.known(), None);
    }

    assert!(known(GRUB_CFG).known().is_some());
}

#[test]
fn a_kernel_names_its_menu_entry_once_the_menu_is_read() {
    let kernel = |name: &str| PackageName::new(name).unwrap();
    let installed = known(GRUB_CFG);
    let lima = known(LIMA_GRUB_CFG);

    let uuid = "cd2fff21-4bb7-40f3-a158-406f545e11e6";

    assert_eq!(Menu::NotAsked.kernel_entry(&kernel("linux-garuda")), None);
    assert_eq!(installed.kernel_entry(&kernel("linux-lts")), None);
    assert_eq!(
        installed.kernel_entry(&kernel("linux-garuda")),
        Some(
            format!("gnulinux-advanced-{MASKED}>gnulinux-linux-garuda-advanced-{MASKED}").as_str()
        )
    );
    assert_eq!(
        lima.kernel_entry(&kernel("linux-lts")),
        Some(format!("gnulinux-advanced-{uuid}>gnulinux-linux-lts-advanced-{uuid}").as_str())
    );
}

fn named(menu: &Menu, code: SummaryCode, id: &str) -> Vec<String> {
    let mut summary = Summary::of(code, id);
    menu.name_default(&mut summary);
    summary.values
}

#[test]
fn a_queued_default_is_named_by_the_title_of_its_entry() {
    let id = format!("gnulinux-simple-{MASKED}");
    let menu = known(GRUB_CFG);

    assert_eq!(
        named(&menu, SummaryCode::GrubDefault, &id),
        ["Garuda Linux"]
    );
    assert_eq!(
        named(&Menu::NotAsked, SummaryCode::GrubDefault, &id),
        [id.as_str()]
    );
    assert_eq!(named(&menu, SummaryCode::GrubDefault, "gone"), ["gone"]);
    assert_eq!(
        named(&menu, SummaryCode::GrubBackground, &id),
        [id.as_str()]
    );
}

#[test]
fn a_queued_first_entry_is_named_by_its_title_once_the_menu_is_read() {
    let named = |menu: &Menu| {
        let mut summary = Summary::plain(SummaryCode::GrubDefaultFirst);
        menu.name_default(&mut summary);
        summary
    };

    assert_eq!(
        named(&known(GRUB_CFG)),
        Summary::of(SummaryCode::GrubDefault, "Garuda Linux")
    );
    assert_eq!(
        named(&Menu::NotAsked),
        Summary::plain(SummaryCode::GrubDefaultFirst)
    );
}

/// The capture with its first entry a second time under another id.
#[test]
fn a_title_two_entries_share_does_not_name_a_queued_default() {
    let id = format!("gnulinux-simple-{MASKED}");
    let Menu::Read(MenuRead::Known(mut menu)) = known(GRUB_CFG) else {
        panic!("the capture is a menu");
    };

    let mut twin = menu.find(&id).unwrap().clone();
    twin.id = MenuEntryId::new("twin").unwrap();
    menu.entries.push(twin);

    let menu = Menu::Read(MenuRead::Known(menu));
    assert_eq!(named(&menu, SummaryCode::GrubDefault, &id), [id.as_str()]);
}

/// The fallback image has the title of the image it stands in for.
#[test]
fn a_queued_systemd_boot_default_is_named_by_its_title() {
    let image = uki("garuda-7.3.1-1-garuda.efi", GARUDA_7_3_1_1_GARUDA_EFI_HEAD);
    let fallback = uki(
        "garuda-7.3.1-1-garuda-fallback.efi",
        GARUDA_7_3_1_1_GARUDA_FALLBACK_EFI_HEAD,
    );

    let title = image.title.as_str().to_owned();
    let default = image.default_pattern();
    let menu = Menu::Read(MenuRead::SdBoot(SdBootMenu {
        entries: vec![fallback, image],
        ..SdBootMenu::default()
    }));

    assert_eq!(
        named(&menu, SummaryCode::LoaderDefault, default.as_str()),
        [title]
    );
}
