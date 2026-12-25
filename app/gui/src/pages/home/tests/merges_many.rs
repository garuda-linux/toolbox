//! Three copies at once: pacman's `.pacnew`, the `.pacsave` of
//! `locale.gen` that the Lima VM's `pacdiff -o` listed, and GRUB's `.pacnew`.

use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::features::merges::{choice, mark};
use toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB;
use toolbox_plan::testing::locales::LOCALE_GEN;
use toolbox_plan::{ConfigText, MergeCopy, Resolution};
use toolbox_system::MergePair;
use toolbox_system::testing::packages::PACMAN_CONF;

use super::Shown;
use super::merges::{click, opened};
use crate::command::{Command, HomeCommand};

const PACMAN: &str = "/etc/pacman.conf.pacnew";
const LOCALE: &str = "/etc/locale.gen.pacsave";
const GRUB: &str = "/etc/default/grub.pacnew";

/// The `.pacnew` is the capture. The file in use ignores `linux-zen`,
/// has `Color` commented out and downloads 10 packages at once.
fn pacman_current() -> String {
    PACMAN_CONF
        .replacen("\n#IgnorePkg   =\n", "\nIgnorePkg   = linux-zen\n", 1)
        .replacen("\nColor\n", "\n#Color\n", 1)
        .replacen("\nParallelDownloads = 5\n", "\nParallelDownloads = 10\n", 1)
}

/// The file in use with only `Color` taken from the `.pacnew`.
fn pacman_merged() -> String {
    PACMAN_CONF
        .replacen("\n#IgnorePkg   =\n", "\nIgnorePkg   = linux-zen\n", 1)
        .replacen("\nParallelDownloads = 5\n", "\nParallelDownloads = 10\n", 1)
}

/// The saved copy is the capture with `de_DE` added by its user.
fn locale_saved() -> String {
    format!("{LOCALE_GEN}de_DE.UTF-8 UTF-8\n")
}

/// The `.pacnew` is the capture. The file in use waits 2 seconds and boots
/// with a splash.
fn grub_current() -> String {
    LIMA_DEFAULT_GRUB
        .replacen("GRUB_TIMEOUT=5\n", "GRUB_TIMEOUT=2\n", 1)
        .replacen("loglevel=3 quiet\"", "loglevel=3 quiet splash\"", 1)
}

pub(super) fn pair(copy: &str, copied: &str, current: &str) -> MergePair {
    MergePair {
        copy: MergeCopy::new(copy).unwrap(),
        copied: Ok(ConfigText::new(copied).unwrap()),
        current: Ok(Some(ConfigText::new(current).unwrap())),
    }
}

pub(super) fn three() -> Shown {
    let harness = opened(vec![
        pair(PACMAN, PACMAN_CONF, &pacman_current()),
        pair(LOCALE, &locale_saved(), LOCALE_GEN),
        pair(GRUB, LIMA_DEFAULT_GRUB, &grub_current()),
    ]);

    harness.state().fixture.sent();
    harness
}

fn merge(copy: &str, resolution: Resolution, copied: &str) -> Command {
    Command::from(HomeCommand::Merge {
        copy: MergeCopy::new(copy).unwrap(),
        choice: Some(choice(resolution, copied)),
    })
}

fn pacman_merge() -> Command {
    merge(
        PACMAN,
        Resolution::Merged {
            text: ConfigText::new(pacman_merged()).unwrap(),
            current: mark(&pacman_current()),
        },
        PACMAN_CONF,
    )
}

pub(super) fn show(harness: &mut Shown, file: &str) {
    harness.get_by_role_and_label(Role::Tab, file).click();
    harness.run();
}

/// Takes the second of pacman's three changes and keeps the others.
fn take_color(harness: &mut Shown) {
    second_take(harness).scroll_to_me();
    harness.run();
    second_take(harness).click();
    harness.run();
}

fn count(harness: &Shown, label: &str) -> usize {
    harness
        .query_all_by_role_and_label(Role::RadioButton, label)
        .count()
}

fn second_take(harness: &Shown) -> egui_kittest::Node<'_> {
    harness
        .query_all_by_role_and_label(Role::RadioButton, "Take New")
        .nth(1)
        .unwrap()
}

#[test]
fn every_copy_is_listed_with_its_own_changes() {
    let mut harness = three();

    for file in ["/etc/pacman.conf", "/etc/locale.gen", "/etc/default/grub"] {
        assert!(harness.query_by_role_and_label(Role::Tab, file).is_some());
    }

    assert_eq!(count(&harness, "Take New"), 3);

    show(&mut harness, "/etc/locale.gen");
    assert_eq!(count(&harness, "Take Saved"), 1);
    assert!(harness.query_by_label("Saved File").is_some());

    show(&mut harness, "/etc/default/grub");
    assert_eq!(count(&harness, "Take New"), 2);
}

#[test]
fn mixed_picks_queue_the_merged_text() {
    let mut harness = three();

    take_color(&mut harness);
    click(&mut harness, Role::Button, "Queue the Merge");

    assert_eq!(harness.state().fixture.sent(), [pacman_merge()]);
}

