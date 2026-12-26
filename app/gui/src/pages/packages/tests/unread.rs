use std::sync::Arc;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::features::packages::list::{Catalog, Filter};
use toolbox_gui_kit::Loadable;
use toolbox_gui_kit::testing::focused;
use toolbox_plan::PackageName;
use toolbox_state::packages::{InstallReason, Origin, PackageIndex};
use toolbox_state::parts::UnreadRepositories;
use toolbox_system::{PendingUpdate, ProbeError, Status};

use super::super::PackagesPage;
use super::{entry, fixture, fixture_with, installed_page, listed, node};
use crate::command::{Command, PackagesCommand};
use crate::packages::Packages;
use crate::read::Read;
use crate::reader::ReadError;
use crate::testing::PageFixture;

fn updates_page() -> PackagesPage {
    PackagesPage {
        filter: Filter::Updates,
        ..PackagesPage::default()
    }
}

fn status(updates: Result<Vec<PendingUpdate>, ProbeError>) -> Status {
    Status {
        updates,
        aur_updates: Err(ProbeError::Unavailable),
        merges: Ok(Vec::new()),
        last_update: Err(ProbeError::Unavailable),
        health: Ok(Vec::new()),
    }
}

#[test]
fn before_the_status_is_read_the_updates_chip_has_no_count_and_a_loading_line() {
    let mut harness = fixture(None).harness(updates_page());
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Updates")
            .is_some()
    );
    assert!(harness.query_by_label_contains("Updates 0").is_none());
    assert!(
        harness
            .query_by_label_contains("Checking for updates")
            .is_some()
    );
    assert!(harness.query_by_label("No pending updates").is_none());
}

#[test]
fn a_failed_check_shows_a_banner_that_reads_again_and_no_count() {
    let mut fixture = fixture(None);
    fixture.status = Some(Loadable::Failed {
        error: ReadError::Stopped,
        previous: None,
    });

    let mut harness = fixture.harness(updates_page());
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Updates")
            .is_some()
    );
    assert!(harness.query_by_label("No pending updates").is_none());
    assert!(
        harness
            .query_by_label_contains("Updates could not be checked")
            .is_some()
    );

    // The header's Read again comes first.
    let banner = harness.query_all_by_label("Read Again").last().unwrap();
    banner.click();
    harness.run();

    assert!(
        harness
            .state()
            .fixture
            .sent()
            .contains(&Command::from(PackagesCommand::Refresh))
    );
}

#[test]
fn a_failed_repository_check_inside_a_read_status_counts_as_failed() {
    let mut fixture = fixture(None);
    fixture.status = Some(Loadable::Loaded(Arc::new(status(Err(
        ProbeError::Unavailable,
    )))));

    let mut harness = fixture.harness(updates_page());
    harness.run();

    assert!(
        harness
            .query_by_label_contains("Updates could not be checked")
            .is_some()
    );
}

#[test]
fn a_read_status_counts_its_updates_on_the_chip() {
    let mut fixture = fixture(None);
    let update = PendingUpdate {
        name: PackageName::new("gimp").unwrap(),
        from: toolbox_text::plain("1"),
        to: toolbox_text::plain("2"),
    };

    fixture.status = Some(Loadable::Loaded(Arc::new(status(Ok(vec![update])))));

    let mut harness = fixture.harness(updates_page());
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Updates 1")
            .is_some()
    );
    assert!(listed(&harness, "gimp"));
    assert!(
        harness
            .query_by_label_contains("Updates could not be checked")
            .is_none()
    );
}

#[test]
fn the_chips_take_one_tab_stop_and_home_and_end_reach_their_ends() {
    let mut harness = fixture(None).harness(updates_page());
    harness.run();
    let mut stops = Vec::new();
    for _ in 0_u8..12 {
        harness.key_press(Key::Tab);
        harness.run();

        stops.extend(focused(&harness));
    }

    let chips = [
        "Explicit",
        "Installed",
        "Updates",
        "Orphans",
        "Optional",
        "All",
    ];

    let on_chips = |stop: &String| chips.iter().any(|chip| stop.starts_with(chip));
    let first = stops.iter().position(on_chips).expect("a chip takes Tab");
    let next = stops.get(first + 1);
    assert!(next.is_none_or(|stop| !on_chips(stop)), "{stops:?}");

    harness
        .get_by_role_and_label(Role::Button, "Updates")
        .focus();
    harness.run();
    for (key, chip) in [(Key::End, "All"), (Key::Home, "Explicit")] {
        harness.key_press(key);
        harness.run();
        let now = focused(&harness).unwrap_or_default();
        assert!(now.starts_with(chip), "{key:?} went to {now}");
    }
}

/// A repository whose database is missing or broken leaves the rows of the
/// others, under a warning that names it.
#[test]
fn an_unread_repository_is_named_above_the_list() {
    let index = PackageIndex {
        entries: vec![entry("gimp", Some(InstallReason::Explicit), Origin::Unread)],
        local: vec![node("gimp", InstallReason::Explicit, &[])],
        unread: UnreadRepositories(vec!["core".to_owned(), "extra".to_owned()]),
    };

    let fixture = fixture_with(Arc::new(Catalog::new(index)), None);
    let mut harness = fixture.harness(installed_page());
    harness.run();

    assert!(
        harness
            .query_by_label_contains("broken for: core, extra.")
            .is_some()
    );
    assert!(listed(&harness, "gimp"));
    assert!(
        harness.query_by_label("Not from a repository").is_none(),
        "one of the unread ones may offer it"
    );
}

/// The index often comes in before the system's snapshot.
#[test]
fn before_the_system_is_read_an_installed_package_rests_on_remove() {
    let fixture = PageFixture {
        probed: false,
        snapshot: Arc::default(),
        ..fixture(None)
    };

    let mut harness = fixture.harness(installed_page());
    harness.run();

    assert!(harness.query_by_label("Install gimp").is_none());
    let remove = harness.get_by_label("Remove… gimp");
    assert!(remove.accesskit_node().is_disabled());
}

#[test]
fn the_banner_of_an_unread_repository_leaves_the_focus_on_the_chip() {
    let index = |unread: &[&str]| {
        let index = PackageIndex {
            entries: vec![entry("gimp", Some(InstallReason::Explicit), Origin::Unread)],
            local: vec![node("gimp", InstallReason::Explicit, &[])],
            unread: UnreadRepositories(unread.iter().map(|&name| name.to_owned()).collect()),
        };

        Packages::showing(Read::Known(Arc::new(Catalog::new(index))), None)
    };

    let mut fixture = fixture(None);
    fixture.services.packages = index(&["core"]);
    let mut harness = fixture.harness(installed_page());
    harness.run();
    assert!(
        harness
            .query_by_label_contains("broken for: core")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Installed 1")
        .focus();
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some("Installed 1"));

    harness.state_mut().fixture.services.packages = index(&[]);
    harness.run();

    assert!(harness.query_by_label_contains("broken for").is_none());
    assert_eq!(focused(&harness).as_deref(), Some("Installed 1"));
}
