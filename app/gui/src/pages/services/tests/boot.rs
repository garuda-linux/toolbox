use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::ChangeSet;
use toolbox_core::features::services::Shown;
use toolbox_plan::{Toggle, UnitScope};
use toolbox_state::services::FileState;

use super::{ServicesPage, loaded, sshd, sshd_listed, unit};
use crate::command::{Command, ServiceCommand};
use crate::page_service::{PageService as _, Services};
use crate::testing::PageFixture;
use crate::units::{UnitListing, UnitLists, Units};

/// One caption names the whole switch column, so no row repeats it.
#[test]
fn one_caption_above_the_switches_says_they_start_units_at_boot() {
    let avahi = unit("avahi-daemon.service", "Avahi", FileState::Enabled);
    let mut harness = loaded(vec![avahi, sshd()]).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.run();

    assert_eq!(harness.query_all_by_label("At boot").count(), 1);

    let caption = harness.get_by_label("At boot").rect();
    let switch = harness
        .get_by_role_and_label(Role::CheckBox, "Start avahi-daemon.service at boot")
        .rect();

    assert!(caption.bottom() <= switch.top(), "{caption:?} {switch:?}");

    // The words are centred on the track, one pixel of rounding apart.
    assert!(
        (caption.center().x - switch.center().x).abs() < 1.5
            || (caption.right() - switch.right()).abs() < 1.5,
        "the caption heads the switch column: {caption:?} {switch:?}"
    );
}

#[test]
fn the_menu_comes_before_the_switch_as_in_the_app_catalog() {
    let mut harness = sshd_listed().harness(ServicesPage::default());
    harness.run();

    let menu = harness.get_by_label("Actions for sshd.service").rect();
    let switch = harness
        .get_by_role_and_label(Role::CheckBox, "Start sshd.service at boot")
        .rect();

    assert!(
        menu.right() <= switch.left(),
        "menu {menu:?} switch {switch:?}"
    );
}

#[test]
fn start_rests_on_a_running_unit() {
    let mut harness = sshd_listed().harness(ServicesPage::default());
    harness.run();

    harness.get_by_label("Actions for sshd.service").click();
    harness.run();

    let start = harness.get_by_role_and_label(Role::MenuItem, "Start");
    assert!(start.accesskit_node().is_disabled());
    let stop = harness.get_by_role_and_label(Role::MenuItem, "Stop");
    assert!(!stop.accesskit_node().is_disabled());
}

#[test]
fn stop_rests_on_a_stopped_unit() {
    let stopped = unit("cups.service", "CUPS", FileState::Enabled);
    let mut harness = loaded(vec![stopped]).harness(ServicesPage::default());

    harness.state_mut().page.filter.shown = Shown::All;

    harness.run();

    harness.get_by_label("Actions for cups.service").click();
    harness.run();

    let stop = harness.get_by_role_and_label(Role::MenuItem, "Stop");
    assert!(stop.accesskit_node().is_disabled());
}

/// The file tag's meaning shows for the focused row too, not only under
/// the pointer.
#[test]
fn a_focused_row_says_what_its_file_tag_means() {
    let journal = unit("systemd-journald.service", "Journal", FileState::Static);
    let mut harness = loaded(vec![journal]).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.run();

    let hint = "Cannot be enabled. It starts when another service or the system needs it.";
    assert!(harness.query_by_label(hint).is_none());

    harness
        .query_all_by_role(Role::ListItem)
        .next()
        .expect("the row")
        .focus();
    harness.run();

    assert!(harness.query_by_label(hint).is_some());
}

pub(super) fn wished(fixture: &mut PageFixture, command: impl Into<Command>) -> Option<ChangeSet> {
    let Command::App(command) = command.into() else {
        panic!("the page sent no app command");
    };

    let changes = fixture.changes.clone();
    let snapshot = Arc::clone(&fixture.snapshot);
    fixture
        .services
        .units
        .handle(&command, &changes, &snapshot)
        .queued()
        .cloned()
}

/// A click from before the mask was queued is judged as the page shows
/// the unit now: refused, with the reason over the list.
#[test]
fn a_boot_wish_the_queued_mask_refuses_queues_nothing_and_says_why() {
    let mut fixture = loaded(vec![sshd()]);
    fixture.changes = wished(
        &mut fixture,
        ServiceCommand::Mask {
            scope: UnitScope::System,
            unit: sshd().name,
            on: Toggle::On,
        },
    )
    .expect("the mask is queued");

    let queued = wished(
        &mut fixture,
        ServiceCommand::Enable {
            scope: UnitScope::System,
            unit: sshd().name,
            on: Toggle::On,
        },
    );

    let mut harness = fixture.harness(ServicesPage::default());
    harness.run();

    assert!(queued.is_none());
    assert!(
        harness
            .query_by_label("A masked unit cannot be enabled. Unmask it first.")
            .is_some()
    );
}

