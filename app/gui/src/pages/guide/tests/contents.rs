use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::{Page, page};

fn cut_at_the_top(harness: &Page) -> Vec<String> {
    let open = harness
        .get_by_role_and_label(Role::Button, "Open Kernels")
        .rect();

    harness
        .query_all_by_role(Role::Link)
        .filter(|link| link.rect().right() < open.left())
        .filter(|link| {
            link.rect().top() < open.top() - 0.5 && link.rect().bottom() > open.top() + 0.5
        })
        .filter_map(|link| link.accesskit_node().label())
        .collect()
}

/// Opening a page far down the list scrolls it into view. The list then
/// starts on a whole entry, never one cut through its text, whatever the
/// window's height.
#[test]
fn the_list_scrolled_to_the_open_page_starts_on_a_whole_entry() {
    for height in (600_u16..=900).step_by(9).map(f32::from) {
        let mut harness = page();
        harness.set_size(vec2(1024.0, height));
        harness.run();
        harness.state_mut().page.show("kernels.md", None);
        harness.run();

        let cut = cut_at_the_top(&harness);
        assert!(
            cut.is_empty(),
            "{height} px tall, cut at the list's top: {cut:?}"
        );

        let open = harness
            .query_all_by_role_and_label(Role::Link, "Kernels")
            .map(|link| link.rect())
            .next()
            .expect("Kernels is listed");

        assert!(
            open.bottom() <= height,
            "{height} px tall, the open page's entry ends at {}",
            open.bottom()
        );
    }
}

/// A heading too long for "On This Page" wraps to a second line rather
/// than end in "…".
#[test]
fn a_long_outline_entry_wraps_to_two_lines() {
    let mut harness = page();
    harness.set_size(vec2(1440.0, 900.0));
    harness.state_mut().page.show("components.md", None);
    harness.run();

    let short = harness
        .query_all_by_role(Role::Link)
        .find(|link| link.accesskit_node().label().as_deref() == Some("Kernels"))
        .expect("Kernels is listed")
        .rect();

    let long = harness
        .get_by_role_and_label(Role::Link, "When the state of entries could not be read")
        .rect();

    assert!(
        long.height() > short.height() * 1.4,
        "{long:?} is one line, as {short:?}"
    );
}

/// The open page's fill hides the Highlight line, so the keys' focus on it
/// shows as a line in its text colour.
#[test]
fn the_focused_open_page_shows_a_line_in_its_text_colour() {
    let mut harness = toolbox_gui_kit::testing::harness(300.0, 100.0).build_ui(|ui| {
        _ = super::super::contents::entry(ui, "Kernels", true);
    });

    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();

    let entry = harness.get_by_role_and_label(Role::Link, "Kernels").rect();
    let ink = toolbox_gui_kit::tokens::current(&harness.ctx).on_tint;
    let inset = f32::from(toolbox_gui_kit::theme::RADIUS);
    let lines = toolbox_gui_kit::testing::lines_in(&harness, ink);
    let [[start, end]] = lines[..] else {
        panic!("one line: {lines:?}");
    };

    assert!((start.y - (entry.bottom() - 0.5)).abs() < 0.01);
    assert!((start.x.min(end.x) - (entry.left() + inset)).abs() < 0.01);
}
