use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::ChangeSet;
use toolbox_gui_kit::icons;
use toolbox_gui_kit::testing::focused;
use toolbox_gui_kit::widgets::ButtonKind;
use toolbox_plan::{EntryId, Toggle};
use toolbox_state::Snapshot;
use toolbox_system::skel::shelf::{Copying, Outcome, Pending, SkelRow};

use super::{Page, disabled, kitty, kitty_file, open_tab, page, programs, sent, with};
use crate::command::{AppCommand, Command, MaintenanceCommand};
use crate::maintenance::Maintenance;
use crate::page_service::{Handled, PageService as _};
use crate::testing::small_window::{assert_page_keys_scroll, show_smallest_german};
use crate::testing::{button_kind, paints_icon, rect_of};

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

/// The question before 40 settings are reset, one file each.
fn long_question() -> Page {
    let rows: Vec<SkelRow> = (0_u32..40)
        .map(|index| SkelRow {
            entry: EntryId::new(format!("app{index}")).unwrap(),
            name: format!("App {index}"),
            targets: vec![format!("~/.config/app{index}/app.conf")],
        })
        .collect();

    let mut maintenance = Maintenance::showing(None, false, rows.clone(), None);
    for row in &rows {
        maintenance.choose(&row.entry, Toggle::On);
    }

    maintenance.asked(Some(
        (0_u32..40)
            .map(|index| Pending {
                file: format!(".config/app{index}/app.conf").into(),
                copying: Copying::Replacing,
            })
            .collect(),
    ));

    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");
    harness
}

#[test]
fn a_long_reset_list_scrolls_and_keeps_its_buttons_in_the_window() {
    let mut harness = long_question();
    harness.set_size(vec2(1024.0, 600.0));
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
    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");
    harness.get_by_label("Reset Selected…").click();
    harness.run();

    assert_eq!(sent(&harness), [Command::from(MaintenanceCommand::Look)]);
    answer(&mut harness, files);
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
    let harness = asked(Some(kitty_file(Copying::New)));

    assert!(
        harness
            .query_by_label("~/.config/kitty/kitty.conf  (new)")
            .is_some()
    );
    assert!(
        harness
            .query_by_label("This file is copied from Garuda's defaults:")
            .is_some()
    );
}

/// Every file equals its default, so no question opens. The next click
/// asks again and its look clears the banner.
#[test]
fn a_look_that_finds_only_defaults_asks_nothing() {
    let nothing = "Nothing to reset: the settings are Garuda's defaults already.";
    let mut harness = asked(Some(Vec::new()));

    assert!(harness.query_by_role(Role::Dialog).is_none());
    assert!(harness.query_by_label(nothing).is_some());

    harness.get_by_label("Reset Selected…").click();
    harness.run();
    assert_eq!(sent(&harness), [Command::from(MaintenanceCommand::Look)]);
    answer(&mut harness, None);

    assert!(harness.query_by_role(Role::Dialog).is_some());
    assert!(harness.query_by_label(nothing).is_none());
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

/// Hands `command` to the page's service, as App does.
fn hand_over(harness: &mut Page, command: MaintenanceCommand) {
    let command = AppCommand::Maintenance(command);
    let maintenance = &mut harness.state_mut().fixture.services.maintenance;
    let handled = maintenance.handle(&command, &ChangeSet::default(), &Snapshot::default());

    assert!(
        matches!(
            handled,
            Handled::Taken {
                edit: _,
                answers: _
            }
        ),
        "{handled:?}"
    );
    harness.run();
}

/// The look the page asked for found `files`, or still runs without them.
/// The fixture's service has no thread to look on.
fn answer(harness: &mut Page, files: Option<Vec<Pending>>) {
    harness
        .state_mut()
        .fixture
        .services
        .maintenance
        .asked(files);
    harness.run();
}

#[test]
fn a_chosen_setting_is_reset_after_the_question_lists_its_files() {
    let mut maintenance = Maintenance::showing(None, false, vec![kitty()], None);
    let mut harness = page(with(
        programs(),
        Maintenance::showing(None, false, vec![kitty()], None),
    ));

    open_tab(&mut harness, "Reset Settings");

    harness
        .get_by_role_and_label(Role::CheckBox, "Kitty")
        .click();
    harness.run();
    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::Choose {
            entry: EntryId::new("kitty").unwrap(),
            on: Toggle::On,
        })]
    );

    maintenance.choose(&EntryId::new("kitty").unwrap(), Toggle::On);
    harness.state_mut().fixture.services.maintenance = maintenance;
    harness.run();
    harness.get_by_label("Reset Selected…").click();
    harness.run();

    assert_eq!(sent(&harness), [Command::from(MaintenanceCommand::Look)]);
    answer(&mut harness, Some(kitty_file(Copying::Replacing)));
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Reset 1 Setting?")
            .is_some()
    );
    assert!(
        harness
            .query_by_label("~/.config/kitty/kitty.conf")
            .is_some()
    );

    harness.get_by_label("Reset").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [
            Command::from(MaintenanceCommand::Reset),
            Command::from(MaintenanceCommand::CloseQuestion)
        ]
    );
    hand_over(&mut harness, MaintenanceCommand::CloseQuestion);
    assert!(harness.query_by_role(Role::Dialog).is_none());
}

