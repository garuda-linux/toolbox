use std::fs;
use std::path::Path;

use tempfile::TempDir;
use toolbox_catalog::SkelCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::Prompt;
use toolbox_plan::EntryId;

use super::{Folders, carry_out, chosen, ids};
use crate::change::Refused;
use crate::out::{Out, OutputSettings};
use crate::testing::{JSON_DRY, JSON_YES};

const FISH: &str = ".config/fish/config.fish";

/// Answers every question with `answer`.
struct Answer(&'static str);

impl Prompt for Answer {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        Some(self.0.to_owned())
    }
}

fn catalog() -> SkelCatalog {
    SkelCatalog::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog")).unwrap()
}

/// A skel folder with Garuda's fish settings, a home with the user's own.
fn folders() -> (TempDir, TempDir) {
    let skel = TempDir::new().unwrap();
    let home = TempDir::new().unwrap();

    for (root, text) in [(&skel, "garuda\n"), (&home, "mine\n")] {
        let file = root.path().join(FISH);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    (skel, home)
}

fn reset_with(confirm: Confirm, answer: &'static str, skel: &TempDir, home: &TempDir) -> Exit {
    reset_out(confirm, answer, skel, home).0
}

fn reset_out(
    confirm: Confirm,
    answer: &'static str,
    skel: &TempDir,
    home: &TempDir,
) -> (Exit, String) {
    let entries = chosen(&[EntryId::new("fish").unwrap()], &catalog(), skel.path()).unwrap();
    let folders = Folders {
        skel_root: skel.path(),
        home: home.path(),
    };

    let mut sink = Vec::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();

    let exit = carry_out(
        &entries,
        confirm,
        &folders,
        &mut Answer(answer),
        runtime.handle(),
        &mut Out::new(&mut sink, OutputSettings::default()),
    );

    (exit, String::from_utf8(sink).unwrap())
}

#[test]
fn a_blank_line_sets_the_question_apart_from_the_files() {
    let (skel, home) = folders();

    let (_, out) = reset_out(Confirm::default(), "n", &skel, &home);

    assert!(out.ends_with("kept as a backup beside it\n\n"), "{out:?}");
}

/// A file the home lacks is copied without a backup, so the list marks it
/// new and leaves the backup hint out.
#[test]
fn a_file_the_home_lacks_is_marked_new_and_counted_so() {
    let (skel, home) = folders();
    fs::remove_file(home.path().join(FISH)).unwrap();

    let (exit, out) = reset_out(Confirm::default(), "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        format!(
            "◆ Plan · 1 step\n└─ Reset settings to the defaults\n   copy {}/{FISH} to ~/{FISH}  (new)\n\n  Reset 1 file (1 new).\n",
            skel.path().display()
        )
    );
}

/// Completion offers only what the skel folder has.
#[test]
fn the_ids_are_the_settings_skel_has() {
    let (skel, _home) = folders();

    assert_eq!(ids(&catalog(), skel.path()), ["fish"]);
}

fn home_fish(home: &TempDir) -> String {
    fs::read_to_string(home.path().join(FISH)).unwrap()
}

fn files_beside(home: &TempDir) -> usize {
    fs::read_dir(home.path().join(".config/fish"))
        .unwrap()
        .count()
}

#[test]
fn a_reset_copies_garudas_settings_and_keeps_the_old_file() {
    let (skel, home) = folders();

    let (exit, out) = reset_out(Confirm::default(), "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert!(
        out.ends_with("Reset 1 file.\n"),
        "one file, singular: {out:?}"
    );
    assert_eq!(home_fish(&home), "garuda\n");
    assert_eq!(files_beside(&home), 2, "the backup beside it");
}

#[test]
fn a_declined_or_dry_reset_changes_nothing() {
    let (skel, home) = folders();
    let dry = Confirm {
        dry_run: true,
        ..Confirm::default()
    };

    assert_eq!(
        reset_with(Confirm::default(), "n", &skel, &home),
        Exit::Declined
    );
    assert_eq!(reset_with(dry, "y", &skel, &home), Exit::Success);
    assert_eq!(home_fish(&home), "mine\n");
}

/// Only what /etc/skel holds is offered, as on the page.
#[test]
fn settings_skel_lacks_or_no_entry_names_are_refused() {
    let (skel, _home) = folders();

    for id in ["bash", "fsh"] {
        let refused = chosen(&[EntryId::new(id).unwrap()], &catalog(), skel.path()).unwrap_err();
        assert!(matches!(refused, Refused::Unknown(_)), "{id}: {refused:?}");
    }

    let hinted = chosen(&[EntryId::new("fsh").unwrap()], &catalog(), skel.path()).unwrap_err();
    assert!(hinted.message().contains("fish"), "{hinted:?}");
}

fn plan_line(skel: &TempDir) -> String {
    format!(
        "{{\"schema\":1,\"event\":\"plan\",\"steps\":[{{\"step\":1,\"command\":[\"copy {}/{FISH} to ~/{FISH}\"]}}]}}\n",
        skel.path().display()
    )
}

#[test]
fn a_reset_under_json_prints_its_plan_and_done() {
    let (skel, home) = folders();

    let (exit, out) = reset_out(JSON_YES, "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        format!(
            "{}{{\"schema\":1,\"event\":\"done\",\"ok\":true}}\n",
            plan_line(&skel)
        )
    );
}

#[test]
fn a_dry_reset_under_json_prints_its_plan_alone() {
    let (skel, home) = folders();

    let (exit, out) = reset_out(JSON_DRY, "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert_eq!(out, plan_line(&skel));
    assert_eq!(home_fish(&home), "mine\n");
}

/// The home's file is Garuda's default already, so nothing is planned and
/// no backup lands beside it.
#[test]
fn a_file_equal_to_the_default_is_nothing_to_do() {
    let (skel, home) = folders();
    fs::write(home.path().join(FISH), "garuda\n").unwrap();

    let (exit, out) = reset_out(Confirm::default(), "y", &skel, &home);
    let (json_exit, json_out) = reset_out(JSON_YES, "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        "Nothing to do: the settings are the defaults already.\n"
    );
    assert_eq!(json_exit, Exit::Success);
    assert_eq!(
        json_out,
        format!(
            "{}{}",
            crate::apply::plan_line(&[]),
            crate::apply::done_line(true)
        )
    );
    assert_eq!(files_beside(&home), 1, "no backup");
}

/// A dry run reads as every dry run: the plan, then what to do next.
#[test]
fn a_dry_reset_shows_its_plan_and_how_to_carry_it_out() {
    let (skel, home) = folders();
    let dry = Confirm {
        dry_run: true,
        ..Confirm::default()
    };

    let (exit, out) = reset_out(dry, "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        format!(
            "◆ Plan · 1 step\n└─ Reset settings to the defaults\n   copy {}/{FISH} to ~/{FISH}\n\nhint: each replaced file is kept as a backup beside it\nhint: run it without --dry-run to carry it out\n",
            skel.path().display()
        )
    );
}

#[test]
fn a_dry_reset_with_nothing_to_do_under_json_prints_an_empty_plan_alone() {
    let (skel, home) = folders();
    fs::write(home.path().join(FISH), "garuda\n").unwrap();

    let (exit, out) = reset_out(JSON_DRY, "y", &skel, &home);

    assert_eq!(exit, Exit::Success);
    assert_eq!(out, "{\"schema\":1,\"event\":\"plan\",\"steps\":[]}\n");
}