/// With its unmask queued, a masked unit shows its switch, and its click
/// joins the queue.
#[test]
fn a_masked_unit_with_its_unmask_queued_is_enabled_from_its_switch() {
    let cups = unit("cups.service", "CUPS", FileState::Masked);
    let mut fixture = loaded(vec![cups.clone()]);
    fixture.changes = wished(
        &mut fixture,
        ServiceCommand::Mask {
            scope: UnitScope::System,
            unit: cups.name,
            on: Toggle::Off,
        },
    )
    .expect("the unmask is queued");

    let mut harness = fixture.harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "Start cups.service at boot")
        .click();
    harness.run();

    let sent = harness.state().fixture.sent();
    let [command] = sent.as_slice() else {
        panic!("one click sends one command: {sent:?}");
    };

    let queued = wished(&mut harness.state_mut().fixture, command.clone());

    assert!(queued.is_some_and(|changes| changes.len() == 2));
    assert_eq!(harness.state().fixture.services.units.problem(), None);
}

/// A control runs past the queue, so the menu greys Start by the mask
/// systemd has now, while the row shows the unmask to come.
#[test]
fn a_unit_masked_now_cannot_start_while_its_unmask_waits() {
    let cups = unit("cups.service", "CUPS", FileState::Masked);
    let mut fixture = loaded(vec![cups.clone()]);
    fixture.changes = wished(
        &mut fixture,
        ServiceCommand::Mask {
            scope: UnitScope::System,
            unit: cups.name,
            on: Toggle::Off,
        },
    )
    .expect("the unmask is queued");

    let mut harness = fixture.harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.run();
    harness.get_by_label("Actions for cups.service").click();
    harness.run();

    let start = harness.get_by_role_and_label(Role::MenuItem, "Start");
    assert!(start.accesskit_node().is_disabled());
}

#[test]
fn a_unit_unmasked_now_can_start_while_its_mask_waits() {
    let cups = unit("cups.service", "CUPS", FileState::Disabled);
    let mut fixture = loaded(vec![cups.clone()]);
    fixture.changes = wished(
        &mut fixture,
        ServiceCommand::Mask {
            scope: UnitScope::System,
            unit: cups.name,
            on: Toggle::On,
        },
    )
    .expect("the mask is queued");

    let mut harness = fixture.harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;
    harness.run();
    harness.get_by_label("Actions for cups.service").click();
    harness.run();

    let start = harness.get_by_role_and_label(Role::MenuItem, "Start");
    assert!(!start.accesskit_node().is_disabled());
}

/// A tag wider than what the name and the state leave would push the menu
/// and the switch of its row to the right.
#[test]
fn a_wide_tag_leaves_the_switch_in_its_column() {
    const LONG: &str = "gpg-agent-browser@etc-pacman.d-gnupg.socket";
    let long = unit(LONG, "GnuPG agent", FileState::Unknown);
    let avahi = unit("avahi-daemon.service", "Avahi", FileState::Enabled);
    let mut harness = loaded(vec![avahi, long]).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::All;

    for width in (480_u16..900).step_by(20) {
        harness.set_size(egui::vec2(f32::from(width), 600.0));
        harness.run();

        let switch = |name: &str| {
            let label = format!("Start {name} at boot");
            harness
                .get_by_role_and_label(Role::CheckBox, &label)
                .rect()
                .right()
        };

        let (tagged, plain) = (switch(LONG), switch("avahi-daemon.service"));
        assert!(
            (tagged - plain).abs() < 0.5,
            "{width}: {tagged} and {plain}"
        );
    }
}

#[test]
fn the_switches_of_an_accounts_units_say_at_login() {
    let units = vec![unit("syncthing.service", "Syncthing", FileState::Enabled)];

    let mut harness = PageFixture {
        services: Services {
            units: Units::showing(UnitLists {
                system: UnitListing::NotLoaded,
                user: UnitListing::Loaded(Arc::new(units)),
            }),
            ..Services::default()
        },
        ..PageFixture::default()
    }
    .harness(ServicesPage::default());

    harness.state_mut().page.show_scope(UnitScope::User);
    harness.state_mut().page.filter.shown = Shown::All;
    harness.run();

    assert!(harness.query_by_label("At login").is_some());
    assert!(harness.query_by_label("At boot").is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, "Start syncthing.service at login")
            .is_some()
    );
}
