//! The pictures of what a page shows after a click: a tab, a dialog, a
//! menu or the details of an entry.

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use image::RgbaImage;
use toolbox_gui::App;

use super::{Capture, dialog, merges, review};
use crate::common::{open_tab, type_into};
use crate::system::step_until;

pub const ALL: [Capture; 13] = [
    Capture {
        name: "boot-parameters",
        render: boot_parameters,
    },
    Capture {
        name: "boot-repair-question",
        render: boot_repair_question,
    },
    Capture {
        name: "configs-review",
        render: review::of_a_longer_timeout,
    },
    Capture {
        name: "home-live",
        render: home_live,
    },
    Capture {
        name: "home-merge",
        render: merges::dialog_of_pacman_conf,
    },
    Capture {
        name: "locales-packs",
        render: locales_packs,
    },
    Capture {
        name: "maintenance-repairs",
        render: maintenance_repairs,
    },
    Capture {
        name: "network-drivers",
        render: network_drivers,
    },
    Capture {
        name: "network-tools",
        render: network_tools,
    },
    Capture {
        name: "packages-details",
        render: packages_details,
    },
    Capture {
        name: "services-menu",
        render: services_menu,
    },
    Capture {
        name: "users-add",
        render: users_add,
    },
    Capture {
        name: "users-groups",
        render: users_groups,
    },
];

/// Kept free under the last row of a page.
const BELOW: u32 = 24;

/// The page down to its last row, as most tabs fill a part of it alone.
fn page(harness: &mut Harness<'static, App>) -> RgbaImage {
    let whole = super::page(harness);
    let blank = |row: &u32| {
        let first = whole.get_pixel(0, *row);
        (0..whole.width()).all(|column| whole.get_pixel(column, *row) == first)
    };

    let below = (0..whole.height()).rev().take_while(blank).count();
    let height = whole
        .height()
        .saturating_sub(u32::try_from(below).unwrap_or_default())
        .saturating_add(BELOW)
        .min(whole.height());

    image::imageops::crop_imm(&whole, 0, 0, whole.width(), height).to_image()
}

fn boot_parameters(theme: Theme) -> RgbaImage {
    let mut fixture = crate::boot::app_on(theme);
    let harness = fixture.harness();
    crate::boot::open_boot(harness);
    harness.get_by_label("Choose GRUB theme").scroll_to_me();
    harness.run();
    page(harness)
}

fn boot_repair_question(theme: Theme) -> RgbaImage {
    let mut fixture = crate::bootrepair::live_on(theme);
    let harness = fixture.harness();
    crate::bootrepair::open(harness);
    harness
        .get_by_label("Reinstall the Boot Loader…")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Reinstall the Boot Loader…").click();
    let question = "The boot loader on the EFI system partition";
    step_until(harness, "the question", |harness| {
        harness
            .query_all_by_label_contains(question)
            .next()
            .is_some()
    });

    dialog(harness, "Reinstall the Boot Loader?")
}

fn home_live(theme: Theme) -> RgbaImage {
    let (mut harness, _runtime, _power) = crate::home::home_with_on(
        crate::home::host_with(|host| host.live_iso = true),
        crate::home::quiet(),
        crate::home::quiet_facts(),
        theme,
    );

    page(&mut harness)
}

fn locales_packs(theme: Theme) -> RgbaImage {
    let mut fixture = crate::locales::languages_on(theme);
    let harness = fixture.harness();
    harness
        .get_by_role_and_label(Role::Button, "Enable German (Germany)")
        .click();
    harness.run();
    open_tab(harness, "Language Packs");
    page(harness)
}

fn maintenance_repairs(theme: Theme) -> RgbaImage {
    let mut fixture = crate::maintenance::maintenance_on(theme);
    let harness = fixture.harness();
    open_tab(harness, "Repairs");
    page(harness)
}

fn network_tab(theme: Theme, tab: &str) -> RgbaImage {
    let mut fixture = crate::network::network_on(theme);
    let harness = fixture.harness();
    open_tab(harness, tab);
    page(harness)
}

fn network_drivers(theme: Theme) -> RgbaImage {
    network_tab(theme, "Drivers")
}

fn network_tools(theme: Theme) -> RgbaImage {
    network_tab(theme, "Tools")
}

fn packages_details(theme: Theme) -> RgbaImage {
    let mut fixture = crate::packages::app_with(theme, None, false);
    let harness = fixture.harness();
    crate::packages::open_package(harness, "gimp", "https://www.gimp.org/");
    page(harness)
}

fn services_menu(theme: Theme) -> RgbaImage {
    let (mut harness, _runtime) = crate::services::services_on(theme);
    harness.get_by_label("All 3").click();
    harness.run();
    crate::services::open_menu(&mut harness, "sshd.service");
    page(&mut harness)
}

fn users_add(theme: Theme) -> RgbaImage {
    let mut fixture = crate::users::users_on(theme);
    let harness = fixture.harness();
    harness.get_by_label("Add User…").click();
    harness.run();
    type_into(harness, "Full name", "Margaret Hamilton");
    harness.run();
    dialog(harness, "Add a User")
}

fn users_groups(theme: Theme) -> RgbaImage {
    let mut fixture = crate::users::users_on(theme);
    let harness = fixture.harness();
    open_user_groups(harness);
    dialog(harness, "Groups of ada")
}

fn open_user_groups(harness: &mut Harness<'static, App>) {
    harness.get_by_label("More actions for ada").click();
    harness.run();
    harness.get_by_label("Groups…").click();
    harness.run();
}
