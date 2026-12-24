//! The state dot beside a row's name says only what its chip does not.

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::domains::Packages as PackagesDomain;
use toolbox_core::features::packages::list::{Catalog, Filter};
use toolbox_core::testing::Queue as _;
use toolbox_gui_kit::testing::{painted_text_within, sideways_handles};
use toolbox_gui_kit::{theme, tokens};
use toolbox_plan::Toggle;
use toolbox_state::packages::{InstallReason, Origin, PackageIndex};
use toolbox_state::parts::{InstalledPackages, UnreadRepositories};

use super::super::PackagesPage;
use super::{entry, fixture, fixture_with, name, open_row};

fn installed_dots(filter: Filter) -> usize {
    let page = PackagesPage {
        filter,
        ..PackagesPage::default()
    };

    let mut harness = fixture(None).harness(page);
    harness.run();
    harness
        .query_all_by_role_and_label(Role::Label, "Installed")
        .count()
}

#[test]
fn under_the_installed_chip_no_row_repeats_installed() {
    assert_eq!(installed_dots(Filter::Installed), 0);
}

#[test]
fn under_the_all_chip_an_installed_row_says_so() {
    assert!(installed_dots(Filter::All) > 0);
}

/// The open package's row is filled with the selection colour, on which the
/// accent dot and the secondary words would be lost.
#[test]
fn a_selected_row_shows_its_words_in_the_selection_text() {
    let mut fixture = fixture(None);
    let snapshot = Arc::clone(&fixture.snapshot);
    fixture
        .changes
        .want::<PackagesDomain>(name("gimp"), Toggle::Off, &snapshot);

    let mut harness = fixture.harness(PackagesPage::default());
    harness.run();
    open_row(&mut harness, "gimp");

    let row = harness.get_by_role_and_label(Role::ListItem, "gimp").rect();
    for glass in [false, true] {
        theme::set_translucent(&harness.ctx, glass);
        harness.run();

        let tokens = tokens::current(&harness.ctx);
        let ratio = tokens::contrast(tokens.selection_text, tokens.selection);
        assert!(ratio >= 4.5, "glass {glass}: {ratio:.2}:1");

        for words in ["gimp", "About gimp", "Removes with Apply"] {
            let painted = painted_text_within(&harness, words, row).expect("painted");
            for section in &painted.galley.job.sections {
                let ink = painted.override_text_color.unwrap_or(section.format.color);
                assert_eq!(ink, tokens.selection_text, "glass {glass}: {words}");
            }
        }
    }
}

/// The longest names of the repositories. The column beside the details is
/// their narrowest place.
#[test]
fn a_long_name_beside_the_details_is_cut_and_its_state_stays_whole() {
    const OFFERED: &str = "python-opentelemetry-exporter-credential-provider-gcp";
    const NEEDED: &str = "python-opentelemetry-instrumentation-system-metrics";
    let extra = || Origin::Repository("extra".to_owned());
    let catalog = Arc::new(Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries: vec![
            entry(OFFERED, None, extra()),
            entry(NEEDED, Some(InstallReason::Dependency), extra()),
        ],
        local: Vec::new(),
    }));

    let mut fixture = fixture_with(catalog, None);
    Arc::make_mut(&mut fixture.snapshot).insert(InstalledPackages(BTreeSet::from([name(NEEDED)])));
    let snapshot = Arc::clone(&fixture.snapshot);
    for (package, wish) in [(OFFERED, Toggle::On), (NEEDED, Toggle::Off)] {
        fixture
            .changes
            .want::<PackagesDomain>(name(package), wish, &snapshot);
    }

    let page = PackagesPage {
        filter: Filter::All,
        ..PackagesPage::default()
    };

    let mut harness = fixture.harness(page);
    harness.run();
    open_row(&mut harness, OFFERED);

    let handles = sideways_handles(&harness);
    assert!(handles.is_empty(), "the list scrolls sideways: {handles:?}");
    for (package, state) in [
        (OFFERED, "Installs with Apply"),
        (NEEDED, "Removes with Apply"),
    ] {
        let row = harness
            .get_by_role_and_label(Role::ListItem, package)
            .rect();

        let title = painted_text_within(&harness, package, row).expect("the name is painted");
        assert!(title.galley.elided, "{package}");
        let word = painted_text_within(&harness, state, row).expect("the state is painted");
        assert!(!word.galley.elided, "{package}: the state is cut");
        assert!(
            word.visual_bounding_rect().right() <= row.right(),
            "{package}: the state leaves its row"
        );
    }
}
