//! The Console as a sheet over the page: three quarters of the window
//! tall, the page full size and usable above it, the grip on its bar.

mod glass;
mod under;

use egui::accesskit::Role;
use egui::{Key, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup};
use toolbox_gui_kit::testing::painted_text_within;
use toolbox_gui_kit::widgets::HIGHLIGHT_TOP;
use toolbox_services::queue::Queue;

use crate::common::{drag, installing, launch_in, launch_running, open_console, pane, window};

const HEIGHT: f32 = 1200.0;

fn app_with(setup: Setup) -> Harness<'static, App> {
    launch_in(window(HEIGHT).with_max_steps(120), setup)
}

fn app() -> Harness<'static, App> {
    app_with(Setup::default())
}

fn grip(harness: &Harness<'static, App>) -> Pos2 {
    harness.get_by_label("Resize the Console").rect().center()
}

#[test]
fn the_console_opens_over_three_quarters_of_the_page() {
    let mut harness = app();
    let page = pane(&harness, "Page").expect("page");
    let sheet = open_console(&mut harness);

    let top = page.height().mul_add(-0.75, page.bottom());
    assert!(
        (sheet.top() - top).abs() < 40.0,
        "sheet {sheet:?} against a top of {top} in {page:?}"
    );

    // The pane ends with the terminal, above the sheet's bottom padding.
    assert!((sheet.bottom() - page.bottom()).abs() < 32.0, "{sheet:?}");
}

/// The state's words give way first, as its mark tells the state too.
#[test]
fn the_header_of_a_narrow_console_shows_the_whole_count_of_queued_changes() {
    let mut harness = app_with(Setup {
        queue: Queue::in_memory(installing(&["firefox", "vlc"])),
        ..Setup::default()
    });

    harness.set_size(egui::vec2(640.0, 480.0));
    harness.run();
    let sheet = open_console(&mut harness);
    let count = painted_text_within(&harness, "2 changes queued", sheet).expect("the count");
    assert!(!count.galley.elided, "the count is cut");

    let close = harness.get_by_label("Hide the Console").rect();
    assert!(sheet.contains_rect(close), "{close:?} in {sheet:?}");
}

#[test]
fn the_page_keeps_its_size_under_the_console() {
    let mut harness = app();
    let before = pane(&harness, "Page").expect("page");
    open_console(&mut harness);
    let after = pane(&harness, "Page").expect("page");

    assert_eq!(before, after);
}

#[test]
fn the_page_above_the_console_still_takes_clicks() {
    let mut harness = app();
    let sheet = open_console(&mut harness);
    let tile = harness
        .get_all_by_role(Role::Link)
        .find(|node| {
            let rect = node.rect();
            rect.left() > 260.0
                && rect.bottom() < sheet.top()
                && node
                    .accesskit_node()
                    .label()
                    .is_some_and(|label| label.starts_with("Updates"))
        })
        .expect("the Updates tile above the sheet");

    tile.click();
    harness.run();

    assert!(
        pane(&harness, "Console").is_some(),
        "a click on the page leaves the Console open"
    );
    assert!(
        harness
            .query_by_label_contains("Keep the system in a good state")
            .is_some(),
        "the click reached the page"
    );
}

#[test]
fn the_grip_bar_drags_the_sheet_taller() {
    let mut harness = app();
    let sheet = open_console(&mut harness);
    let from = grip(&harness);
    assert!(
        from.y > sheet.top() - 24.0 && from.y < sheet.top() + 24.0,
        "the grip sits on the sheet's top: {from:?} {sheet:?}"
    );

    drag(&mut harness, from, Pos2::new(from.x, from.y - 120.0));
    harness.run();
    let taller = pane(&harness, "Console").expect("open");

    assert!(taller.top() < sheet.top() - 80.0, "{taller:?} {sheet:?}");
}

fn focus_grip(harness: &mut Harness<'static, App>) {
    harness
        .get_by_role_and_label(Role::Splitter, "Resize the Console")
        .focus();
    harness.run();
}

fn press(harness: &mut Harness<'static, App>, key: Key) -> egui::Rect {
    harness.key_press(key);
    harness.run();

    pane(harness, "Console").expect("open")
}

#[test]
fn up_and_down_on_the_focused_grip_resize_the_sheet() {
    let mut harness = app();
    let sheet = open_console(&mut harness);
    focus_grip(&mut harness);

    let taller = press(&mut harness, Key::ArrowUp);
    assert!(taller.top() < sheet.top() - 8.0, "{taller:?} {sheet:?}");

    let back = press(&mut harness, Key::ArrowDown);
    assert!((back.top() - sheet.top()).abs() < 1.0, "{back:?} {sheet:?}");
    assert!(
        harness
            .get_by_role_and_label(Role::Splitter, "Resize the Console")
            .is_focused(),
        "the arrows kept the focus on the grip"
    );
}

#[test]
fn home_and_end_take_the_sheet_to_its_most_and_least_height() {
    let mut harness = app();
    let sheet = open_console(&mut harness);
    focus_grip(&mut harness);

    let most = press(&mut harness, Key::Home);
    let least = press(&mut harness, Key::End);

    assert!(most.top() < sheet.top() - 80.0, "{most:?} {sheet:?}");
    assert!(least.top() > sheet.top() + 80.0, "{least:?} {sheet:?}");
    assert!(pane(&harness, "Console").is_some(), "End leaves it open");
}