#[test]
fn nothing_chosen_leaves_the_reset_resting() {
    let maintenance = Maintenance::showing(None, false, vec![kitty()], None);
    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");

    assert_eq!(disabled(&harness, "Reset Selected…"), [true]);
}

#[test]
fn a_reset_that_failed_names_the_applications() {
    let outcome = Outcome {
        done: true,
        copied: 0,
        created: 0,
        failed: vec!["Kitty".to_owned()],
    };

    let maintenance = Maintenance::showing(None, false, vec![kitty()], Some(outcome));
    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");

    assert!(
        harness
            .query_by_label_contains("Some settings could not be reset: Kitty")
            .is_some()
    );
}

#[test]
fn the_reset_question_answers_without_a_red_fill() {
    let mut maintenance = Maintenance::showing(None, false, vec![kitty()], None);
    maintenance.choose(&EntryId::new("kitty").unwrap(), Toggle::On);
    maintenance.asked(Some(kitty_file(Copying::Replacing)));
    let mut harness = page(with(programs(), maintenance));
    open_tab(&mut harness, "Reset Settings");

    assert_eq!(button_kind(&harness, "Reset"), ButtonKind::Soft);
    let answer = rect_of(&harness, Role::Button, "Reset");
    assert!(paints_icon(&harness, answer, icons::EDIT_DELETE));
}

#[test]
fn the_settings_to_reset_have_their_names_in_the_language_of_the_window() {
    let row = SkelRow {
        entry: EntryId::new("kde").unwrap(),
        name: "KDE settings".to_owned(),
        ..kitty()
    };

    let failed = Outcome {
        done: true,
        failed: vec!["KDE settings".to_owned()],
        ..Outcome::default()
    };

    let mut harness = page(with(
        programs(),
        Maintenance::showing(None, false, vec![row], Some(failed)),
    ));

    crate::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.run();
    open_tab(&mut harness, "Einstellungen zurücksetzen");

    harness.get_by_role_and_label(Role::CheckBox, "KDE-Einstellungen");
    harness.get_by_label_contains("zurückgesetzt werden: KDE-Einstellungen");
}

#[test]
fn the_note_of_a_reset_leaves_the_focus_on_the_row() {
    let mut harness = page(with(
        programs(),
        Maintenance::showing(None, false, vec![kitty()], None),
    ));

    open_tab(&mut harness, "Reset Settings");
    harness
        .get_by_role_and_label(Role::CheckBox, "Kitty")
        .focus();
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some("Kitty"));

    let outcome = Outcome {
        done: true,
        copied: 1,
        created: 0,
        failed: Vec::new(),
    };

    for (shown, notes) in [(Some(outcome), 1), (None, 0)] {
        harness.state_mut().fixture.services.maintenance =
            Maintenance::showing(None, false, vec![kitty()], shown);
        harness.run();

        assert_eq!(
            harness.query_all_by_label_contains("Reset 1 file").count(),
            notes
        );
        assert_eq!(focused(&harness).as_deref(), Some("Kitty"));
    }
}

#[test]
fn the_page_keys_scroll_the_files_of_a_reset() {
    for times in [1.0, 1.5, 2.0] {
        let mut harness = long_question();
        show_smallest_german(&mut harness, times);
        let ends = ["app0/app.conf", "app39/app.conf"];
        assert_page_keys_scroll(&mut harness, "maintenance-reset-confirm", ends);
    }
}
