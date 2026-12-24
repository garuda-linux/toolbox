use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_aur::AurSource as _;
use toolbox_core::features::packages::aur::{AurCatalog, AurNames};
use toolbox_core::features::packages::list::Filter;
use toolbox_gui_kit::Loadable;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::aur::{AurRoute, RouteKind};
use toolbox_system::{PendingUpdate, ProbeError, Status};

use super::super::tests::{catalog, fixture, listed, name};
use super::super::{PackagesPage, Side};
use crate::command::{Command, PackagesCommand, Reveal};
use crate::packages::{Packages, SampleAur};
use crate::read::Read;
use crate::testing::PageFixture;

fn aur() -> Arc<AurCatalog> {
    Arc::new(AurCatalog::new(SampleAur.index().unwrap()))
}

fn on(
    page: PackagesPage,
) -> egui_kittest::Harness<'static, crate::testing::PageState<PackagesPage>> {
    on_route(page, AurRoute::Refused(RouteKind::Linked))
}

fn on_route(
    page: PackagesPage,
    route: AurRoute,
) -> egui_kittest::Harness<'static, crate::testing::PageState<PackagesPage>> {
    let mut fixture = fixture(None);
    let snapshot = Arc::make_mut(&mut fixture.snapshot);
    snapshot.insert(route);
    snapshot.insert(AurNames {
        names: [name("yay-bin")].into(),
        conflicts: [(name("yay-bin"), vec![name("gimp")])].into(),
    });

    fixture.settings.packages.show_aur = true;
    fixture.services.packages =
        Packages::showing(Read::Known(catalog()), None).with_aur(Read::Known(aur()));

    let mut harness = fixture.harness(page);
    harness.run();
    harness
}

fn aur_page() -> PackagesPage {
    PackagesPage {
        filter: Filter::Aur,
        aur_asked: true,
        ..PackagesPage::default()
    }
}

#[test]
fn while_the_aur_is_off_its_chip_hides_and_a_hint_leads_to_settings() {
    let mut harness = fixture(None).harness(PackagesPage::default());
    harness.run();

    assert!(harness.query_by_label("AUR").is_none());
    harness
        .get_by_role_and_label(Role::Button, "Turn them on in Settings")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(Reveal::AurSetting)]
    );
}

#[test]
fn the_aur_chip_asks_for_the_copy_only_once_it_shows() {
    let mut fixture = fixture(None);
    fixture.settings.packages.show_aur = true;
    let mut harness = fixture.harness(PackagesPage::default());
    harness.run();
    assert!(
        harness.state().fixture.sent().is_empty(),
        "asked before the chip"
    );

    harness.get_by_role_and_label(Role::Button, "AUR").click();
    harness.run();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::OpenAur)]
    );
}

#[test]
fn the_aur_chip_lists_the_most_popular_first_with_votes_and_marks() {
    let harness = on(aur_page());

    for package in ["paru-bin", "yay-bin", "toolbox-sample-git"] {
        assert!(listed(&harness, package), "{package}");
    }

    assert!(!listed(&harness, "gimp"));
    assert!(harness.query_by_label("Out of date").is_some());

    let tops: Vec<f32> = ["paru-bin", "yay-bin", "toolbox-sample-git"]
        .iter()
        .map(|package| {
            harness
                .get_by_role_and_label(Role::ListItem, package)
                .rect()
                .top()
        })
        .collect();

    assert!(tops.is_sorted(), "{tops:?}");
}

fn asked_to_build_yay() -> egui_kittest::Harness<'static, crate::testing::PageState<PackagesPage>> {
    let mut harness = on(aur_page());

    super::super::tests::open_row(&mut harness, "yay-bin");
    harness.get_by_label("Install yay-bin").click();
    harness.run();
    harness
}

#[test]
fn install_asks_about_the_build_script_before_it_queues() {
    let mut harness = asked_to_build_yay();
    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::Show(name("yay-bin")))],
        "nothing queued before the build is answered"
    );
    assert!(
        harness
            .query_by_label_contains("paru shows the build script in the Console")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Build and Install")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::ToggleAur {
            package: name("yay-bin"),
            wish: Toggle::On,
        })]
    );
}