#[test]
fn the_focused_grip_shows_its_ring_and_tells_its_height() {
    let mut harness = app();
    open_console(&mut harness);
    focus_grip(&mut harness);

    // Focus given by the program shows nothing, so the grip is left and
    // reached again with the keyboard.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::Tab);
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();

    let grip = harness.get_by_role_and_label(Role::Splitter, "Resize the Console");
    assert!(
        grip.accesskit_node().is_focused(),
        "Tab comes back to the grip"
    );
    let ring = toolbox_gui_kit::tokens::current(&harness.ctx).accent_ring;
    let rect = grip.rect();
    let share = grip.accesskit_node().numeric_value();

    assert!(
        toolbox_gui_kit::testing::rims_in(&harness, ring)
            .iter()
            .any(|(rim, _)| rim.intersects(rect)),
        "no ring on the grip at {rect:?}"
    );
    assert!(
        share.is_some_and(|share| share > 50.0_f64 && share <= 100.0_f64),
        "{share:?}"
    );
}

#[test]
fn escape_closes_the_console() {
    let mut harness = app();
    open_console(&mut harness);

    harness.key_press(Key::Escape);
    harness.run();

    assert!(pane(&harness, "Console").is_none());
}

/// Nothing ran, so the empty output has nothing to select and no key to
/// take.
#[test]
fn escape_closes_the_console_after_a_drag_in_its_empty_output() {
    let mut harness = app();
    let sheet = open_console(&mut harness);
    let from = sheet.center();
    drag(&mut harness, from, from + egui::vec2(80.0, 60.0));
    harness.run();

    harness.key_press(Key::Escape);
    harness.run();

    assert!(pane(&harness, "Console").is_none());
}

#[test]
fn escape_with_the_changes_open_closes_them_and_keeps_the_console() {
    let mut harness = crate::changes::app_with(&["firefox"]);
    open_console(&mut harness);
    harness.get_by_label("Review").click();
    harness.run();
    assert!(harness.query_by_label("Queued Changes").is_some());

    harness.key_press(Key::Escape);
    harness.run();

    assert!(harness.query_by_label("Queued Changes").is_none());
    assert!(pane(&harness, "Console").is_some());
}

#[test]
fn the_sheet_blurs_the_page_under_it() {
    let mut harness = app();
    let sheet = open_console(&mut harness);

    let blurred = toolbox_gui_kit::testing::blurred_rects(&harness);
    assert!(
        blurred
            .iter()
            .any(|rect| rect.top() <= sheet.top() + 1.0 && rect.width() >= sheet.width() - 1.0),
        "no blur under the sheet at {sheet:?}: {blurred:?}"
    );
}

#[test]
fn the_terminal_reaches_the_sheets_padding_and_its_hint_sits_in_the_header() {
    let hint = "Ctrl+Tab leaves the terminal.";
    let (mut harness, _reports) = launch_running();
    open_console(&mut harness);
    harness
        .get_by_role_and_label(Role::Terminal, "Console output")
        .click();
    harness.run();

    let sizes = toolbox_gui_kit::tokens::current(&harness.ctx).sizes;
    let spacing = harness.ctx.global_style().spacing.item_spacing.y;
    let terminal = harness
        .get_by_role_and_label(Role::Terminal, "Console output")
        .rect();

    let frame = terminal.bottom() + f32::from(sizes.terminal_padding.bottom);
    let page = pane(&harness, "Page").expect("page");
    let band = page.bottom() - frame;
    let room = f32::from(sizes.sheet_padding.bottom) + spacing;
    assert!(
        band <= room + 1.0,
        "{band} below the terminal's frame at {frame}, the sheet's padding is {room}"
    );

    let shown = toolbox_gui_kit::testing::painted_text(&harness, hint)
        .expect("the hint is gone while the terminal has the focus")
        .visual_bounding_rect();

    assert!(
        shown.bottom() <= terminal.top(),
        "the hint at {shown:?} is not above the terminal at {terminal:?}"
    );
}

/// A read in progress shows in the sidebar right above Settings, where
/// neither the page nor the sheet reaches.
#[test]
fn the_reading_note_sits_in_the_sidebar_above_settings() {
    let (mut harness, _runtime, _answer, _reads) = crate::system::app();
    crate::system::step_until(&mut harness, "the reading notice", |harness| {
        harness.query_all_by_label("Reading the system…").count() == 1
    });
    let console = open_console(&mut harness);

    let note = harness.get_by_label("Reading the system…").rect();
    let sidebar = pane(&harness, "Pages").expect("sidebar");
    let settings = harness.get_by_role_and_label(Role::Tab, "Settings").rect();

    assert!(
        sidebar.contains_rect(note),
        "the note at {note:?} is off the sidebar at {sidebar:?}"
    );

    // The dots are a third of their node's height.
    let highlight = settings.top() + HIGHLIGHT_TOP;
    let middle = note.center().y;
    assert!(
        (highlight - 8.0..highlight - 2.5).contains(&middle),
        "the dots at {middle} are not in the gap above Settings at {highlight}"
    );
    assert!(note.right() < console.left(), "the Console covers the note");
    harness.snapshot("shell/sidebar_reading");

    harness.get_by_label("Collapse sidebar").click();
    harness.run();
    let rail = pane(&harness, "Pages").expect("sidebar");
    let dots = harness.get_by_label("Reading the system…").rect();
    assert!(
        rail.contains_rect(dots),
        "the dots at {dots:?} are off the rail at {rail:?}"
    );
    harness.snapshot("shell/sidebar_reading_collapsed");
}
