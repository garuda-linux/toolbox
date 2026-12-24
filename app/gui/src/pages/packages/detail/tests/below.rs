use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::wheel_at;

use super::super::super::tests::{catalog, gimp_details, name};
use super::super::super::{PackagesPage, Side};
use super::{change, gimp_with, showing};
use crate::packages::{Details, Packages};
use crate::read::Read;
use crate::testing::PageState;

fn with_history(days: &[u8]) -> Details {
    Details {
        history: Read::Known(days.iter().copied().map(change).collect()),
        ..gimp_details()
    }
}

fn unfolded_files() -> Harness<'static, PageState<PackagesPage>> {
    let mut harness = showing(gimp_with(|info| {
        if let Some(installed) = &mut info.installed {
            installed.files = ["/usr/bin/gimp", "/usr/share/gimp/", "/usr/share/man/gimp.1"]
                .map(toolbox_text::plain)
                .to_vec();
        }
    }));

    harness.state_mut().page.unfolded.files = true;
    harness.run();
    harness
}

#[test]
fn the_filter_keeps_the_files_that_hold_its_text() {
    let mut harness = unfolded_files();
    assert!(harness.query_by_label("/usr/bin/gimp").is_some());

    "share".clone_into(&mut harness.state_mut().page.file_filter);
    harness.run();

    assert!(harness.query_by_label("/usr/bin/gimp").is_none());
    assert!(harness.query_by_label("/usr/share/gimp/").is_some());
    assert!(harness.query_by_label("/usr/share/man/gimp.1").is_some());
}

#[test]
fn a_filter_no_file_holds_says_so() {
    let mut harness = unfolded_files();

    "kate".clone_into(&mut harness.state_mut().page.file_filter);
    harness.run();

    assert!(harness.query_by_label("No file matches “kate”.").is_some());
}

#[test]
fn the_filter_is_a_named_field() {
    let harness = unfolded_files();

    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Filter files")
            .is_some()
    );
}

/// The page reads only the end of the log, so older changes are not ruled
/// out.
#[test]
fn an_empty_history_says_that_only_the_end_of_the_log_was_searched() {
    let harness = showing(with_history(&[]));

    assert!(
        harness
            .query_by_label("No changes found in the newest part of pacman's log.")
            .is_some()
    );
}

#[test]
fn a_frame_with_the_same_history_builds_no_history_lines() {
    let mut harness = showing(with_history(&[1, 2, 3]));
    let built = harness.state().page.history.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.history.builds(), built);

    harness.state_mut().page.unfolded.history_all = true;
    harness.run();
    assert_eq!(harness.state().page.history.builds(), built + 1);

    harness.state_mut().fixture.services.packages =
        Packages::showing(Read::Known(catalog()), Some(with_history(&[4])));
    harness.run();
    assert_eq!(harness.state().page.history.builds(), built + 2);
}

#[test]
fn a_frame_with_the_same_details_builds_no_facts() {
    let mut harness = showing(with_history(&[1]));
    let built = harness.state().page.facts.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.facts.builds(), built);

    harness.state_mut().fixture.services.packages =
        Packages::showing(Read::Known(catalog()), Some(with_history(&[2])));
    harness.run();
    assert_eq!(harness.state().page.facts.builds(), built + 1);
}

fn many_files(package: &str) -> Details {
    let mut details = gimp_with(|info| {
        info.name = name(package);
        if let Some(installed) = &mut info.installed {
            installed.files = (0_u16..200)
                .map(|number| toolbox_text::plain(&format!("/usr/share/{package}/{number}")))
                .collect();
        }
    });

    details.package = name(package);
    details
}

#[test]
fn the_files_of_another_package_start_at_the_first() {
    let mut harness = showing(many_files("gimp"));
    harness.state_mut().page.unfolded.files = true;
    harness.run();

    let first = harness.get_by_label("/usr/share/gimp/0").rect().center();
    wheel_at(&mut harness, first, -2000.0);
    assert!(
        harness.query_by_label("/usr/share/gimp/0").is_none(),
        "scrolled down"
    );

    harness.state_mut().fixture.services.packages =
        Packages::showing(Read::Known(catalog()), Some(many_files("gegl")));
    harness.state_mut().page.open = Some((name("gegl"), Side::Repositories));
    harness.run();

    assert!(harness.query_by_label("/usr/share/gegl/0").is_some());
}
