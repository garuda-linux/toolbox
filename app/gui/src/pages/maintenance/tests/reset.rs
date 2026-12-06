use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_plan::{EntryId, Toggle};
use toolbox_system::skel::shelf::{Outcome, Pending, SkelRow};

use super::{Page, kitty, kitty_file, open_tab, page, programs, with};
use crate::maintenance::Maintenance;

#[test]
fn a_reset_row_names_the_files_it_replaces_in_sight() {
    let mut harness = page(with(
        programs(),
        Maintenance::showing(None, false, vec![kitty()], None),
    ));

    open_tab(&mut harness, "Reset Settings");

    let row = harness.get_by_role_and_label(Role::CheckBox, "Kitty");
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("~/.config/kitty/kitty.conf")
    );
    assert!(row.rect().height() > 30.0, "the file line has no room");
}

#[test]
fn a_long_reset_list_scrolls_and_keeps_its_buttons_in_the_window() {
    let rows: Vec<SkelRow> = (0_u32..40)
        .map(|index| SkelRow {
            entry: EntryId::new(format!("app{index}")).unwrap(),
            name: format!("App {index}"),
            files: vec![format!("/etc/skel/.config/app{index}/app.conf")],
            targets: vec![format!("~/.config/app{index}/app.conf")],
        })
        .collect();

    let mut maintenance = Maintenance::showing(None, false, rows.clone(), None);
    for row in &rows {
        maintenance.choose(&row.entry, Toggle::On);
    }

    maintenance.land_look(
        (0_u32..40)
            .map(|index| Pending {
                file: format!(".config/app{index}/app.conf").into(),
                new: false,
            })
            .collect(),
    );

    let mut harness = page(with(programs(), maintenance));
    harness.set_size(vec2(1024.0, 600.0));
    open_tab(&mut harness, "Reset Settings");
    harness.get_by_label("Reset Selected…").scroll_to_me();
    harness.run();
    harness.get_by_label("Reset Selected…").click();
    harness.run();

    let window = harness.ctx.content_rect();
    for button in ["Cancel", "Reset"] {
        let rect = harness.get_by_role_and_label(Role::Button, button).rect();
        assert!(
            window.contains_rect(rect),
            "{button} at {rect:?} left the window {window:?}"
        );
    }
}

/// The question for Kitty after a look at the home found `files`, or
/// before it ends with `None`.
fn asked(files: Option<Vec<Pending>>) -> Page {
    let mut maintenance = Maintenance::showing(None, false, vec![kitty()], None);
    maintenance.choose(&EntryId::new("kitty").unwrap(), Toggle::On);
    if let Some(files) = files {
        maintenance.land_look(files);
    }

    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");
    harness.get_by_label("Reset Selected…").click();
    harness.run();
    harness
}

#[test]
fn the_question_waits_for_the_look_at_the_home() {
    let harness = asked(None);

    assert!(
        harness
            .query_by_label("Comparing the files with Garuda's defaults…")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Reset")
            .is_none()
    );
}

/// As on the command line, a file the home lacks is marked new and the
/// question speaks of no backup.
#[test]
fn a_file_the_home_lacks_is_marked_new() {
    let harness = asked(Some(kitty_file(true)));

    assert!(
        harness
            .query_by_label("~/.config/kitty/kitty.conf  (new)")
            .is_some()
    );
    assert!(
        harness
            .query_by_label("These files are copied from Garuda's defaults:")
            .is_some()
    );
}

/// Every file equals its default, so no question opens.
#[test]
fn a_look_that_finds_only_defaults_asks_nothing() {
    let harness = asked(Some(Vec::new()));

    assert!(harness.query_by_role(Role::Dialog).is_none());
    assert!(
        harness
            .query_by_label("Nothing to reset: the settings are Garuda's defaults already.")
            .is_some()
    );
}

fn after(copied: usize, created: usize) -> Page {
    let outcome = Outcome {
        done: true,
        copied,
        created,
        failed: Vec::new(),
    };

    let maintenance = Maintenance::showing(None, false, vec![kitty()], Some(outcome));
    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");
    harness
}

/// The count matches the last line of `maintenance reset`.
#[test]
fn the_end_counts_the_files_and_the_new_ones() {
    for (copied, created, text) in [
        (2, 2, "Reset 2 files (2 new)."),
        (
            1,
            0,
            "Reset 1 file. The old files end in .bak and the date.",
        ),
        (
            3,
            1,
            "Reset 3 files (1 new). The old files end in .bak and the date.",
        ),
    ] {
        let harness = after(copied, created);

        assert!(harness.query_by_label(text).is_some(), "{text}");
    }
}
