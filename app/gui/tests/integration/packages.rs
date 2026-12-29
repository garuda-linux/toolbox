mod columns;
mod source;

use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};
use tokio::runtime::Runtime;
use toolbox_aur::AurSource;
use toolbox_core::ChangeSet;
use toolbox_gui::packages::{PackagesSetup, SampleAur};
use toolbox_gui::{App, DesktopPorts, PagePorts, PreferencesSetup, Setup, SystemPorts, snapshot};
use toolbox_services::queue::Queue;
use toolbox_state::Snapshot;
use toolbox_state::aur::{AurRoute, RouteKind};
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use self::source::{Database, Log};
use crate::common::{Fixture, SMALLEST, TALL, WIDTH, packages, queued_shown, type_into};
use crate::discover::source_catalogs;
use crate::look::look_for;
use crate::system::{first_read, settle, step_until};

const INSTALLED: [&str; 5] = ["babl", "gegl", "gimp", "leftover", "paru"];
const OFFERED: [&str; 6] = ["babl", "gegl", "gimp", "inkscape", "krita", "leftover"];

fn system() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(&INSTALLED)));
    snapshot.insert(SyncPackages(packages(&OFFERED)));
    snapshot.insert(PackageGraph::default());

    // The helper refuses this build folder, so an AUR build takes paru's own path.
    snapshot.insert(AurRoute::Refused(RouteKind::Linked));
    snapshot
}

fn app(theme: Theme, language: Option<&str>) -> Fixture {
    app_with(theme, language, false)
}

/// The page on the fake database, with the dry run's sample AUR shown
/// when `aur`.
pub fn app_with(theme: Theme, language: Option<&str>, aur: bool) -> Fixture {
    app_with_aur(theme, language, aur, Arc::new(SampleAur))
}

pub fn app_with_aur(
    theme: Theme,
    language: Option<&str>,
    aur: bool,
    source: Arc<dyn AurSource>,
) -> Fixture {
    let (mut harness, runtime) = launch(theme, language, aur, source);
    let page = if language.is_some() {
        "Pakete"
    } else {
        "Packages"
    };

    harness.get_by_role_and_label(Role::Tab, page).click();

    step_until(&mut harness, "the index", |harness| listed(harness, "gimp"));
    settle(&mut harness);

    Fixture::new(harness, runtime)
}

/// Shows every installed package, as the page starts with the explicit ones.
pub fn show_installed(harness: &mut Harness<'static, App>, chip: &str) {
    harness.get_by_role_and_label(Role::Button, chip).click();
    settle(harness);
}

/// The app on the fake database after its first read, on its first page.
pub fn launch(
    theme: Theme,
    language: Option<&str>,
    aur: bool,
    source: Arc<dyn AurSource>,
) -> (Harness<'static, App>, Runtime) {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let probed = system();
    let look = look_for(&runtime, theme);
    let system_language = language.map_or(toolbox_gui::i18n::FALLBACK, |tag| tag.parse().unwrap());

    let mut harness = crate::common::window(TALL)
        .with_theme(theme)
        .build_eframe(move |cc| {
            let probe = move || (probed.clone(), Vec::new());
            App::new(
                cc,
                Setup {
                    queue: Queue::in_memory(ChangeSet::default()),
                    catalogs: source_catalogs(),
                    system_language,
                    preferences: preferences(aur),
                    desktop: DesktopPorts {
                        look,
                        ..DesktopPorts::default()
                    },
                    system: SystemPorts {
                        snapshot: Some(snapshot::spawn(
                            &handle,
                            toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                            probe,
                        )),
                        ..SystemPorts::default()
                    },
                    pages: PagePorts {
                        packages: Some(PackagesSetup {
                            runtime: handle.clone(),
                            source: Arc::new(Database::captured()),
                            log: Arc::new(Log),
                            aur: source,
                            orders: Arc::new(toolbox_system::SampleAurOrders),
                            route: Arc::new(toolbox_system::SampleRoute),
                        }),
                        ..PagePorts::default()
                    },
                    ..Setup::default()
                },
            )
        });

    first_read(&mut harness);
    (harness, runtime)
}

fn preferences(aur: bool) -> PreferencesSetup {
    let mut preferences = PreferencesSetup::default();
    preferences.settings.packages.show_aur = aur;
    preferences
}

pub fn listed(harness: &Harness<'static, App>, package: &str) -> bool {
    harness
        .query_by_role_and_label(Role::ListItem, package)
        .is_some()
}

pub fn open_package(harness: &mut Harness<'static, App>, package: &str, url: &str) {
    harness
        .get_by_role_and_label(Role::ListItem, package)
        .click();

    step_until(harness, "the details", |harness| {
        harness.query_by_label(url).is_some()
    });
    settle(harness);
}

/// Narrows the window until the list and its details no longer fit side by
/// side, so the details replace the list with Back.
pub fn narrow(harness: &mut Harness<'static, App>) {
    harness.set_size(egui::vec2(SMALLEST.0, TALL));
    settle(harness);
}

#[test]
fn the_list_starts_on_the_installed_packages() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();

    assert!(listed(harness, "paru"));
    assert!(!listed(harness, "inkscape"));
    assert!(harness.query_by_label("Not from a repository").is_some());
}

#[test]
fn an_install_from_a_search_waits_in_the_queue() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();

    harness.get_by_role_and_label(Role::Button, "All 7").click();
    harness.run();
    type_into(harness, "Search packages", "vector");
    assert!(listed(harness, "inkscape"));
    assert!(!listed(harness, "gimp"));

    harness
        .get_by_role_and_label(Role::ListItem, "inkscape")
        .click();
    harness.run();
    harness.get_by_label("Install inkscape").click();
    harness.run();

    assert!(harness.query_all_by_label("Queued: install").count() >= 1);
    assert!(queued_shown(harness));
}