#[test]
fn picks_stay_while_another_copy_is_shown() {
    let mut harness = three();

    take_color(&mut harness);
    show(&mut harness, "/etc/locale.gen");
    click(&mut harness, Role::RadioButton, "Take Saved");
    show(&mut harness, "/etc/pacman.conf");
    click(&mut harness, Role::Button, "Queue the Merge");
    show(&mut harness, "/etc/locale.gen");
    click(&mut harness, Role::Button, "Queue the Merge");

    assert_eq!(
        harness.state().fixture.sent(),
        [
            pacman_merge(),
            merge(
                LOCALE,
                Resolution::TakeCopy {
                    current: Some(mark(LOCALE_GEN))
                },
                &locale_saved()
            ),
        ]
    );
}

#[test]
fn each_copy_queues_its_own_choice() {
    let mut harness = three();

    take_color(&mut harness);
    click(&mut harness, Role::Button, "Queue the Merge");
    show(&mut harness, "/etc/locale.gen");
    click(&mut harness, Role::Button, "Queue the Merge");
    show(&mut harness, "/etc/default/grub");
    click(&mut harness, Role::Button, "Take All");
    click(&mut harness, Role::Button, "Queue the Merge");

    let grub = grub_current();
    let saved = locale_saved();
    assert_eq!(
        harness.state().fixture.sent(),
        [
            pacman_merge(),
            merge(
                LOCALE,
                Resolution::KeepCurrent {
                    current: Some(mark(LOCALE_GEN))
                },
                &saved
            ),
            merge(
                GRUB,
                Resolution::TakeCopy {
                    current: Some(mark(&grub))
                },
                LIMA_DEFAULT_GRUB
            ),
        ]
    );
}

fn taken(harness: &Shown) -> usize {
    harness
        .query_all_by_role_and_label(Role::RadioButton, "Take New")
        .filter(|side| side.accesskit_node().toggled() == Some(Toggled::True))
        .count()
}

#[test]
fn take_all_and_keep_all_set_every_pick_of_the_shown_copy() {
    let mut harness = three();

    click(&mut harness, Role::Button, "Take All");
    assert_eq!(taken(&harness), 3);
    assert!(harness.query_by_label("3 of 3 changes taken").is_some());

    show(&mut harness, "/etc/default/grub");
    assert_eq!(taken(&harness), 0, "another copy keeps its own picks");

    show(&mut harness, "/etc/pacman.conf");
    click(&mut harness, Role::Button, "Keep All");
    assert_eq!(taken(&harness), 0);
    assert!(harness.query_by_label("0 of 3 changes taken").is_some());
}

/// Three changes with the second taken, and the first made longer than its
/// column so it wraps.
#[test]
fn several_changes_side_by_side() {
    let long = pacman_current().replacen(
        "\nIgnorePkg   = linux-zen\n",
        "\nIgnorePkg   = linux-zen linux-zen-headers linux-lts linux-lts-headers nvidia-dkms\n",
        1,
    );

    let mut harness = opened(vec![pair(PACMAN, PACMAN_CONF, &long)]);
    take_color(&mut harness);

    harness.snapshot("home/merges_many_dark");
}

pub(super) fn edit_result(harness: &mut Shown) {
    click(harness, Role::Button, "Edit Result…");
}

fn text_top(harness: &Shown) -> f32 {
    harness.get_by_label("Merged text").rect().top()
}

#[test]
fn the_edited_text_of_another_copy_starts_at_its_top() {
    let mut harness = three();
    edit_result(&mut harness);
    let top = text_top(&harness);

    let inside = harness.get_by_label("Merged text").rect().left_top() + egui::vec2(40.0, 20.0);
    toolbox_gui_kit::testing::wheel_at(&mut harness, inside, -2000.0);
    assert!(text_top(&harness) < top, "scrolled down");

    click(&mut harness, Role::Button, "Back");
    show(&mut harness, "/etc/default/grub");
    edit_result(&mut harness);

    assert!((text_top(&harness) - top).abs() < f32::EPSILON);
}

#[test]
fn closing_the_dialog_asks_before_unqueued_choices_go() {
    let mut harness = three();
    take_color(&mut harness);

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(
        harness
            .query_by_label_contains("for /etc/pacman.conf are not queued yet")
            .is_some()
    );

    click(&mut harness, Role::Button, "Keep Editing");
    click(&mut harness, Role::Button, "Queue the Merge");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Dialog).is_none());
}

/// The next click of a user would land beside a dialog that shrank and
/// close it.
#[test]
fn the_dialog_keeps_its_size_for_a_copy_without_a_comparison() {
    let mut harness = opened(vec![
        pair(PACMAN, PACMAN_CONF, &pacman_current()),
        pair(LOCALE, LOCALE_GEN, LOCALE_GEN),
    ]);

    // The close button stands in the corner of the dialog.
    let corner = |shown: &Shown| shown.get_by_label("Close").rect();
    let compared = corner(&harness);
    show(&mut harness, "/etc/locale.gen");
    assert!(harness.query_by_label_contains("the same as").is_some());
    assert_eq!(corner(&harness), compared);
}

#[test]
fn the_editor_starts_at_the_first_change_under_the_names_of_the_files() {
    let mut harness = three();
    take_color(&mut harness);
    edit_result(&mut harness);

    let names = harness.query_all_by_label_contains("/etc/pacman.conf.pacnew");
    assert_ne!(names.count(), 0);

    super::merges_edit::type_text(&mut harness, "# here\n");
    let text = harness.get_by_label("Merged text").accesskit_node().value();
    let text = text.expect("the text of the editor");
    let (before, _) = text.split_once("# here\n").expect("the typed line");
    assert!(before.len() > 100, "typed at the top");
    assert!(
        pacman_current().starts_with(before),
        "past the first change"
    );
}
