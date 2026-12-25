use core::time::Duration;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::Instant;

use egui::accesskit::Role;
use egui::{Key, TextEdit};
use egui_kittest::Harness;
use tempfile::TempDir;
use toolbox_gui_kit::widgets::NumberField;

use super::{
    ARCH_SUITES, HELD_SUITES, RESULT_FILE, Runner, SUITES, SYSTEMD_SUITES, SelftestError, Step,
    requested, steps,
};

/// The texts that show with data in the labels: a text, its placeable and the
/// data. Every other label is a text as it stands: `Reading { $path }…` would
/// take the place of a lost "Reading the system…".
const WITH_DATA: [(&str, &str, &str); 4] = [
    (AUR_QUESTION, "{ $package }", "yay-bin"),
    (AUR_QUESTION, "{ $package }", "octopi-git"),
    (AUR_QUESTION, "{ $package }", "toolbox-sample-git"),
    (
        "{ $file }  (new)",
        "{ $file }",
        "~/.config/micro/settings.json",
    ),
];

const AUR_QUESTION: &str = "Build { $package } from the AUR?";

struct Playground {
    pressed: bool,
    typed: String,
    shortcuts: usize,
    count: u32,
}

fn playground(steps: Vec<Step>, dir: &Path, patience: Duration) -> Harness<'static, Playground> {
    let state = Playground {
        pressed: false,
        typed: String::new(),
        shortcuts: 0,
        count: 1,
    };

    let harness = toolbox_gui_kit::testing::harness(400.0, 300.0).build_ui_state(
        |ui, state: &mut Playground| {
            ui.label("Hello");
            if ui.button("Press me").clicked() {
                state.pressed = true;
            }

            if state.pressed {
                ui.label("Pressed");
            }

            let label = ui.label("Field");
            ui.add(TextEdit::singleline(&mut state.typed))
                .labelled_by(label.id);
            ui.label(format!("Typed: {}", state.typed));

            NumberField::new("Count", &mut state.count, 1..=99)
                .unit("x")
                .show(ui);
            ui.label(format!("Count: {}", state.count));

            if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::P)) {
                state.shortcuts += 1;
            }

            ui.label(format!("Shortcuts: {}", state.shortcuts));
        },
        state,
    );

    harness
        .ctx
        .add_plugin(Runner::new(steps, dir.to_path_buf(), patience));
    harness
}

fn verdict(harness: &mut Harness<'static, Playground>, dir: &Path) -> String {
    let start = Instant::now();
    while !dir.join(RESULT_FILE).exists() {
        assert!(start.elapsed() < Duration::from_secs(20), "no verdict");
        harness.step();
    }

    fs::read_to_string(dir.join(RESULT_FILE)).unwrap()
}

#[test]
fn a_suite_finds_clicks_types_and_presses_keys() {
    let dir = TempDir::new().unwrap();
    let [field, text] = Step::type_into("Field", "abc");
    let suite = vec![
        Step::wait("Hello"),
        Step::click("Press me"),
        Step::wait("Pressed"),
        field,
        text,
        Step::wait("Typed: abc"),
        Step::shortcut(Key::P),
        Step::wait("Shortcuts: 1"),
        Step::WaitGone("Not there"),
        Step::WaitContaining("Typed:"),
    ];

    let mut harness = playground(suite, dir.path(), Duration::from_secs(10));

    assert_eq!(verdict(&mut harness, dir.path()), "PASS\n");
}

#[test]
fn either_of_two_labels_ends_the_wait() {
    let dir = TempDir::new().unwrap();
    let suite = vec![
        Step::WaitEither("Never", "Hello"),
        Step::WaitEither("Hello", "Never"),
    ];

    let mut harness = playground(suite, dir.path(), Duration::from_secs(10));

    assert_eq!(verdict(&mut harness, dir.path()), "PASS\n");
}

fn timed_out(suite: Vec<Step>) -> String {
    let dir = TempDir::new().unwrap();
    let mut harness = playground(suite, dir.path(), Duration::from_millis(50));
    verdict(&mut harness, dir.path())
}

#[test]
fn a_step_that_never_happens_fails_with_its_number() {
    let verdict = timed_out(vec![Step::wait("Hello"), Step::wait("Never")]);

    assert!(verdict.starts_with("FAIL step 2 "), "{verdict}");
    assert!(verdict.contains("timed out"), "{verdict}");
}

#[test]
fn a_label_that_stays_is_named_with_its_place_and_parents() {
    let verdict = timed_out(vec![Step::WaitGone("Hello")]);

    assert!(
        verdict.contains("timed out, still there: Label"),
        "{verdict}"
    );
    assert!(verdict.contains(" at "), "{verdict}");
    assert!(verdict.contains(" in Window"), "{verdict}");
}

#[test]
fn a_failed_step_leaves_a_shot_of_the_window() {
    let dir = TempDir::new().unwrap();
    let suite = vec![Step::wait("Hello"), Step::wait("Never")];
    let mut harness = playground(suite, dir.path(), Duration::from_secs(1));

    let verdict = verdict(&mut harness, dir.path());

    assert!(verdict.starts_with("FAIL step 2 "), "{verdict}");
    assert!(dir.path().join("failed.png").exists());
}