/// A question whose answer changes nothing is not asked. gimp stands in
/// for the installed package the build conflicts with.
#[test]
fn a_build_that_conflicts_is_refused_without_the_question() {
    let mut harness = on_route(aur_page(), AurRoute::Accepted);

    super::super::tests::open_row(&mut harness, "yay-bin");
    harness.get_by_label("Install yay-bin").click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Build and Install")
            .is_none()
    );
    assert!(
        harness
            .state()
            .fixture
            .sent()
            .contains(&Command::from(PackagesCommand::ToggleAur {
                package: name("yay-bin"),
                wish: Toggle::On,
            }))
    );
}

/// The read may land while the question is open.
#[test]
fn a_build_is_asked_about_while_the_packages_are_unread() {
    let mut fixture = fixture(None);
    fixture.settings.packages.show_aur = true;
    fixture.snapshot = Arc::default();
    fixture.services.packages =
        Packages::showing(Read::Known(catalog()), None).with_aur(Read::Known(aur()));

    let mut harness = fixture.harness(aur_page());
    harness.run();

    super::super::tests::open_row(&mut harness, "yay-bin");
    harness.get_by_label("Install yay-bin").click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Build and Install")
            .is_some()
    );
}

/// A community script runs code on the computer, so Enter alone does not
/// build it.
#[test]
fn enter_on_the_build_question_queues_nothing() {
    let mut harness = asked_to_build_yay();
    harness.key_press(egui::Key::Enter);
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::Show(name("yay-bin")))]
    );
}

#[test]
fn an_aur_row_opens_the_aur_details() {
    let mut harness = on(aur_page());

    harness
        .get_by_role_and_label(Role::ListItem, "paru-bin")
        .click();
    harness.run();
    harness.run();

    assert!(matches!(harness.state().page.open, Some((_, Side::Aur))));
    for label in [
        "Maintainer",
        "Votes",
        "Popularity",
        "First submitted",
        "Last updated",
        "Make dependencies",
        "https://aur.archlinux.org/packages/paru-bin",
    ] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
}

#[test]
fn the_updates_chip_counts_the_aur_updates_home_counts() {
    let mut fixture = fixture(None);
    let update = |text: &str| PendingUpdate {
        name: PackageName::new(text).unwrap(),
        from: toolbox_text::plain("1"),
        to: toolbox_text::plain("2"),
    };

    fixture.status = Some(Loadable::Loaded(Arc::new(Status {
        updates: Ok(vec![update("gimp")]),
        aur_updates: Ok(vec![update("paru")]),
        merges: Ok(Vec::new()),
        last_update: Err(ProbeError::Unavailable),
        health: Ok(Vec::new()),
    })));

    let page = PackagesPage {
        filter: Filter::Updates,
        ..PackagesPage::default()
    };

    let mut harness = fixture.harness(page);
    harness.run();

    assert!(listed(&harness, "gimp"));
    assert!(listed(&harness, "paru"));
}

/// Without pacman's databases (the self-test's Nix runner) the AUR still
/// shows under the notice.
#[test]
fn the_aur_chip_works_without_pacmans_databases() {
    let mut fixture = PageFixture::default();
    fixture.settings.packages.show_aur = true;
    fixture.services.packages =
        Packages::showing(Read::Unavailable, None).with_aur(Read::Known(aur()));

    let mut harness = fixture.harness(aur_page());
    harness.run();

    assert!(
        harness
            .query_by_label_contains("package databases of pacman could not be read")
            .is_some()
    );
    assert!(listed(&harness, "paru-bin"));
}

#[test]
fn without_pacmans_databases_the_repository_chips_are_off_and_the_aur_is_picked() {
    let mut fixture = PageFixture::default();
    fixture.settings.packages.show_aur = true;
    fixture.services.packages =
        Packages::showing(Read::Unavailable, None).with_aur(Read::Known(aur()));

    let mut harness = fixture.harness(PackagesPage::default());
    harness.run();
    harness.run();

    for chip in ["Installed", "Updates", "Orphans", "All"] {
        let node = harness.get_by_role_and_label(Role::Button, chip);
        assert!(node.accesskit_node().is_disabled(), "{chip}");
    }

    let aur_chip = harness.get_by_role_and_label(Role::Button, "AUR 3");
    assert!(!aur_chip.accesskit_node().is_disabled());
    assert_eq!(harness.state().page.filter, Filter::Aur);
    assert!(harness.query_by_label("No packages to show").is_none());
}
