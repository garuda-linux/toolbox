//! Where the popover opens and which layer it lies on.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup};
use toolbox_gui_kit::testing::focused;
use toolbox_gui_kit::toasts;

use super::{app_with, bar_rect, footer_id, queued, review};
use crate::common::{WIDTH, installing, launch, launch_in, open_console, pane, pointer_button};

/// The frames a scroll by a key takes at most.
const SCROLLED: usize = 40;

/// A queue too long for the room above the pill keeps a gap to the
/// window's top and scrolls a shorter list.
#[test]
fn a_long_queue_in_a_short_window_keeps_off_the_top_edge() {
    let names: Vec<String> = (0_u8..30).map(|n| format!("package{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let short = toolbox_gui_kit::testing::harness(WIDTH, 400.0);
    let mut harness = launch_in(short, queued(installing(&names)));
    review(&mut harness);

    let sizes = toolbox_gui_kit::tokens::current(&harness.ctx).sizes;
    let title = harness.get_by_label("Queued Changes").rect();
    let least = sizes.popover_gap + f32::from(sizes.popover_padding.top);

    assert!(
        title.top() >= least - 0.5,
        "the title is at {}",
        title.top()
    );
}

/// A second click where Review was closes the list again.
#[test]
fn review_keeps_its_place_as_it_turns_to_hide() {
    let mut harness = app_with(&["firefox"]);
    let before = harness.get_by_label("Review").rect();
    review(&mut harness);

    assert_eq!(harness.get_by_label("Hide").rect(), before);
}

/// The page behind the list keeps its place.
#[test]
fn the_page_keys_scroll_a_long_list_from_a_remove_button() {
    let names: Vec<String> = (10_u8..60).map(|n| format!("package{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut harness = launch(queued(installing(&names)));
    review(&mut harness);

    let top = |shown: &Harness<'static, App>, name: &str| {
        let label = format!("Remove “Install {name}”");
        shown.get_by_label(&label).rect().top()
    };

    for _ in 0_u8..60 {
        harness.key_press(Key::Tab);
        harness.run();
        if focused(&harness).as_deref() == Some("Remove “Install package12”") {
            break;
        }
    }

    assert!(focused(&harness).is_some_and(|name| name.contains("package12")));
    let start = top(&harness, "package10");

    harness.key_press(Key::PageDown);
    harness.run_steps(SCROLLED);
    let paged = top(&harness, "package10");
    assert!(paged < start - 100.0, "Page Down: {start} to {paged}");

    harness.key_press(Key::End);
    harness.run_steps(SCROLLED);
    let popover = pane(&harness, "Changes to apply").expect("the popover");
    let end = top(&harness, "package59");
    assert!(end < popover.bottom(), "End: {end} is below {popover}");

    harness.key_press(Key::PageUp);
    harness.run_steps(SCROLLED);
    assert!(top(&harness, "package59") > end + 100.0, "Page Up");

    harness.key_press(Key::Home);
    harness.run_steps(SCROLLED);
    assert!((top(&harness, "package10") - start).abs() < 1.0, "Home");
}

/// The room above the Console's header is some points short of this list.
#[test]
fn a_short_queue_stays_below_the_header_of_the_console() {
    let tall = toolbox_gui_kit::testing::harness(WIDTH, 824.0);
    let mut harness = launch_in(tall, queued(installing(&["firefox", "gimp", "krita"])));
    open_console(&mut harness);
    review(&mut harness);
    let button = harness.get_by_label("Hide").rect();

    for step in 0_u8..4 {
        harness.step();

        let list = pane(&harness, "Changes to apply").expect("the popover");
        assert!(
            list.top() > button.bottom(),
            "step {step}: the list {list:?} over the button {button:?}"
        );
    }
}

/// egui raises an area in the first frame it shows, so a footer that comes
/// back while a dialog is open, as when the Console closes, would cover the
/// dialog's buttons on the dialogs' own layer. It lies under them instead.
#[test]
fn the_footer_lies_under_every_dialog() {
    let mut harness = app_with(&["firefox"]);
    review(&mut harness);

    let footer = footer_id();
    let layers: Vec<egui::LayerId> = harness.ctx.memory(|memory| {
        memory
            .layer_ids()
            .filter(|layer| layer.id == footer)
            .collect()
    });

    assert_eq!(layers.len(), 1, "{layers:?}");
    assert!(
        layers
            .iter()
            .all(|layer| layer.order < egui::Order::Foreground),
        "{layers:?}"
    );
}

/// egui keeps every popup on the dialogs' layer, so the popover steps
/// aside while the question asks and comes back after it.
#[test]
fn the_popover_steps_aside_for_the_question_and_comes_back() {
    let mut harness = app_with(&["firefox", "vlc"]);
    review(&mut harness);

    harness.get_by_label("Clear Queue…").click();
    harness.run();
    assert!(pane(&harness, "Changes to apply").is_none());

    harness.get_by_label("Keep Them").click();
    harness.run();
    assert!(pane(&harness, "Changes to apply").is_some());
}

/// Review sits in the footer, so the list rises from it and never over it.
#[test]
fn the_popover_opens_upward_from_the_footer() {
    let mut harness = app_with(&["firefox"]);
    review(&mut harness);

    let bar = bar_rect(&harness);
    let list = pane(&harness, "Changes to apply").expect("the popover");

    assert!(
        list.bottom() <= bar.top(),
        "the list {list:?} lies over the footer {bar:?}"
    );
}

/// Clear Queue stands at the list's bottom left, where a note at the page's
/// bottom centre reaches.
#[test]
fn a_note_stands_above_the_popover() {
    const NOTE: &str = "The queued build conflicts with this package, so its removal stays queued.";
    for (width, height) in [(1024.0, 768.0), (640.0, 480.0)] {
        let mut harness = app_with(&["firefox", "vlc"]);
        harness.set_size(egui::vec2(width, height));
        harness.run();
        review(&mut harness);
        toasts::raise(&harness.ctx, toasts::Kind::Info, NOTE);
        harness.run_steps(6);

        let list = pane(&harness, "Changes to apply").expect("the popover");
        let note = harness.get_by_role_and_label(Role::Button, NOTE).rect();
        assert!(
            note.bottom() < list.top(),
            "{width}: the note {note:?} over the list {list:?}"
        );
    }
}

#[test]
fn the_german_title_ends_before_the_note_beside_it() {
    let mut harness = launch(Setup {
        system_language: "de-DE".parse().unwrap(),
        ..queued(installing(&["firefox", "vlc"]))
    });

    harness.get_by_label("Ansehen").click();
    harness.run();
    let title = harness.get_by_label("Vorgemerkte Änderungen").rect();
    let note = harness.get_by_label_contains("Passwort").rect();
    assert!(title.right() < note.left(), "{title:?} under {note:?}");
}

#[test]
fn a_click_beside_the_popover_closes_it() {
    let mut harness = app_with(&["firefox"]);
    review(&mut harness);
    let page = pane(&harness, "Page").expect("the page");
    let beside = page.left_top() + egui::vec2(12.0, 12.0);

    // A press and its release in the next frame, quick enough for a click.
    harness.event(egui::Event::PointerMoved(beside));
    harness.step();
    harness.event(pointer_button(beside, true));
    harness.step();
    harness.event(pointer_button(beside, false));
    harness.run();

    assert!(pane(&harness, "Changes to apply").is_none());
    assert!(harness.query_by_label("Review").is_some());
}

#[test]
fn the_question_for_one_change_names_it_alone() {
    let mut harness = app_with(&["firefox"]);
    review(&mut harness);

    harness.get_by_label("Clear Queue…").click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Clear the Queue?")
            .is_some()
    );
    harness.get_by_label("Keep It").click();
    harness.run();
    assert!(pane(&harness, "Changes to apply").is_some());
}

/// The question whether to clear the queue, opened with the keyboard
/// from the popover, itself opened that way.
fn asked_to_clear() -> Harness<'static, App> {
    let mut harness = app_with(&["firefox", "vlc"]);
    harness.get_by_label("Review").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("Clear Queue…").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(asking(&harness));
    harness
}

fn asking(harness: &Harness<'static, App>) -> bool {
    harness
        .query_by_label("All 2 queued changes are dropped. Your system stays as it is.")
        .is_some()
}

#[test]
fn escape_closes_the_clear_question_and_leaves_the_popover_open() {
    let mut harness = asked_to_clear();
    harness.key_press(Key::Escape);
    harness.run();

    assert!(!asking(&harness));
    assert!(harness.query_by_label("Queued Changes").is_some());
}

#[test]
fn a_closed_clear_question_gives_the_focus_back_to_its_button() {
    // Enter answers Keep Them.
    for key in [Key::Escape, Key::Enter] {
        let mut harness = asked_to_clear();
        harness.key_press(key);
        harness.run();

        assert!(!asking(&harness), "{key:?}");
        assert_eq!(
            focused(&harness).as_deref(),
            Some("Clear Queue…"),
            "after {key:?}"
        );
    }
}

#[test]
fn a_key_on_review_gives_the_focus_to_the_lists_title() {
    let mut harness = app_with(&["firefox"]);
    harness.get_by_label("Review").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    let title = harness.get_by_role_and_label(Role::Heading, "Queued Changes");
    assert!(title.accesskit_node().is_focused());
}
