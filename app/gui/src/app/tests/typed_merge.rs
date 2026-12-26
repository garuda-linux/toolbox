//! The text of the merge dialog lives in its page, so quitting asks before
//! it goes.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_plan::{ConfigText, MergeCopy};
use toolbox_services::programs::Programs;
use toolbox_system::MergePair;
use toolbox_system::testing::packages::PACMAN_CONF;

use super::closing::ask_to_close;
use super::launch;
use crate::app::{App, Setup};
use crate::page::PageId;

const QUESTION: &str = "Quit Without Applying Your Edit?";

/// The app with the merge dialog open on pacman's file, which has `Color`
/// commented out while the `.pacnew` does not.
fn merging() -> Harness<'static, App> {
    let mut harness = launch(Setup::default());
    harness.run();

    let app = harness.state_mut();
    app.state.page = PageId::Maintenance;
    app.services.home.set_programs(Programs::found(|_| true));

    let current = PACMAN_CONF.replacen("\nColor\n", "\n#Color\n", 1);
    app.services.home.merges_mut().set_pairs(vec![MergePair {
        copy: MergeCopy::new("/etc/pacman.conf.pacnew").unwrap(),
        copied: Ok(ConfigText::new(PACMAN_CONF).unwrap()),
        current: Ok(Some(ConfigText::new(current).unwrap())),
    }]);

    harness.run();
    click(&mut harness, "Open, Merge configuration updates");
    harness
}

fn editor() -> Harness<'static, App> {
    let mut harness = merging();
    click(&mut harness, "Edit Result…");
    harness
}

fn click(harness: &mut Harness<'static, App>, button: &str) {
    harness.get_by_role_and_label(Role::Button, button).click();
    harness.run();
}

fn asks(harness: &Harness<'static, App>) -> bool {
    harness.query_all_by_label(QUESTION).next().is_some()
}

#[test]
fn quitting_asks_about_a_typed_merge_text_and_names_its_file() {
    let mut harness = editor();
    harness.get_by_label("Merged text").focus();
    harness.run();
    harness.get_by_label("Merged text").type_text("# by hand");
    harness.run();

    ask_to_close(&mut harness);

    assert!(asks(&harness));
    assert!(
        harness
            .query_by_label_contains("Your edits to /etc/pacman.conf are")
            .is_some()
    );

    click(&mut harness, "Keep Editing");
    assert!(!asks(&harness));
    assert!(harness.query_by_label("Merged text").is_some());
}

#[test]
fn quitting_with_an_unchanged_merge_text_asks_nothing() {
    let mut harness = editor();

    ask_to_close(&mut harness);

    assert!(!asks(&harness));
}

#[test]
fn quitting_asks_about_picks_that_are_not_queued() {
    let mut harness = merging();
    click(&mut harness, "Take All");

    ask_to_close(&mut harness);

    assert!(asks(&harness));
    assert!(
        harness
            .query_by_label_contains("Your edits to /etc/pacman.conf are")
            .is_some()
    );
}