#[test]
fn the_environment_names_folder_and_suite() {
    let lookup = |pairs: &'static [(&str, &str)]| {
        move |key: &str| {
            pairs
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| OsString::from(value))
        }
    };

    assert_eq!(requested(lookup(&[])), None);
    assert_eq!(
        requested(lookup(&[("GARUDA_TOOLBOX_SELFTEST_DIR", "/tmp/shots")])),
        Some(("/tmp/shots".into(), "all".to_owned()))
    );
    assert_eq!(
        requested(lookup(&[
            ("GARUDA_TOOLBOX_SELFTEST_DIR", "/tmp/shots"),
            ("GARUDA_TOOLBOX_SELFTEST_SUITE", "components"),
        ])),
        Some(("/tmp/shots".into(), "components".to_owned()))
    );
}

#[test]
fn all_runs_every_suite_and_unknown_suites_are_none() {
    let each: usize = SUITES
        .iter()
        .map(|(name, _)| steps(name).unwrap().len())
        .sum();

    assert_eq!(steps("all").unwrap().len(), each);
    assert_eq!(steps("no-such-suite"), None);
}

#[test]
fn a_shot_waits_out_every_slide_and_fade() {
    use toolbox_gui_kit::{motion, theme};

    assert!(!super::runner::settled(Duration::ZERO));
    for seconds in [
        motion::SHEET_ENTER,
        motion::SHEET_EXIT,
        motion::TOAST_ENTER,
        motion::POPOVER_ENTER,
        motion::DIM_FADE,
        theme::ANIMATION_TIME,
    ] {
        let after = Duration::from_secs_f32(seconds);
        assert!(
            !super::runner::settled(after),
            "{seconds} s is still moving"
        );
    }
}

/// The text of a line of a Fluent file, a message or a variant of one.
fn text_of(line: &str) -> Option<&str> {
    let line = line.trim_start().trim_start_matches('*');
    let (_, text) = match line.strip_prefix('[') {
        Some(variant) => variant.split_once("] ")?,
        None => line.split_once(" = ")?,
    };

    Some(text)
}

/// The English texts of one line, with their placeables.
fn english_texts() -> Vec<String> {
    fs::read_dir(Path::new(toolbox_services::i18n::DIR).join("en-US"))
        .unwrap()
        .map(|file| fs::read_to_string(file.unwrap().path()).unwrap())
        .flat_map(|file| {
            file.lines()
                .filter_map(text_of)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A label no text has is gone from the start, so its wait would pass
/// without waiting.
#[test]
fn every_label_a_suite_waits_to_leave_is_a_text() {
    let texts = english_texts();
    let known = |label: &str| {
        texts.iter().any(|text| {
            text == label
                || WITH_DATA.iter().any(|(with_data, placeable, data)| {
                    text == with_data && text.replace(placeable, data) == label
                })
        })
    };

    let suites = SUITES
        .iter()
        .chain(&ARCH_SUITES)
        .chain(&SYSTEMD_SUITES)
        .chain(&HELD_SUITES);

    let stale: Vec<_> = suites
        .flat_map(|(suite, steps)| steps().into_iter().map(move |step| (*suite, step)))
        .filter(|(_, step)| matches!(step, Step::WaitGone(label) if !known(label)))
        .collect();

    assert!(stale.is_empty(), "no English text reads {stale:?}");
}

/// Its Review and Apply… refuses only while nothing is queued, and later
/// suites leave changes behind.
#[test]
fn the_menu_suite_runs_first_in_all() {
    let all = steps("all").unwrap();
    let menu = steps("appmenu").unwrap();

    assert_eq!(all[..menu.len()], menu[..]);
}

/// The AUR runs offline on the dry run's sample list, so `all` holds it.
/// Its install question ends in Cancel: nothing is queued.
#[test]
fn the_aur_suite_runs_in_all_and_queues_nothing() {
    let aur = steps("packages-aur").unwrap();

    assert!(aur.contains(&Step::button("Cancel")));
    assert!(!aur.contains(&Step::button("Install")));
    assert!(
        steps("all")
            .unwrap()
            .contains(&Step::Shot("packages-aur-detail"))
    );
}

#[test]
fn the_suites_that_run_alone_are_left_out_of_all() {
    let all = steps("all").unwrap();
    let alone = [
        // Needs pacman's databases, which only the Arch runner has.
        ("packages-arch", Step::wait("Back to pacman")),
        // The chips stay off until systemd answers, which the plain Arch
        // runner has no bus for.
        ("services-systemd", Step::button("Masked")),
        // The held queue refuses every Apply until the suite lets go.
        ("queue-held", Step::ReleaseQueue),
    ];

    for (suite, step) in alone {
        assert!(steps(suite).unwrap().contains(&step), "{suite}");
        assert!(!all.contains(&step), "{suite}");
    }
}

#[test]
fn a_spin_button_takes_the_focus_and_what_is_typed() {
    let dir = TempDir::new().unwrap();
    let suite = vec![
        Step::Click {
            role: Some(Role::SpinButton),
            label: "Count",
        },
        Step::shortcut(Key::A),
        Step::Text("7"),
        Step::press(Key::Enter),
        Step::wait("Count: 7"),
    ];

    let mut harness = playground(suite, dir.path(), Duration::from_secs(5));

    assert_eq!(verdict(&mut harness, dir.path()), "PASS\n");
}

/// The verdict line names the cause, as a log of the run is all there is.
#[test]
fn an_error_of_the_self_test_names_its_cause_in_the_verdict() {
    let held = SelftestError::Queue(std::io::Error::other("locked"));

    assert_eq!(held.verdict(), "cannot hold the queue: locked");
    assert_eq!(
        SelftestError::NoSuite("nope".to_owned()).verdict(),
        "there is no self-test suite nope"
    );
}