#[test]
fn a_removal_names_what_goes_along_and_waits_in_the_queue() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();
    open_package(harness, "gimp", "https://www.gimp.org/");

    harness.get_by_label("Remove… gimp").click();
    harness.run();
    let along = "2 packages that nothing else needs are removed with it:";
    let said = harness.query_by_role_and_label(Role::Label, along);
    assert!(said.is_some());
    harness.snapshot("packages/remove_dark");

    harness
        .get_by_role_and_label(Role::Button, "Queue Removal")
        .click();
    harness.run();
    assert!(harness.query_by_label("Unqueue gimp").is_some());
    assert!(queued_shown(harness));
}

/// The back button leads the title's row, on the row's centre line, and
/// is not pressed against the window's top edge.
#[test]
fn the_back_button_leads_the_title_row() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();
    open_package(harness, "gimp", "https://www.gimp.org/");

    narrow(harness);
    let back = harness
        .get_by_role_and_label(Role::Button, "Back to Packages")
        .rect();

    let title = harness.get_by_role_and_label(Role::Heading, "gimp").rect();

    assert!(
        back.right() <= title.left(),
        "the back button {back:?} is not left of the title {title:?}"
    );

    assert!(
        (back.center().y - title.center().y).abs() <= 2.0,
        "the back button {back:?} is off the title's row {title:?}"
    );
    assert!(back.top() >= 4.0, "the back button sits at {back:?}");
}

#[test]
fn a_dependency_opens_its_own_page_and_back_returns_to_the_first() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();
    open_package(harness, "gimp", "https://www.gimp.org/");

    harness.get_by_role_and_label(Role::Button, "gegl").click();
    step_until(harness, "gegl's details", |harness| {
        harness.query_by_label("https://www.gegl.org/").is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "gimp")
            .is_some()
    );

    harness.get_by_label("Back to gimp").click();
    step_until(harness, "gimp again", |harness| {
        harness.query_by_label("https://www.gimp.org/").is_some()
    });

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(listed(harness, "gimp"));
}

/// One click leaves however many packages the details came through.
#[test]
fn close_leaves_the_details_beside_the_list() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();
    open_package(harness, "gimp", "https://www.gimp.org/");
    harness.get_by_role_and_label(Role::Button, "gegl").click();
    step_until(harness, "gegl's details", |harness| {
        harness.query_by_label("https://www.gegl.org/").is_some()
    });

    harness.get_by_label("Close the Details").click();
    harness.run();

    assert!(harness.query_by_label("Back to gimp").is_none());
    assert!(listed(harness, "gimp"));
}

#[test]
fn snapshots() {
    let mut results = SnapshotResults::new();

    let mut dark = app(Theme::Dark, None);
    let harness = dark.harness();
    results.add(harness.try_snapshot("packages/list_dark"));

    open_package(harness, "gimp", "https://www.gimp.org/");
    results.add(harness.try_snapshot("packages/detail_dark"));

    harness.set_size(egui::vec2(SMALLEST.0, TALL));
    settle(harness);
    results.add(harness.try_snapshot("packages/detail_narrow_dark"));

    harness.set_size(egui::vec2(WIDTH, TALL));
    settle(harness);

    // The captured log holds one change of gimp, too few for Show all.
    let gimp = Database::captured().package("gimp");
    let button = format!("Files {}", gimp.installed.unwrap().files.len());
    harness
        .get_by_role_and_label(Role::Button, &button)
        .scroll_to_me();
    harness.run();
    harness.get_by_role_and_label(Role::Button, &button).click();
    harness.run();

    harness.get_by_label("Installed 3.2.6-2").scroll_to_me();
    settle(harness);
    results.add(harness.try_snapshot("packages/detail_unfolded_dark"));

    let mut light = app(Theme::Light, None);
    let bright = light.harness();
    results.add(bright.try_snapshot("packages/list_light"));
    open_package(bright, "gimp", "https://www.gimp.org/");
    results.add(bright.try_snapshot("packages/detail_light"));

    let mut german = app(Theme::Dark, Some("de-DE"));
    let deutsch = german.harness();
    results.add(deutsch.try_snapshot("packages/list_german"));
    open_package(deutsch, "gimp", "https://www.gimp.org/");
    results.add(deutsch.try_snapshot("packages/detail_german"));
}

#[test]
fn the_link_of_the_hidden_aur_brings_its_switch_into_view() {
    let mut fixture = app(Theme::Dark, None);
    let harness = fixture.harness();
    harness.set_size(egui::vec2(SMALLEST.0, SMALLEST.1));
    settle(harness);

    harness
        .get_by_role_and_label(Role::Button, "Turn them on in Settings")
        .click();
    settle(harness);

    let switch = harness
        .get_by_role_and_label(Role::CheckBox, "Show AUR packages")
        .rect();

    let page = egui::Rect::from_min_max(egui::pos2(0.0, 60.0), egui::pos2(SMALLEST.0, SMALLEST.1));
    assert!(page.contains_rect(switch), "{switch:?}");
}

/// The longest texts at the smallest window.
#[test]
fn matches_the_chip_hides_are_offered_in_german() {
    let mut fixture = app(Theme::Dark, Some("de-DE"));
    let harness = fixture.harness();

    type_into(harness, "Pakete suchen", "vector");
    harness.set_size(egui::vec2(SMALLEST.0, SMALLEST.1));
    settle(harness);

    harness.snapshot("packages/hidden_matches_german");
}
