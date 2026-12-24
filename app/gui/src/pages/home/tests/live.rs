//! Home on the live ISO.

use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui_kit::Loadable;
use toolbox_state::Snapshot;
use toolbox_system::Host;

use super::{news, page, post, status};
use crate::programs::{Installed, Programs};
use crate::testing::PageFixture;

fn live(programs: Programs) -> PageFixture {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Host {
        user: None,
        live_iso: true,
        desktops: Vec::new(),
        edition: None,
        reboot_pending: false,
    });

    PageFixture {
        programs: Some(programs),
        ..PageFixture::with_snapshot(snapshot)
    }
}

#[test]
fn without_installer_and_repair_shell_there_is_no_live_heading() {
    let harness = page(live(Programs::default()));

    assert!(harness.query_by_label("Live System").is_none());
    assert!(harness.query_by_label("Start Installer").is_none());
}

#[test]
fn the_installer_comes_under_the_live_heading() {
    let harness = page(live(Programs {
        installer: Installed::Found,
        ..Programs::default()
    }));

    assert!(harness.query_by_label("Live System").is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Start Installer")
            .is_some()
    );
}

/// Orca's heading keys walk Home from its greeting through its sections.
#[test]
fn the_greeting_and_the_sections_are_headings() {
    let installed = page(PageFixture {
        status: Some(Loadable::Loaded(Arc::new(status()))),
        news: Some(news(vec![post("Post", None)])),
        ..PageFixture::default()
    });

    let live = page(live(Programs {
        installer: Installed::Found,
        ..Programs::default()
    }));

    for (harness, title, level) in [
        (&installed, "Welcome to Garuda Linux", 1),
        (&installed, "System Status", 2),
        (&installed, "News", 2),
        (&live, "Live System", 2),
    ] {
        let heading = harness.get_by_role_and_label(Role::Heading, title);
        assert_eq!(heading.accesskit_node().level(), Some(level), "{title}");
    }
}
