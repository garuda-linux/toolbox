use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::wheel_at;
use toolbox_services::diagnostics::page::Page;

use super::{Shown, page, plain_report};

/// The folded rows' line above the report.
const COLLECT: &str = "Collect Another Report";

fn long_report() -> Page {
    let text = (0_u16..400).fold(String::new(), |mut text, line| {
        use core::fmt::Write as _;
        _ = writeln!(text, "kernel: line {line}");
        text
    });

    plain_report(text)
}

#[test]
fn only_the_report_scrolls_and_the_page_stays() {
    let mut harness = page(long_report());
    let collect = harness.get_by_label(COLLECT).rect();

    // Beside the folded rows, where only the page could take the wheel.
    wheel_at(
        &mut harness,
        egui::pos2(collect.right() + 200.0, collect.center().y),
        -300.0,
    );
    assert!(
        (harness.get_by_label(COLLECT).rect().top() - collect.top()).abs() < 0.5,
        "the page scrolled under a report that fills it"
    );

    let first = harness.get_by_label("kernel: line 0").rect();
    wheel_at(&mut harness, first.center(), -300.0);
    assert!(
        harness
            .query_by_label("kernel: line 0")
            .is_none_or(|line| line.rect().top() < first.top()),
        "the report did not scroll"
    );
    assert!((harness.get_by_label(COLLECT).rect().top() - collect.top()).abs() < 0.5);
}

/// A page that fills the window keeps between its report and the bottom
/// edge the gap its cards keep between them.
#[test]
fn a_long_report_runs_down_to_a_card_gap_above_the_bottom() {
    let harness = page(long_report());
    let tokens = toolbox_gui_kit::tokens::current(&harness.ctx);

    // The report's card is the largest card the page paints.
    let card = toolbox_gui_kit::testing::filled_rects(&harness, tokens.card)
        .into_iter()
        .max_by(|one, other| one.area().total_cmp(&other.area()))
        .expect("the report's card is painted");

    // kittest shows the page in a default central panel, whose margin the
    // app's window does not have.
    let panel = egui::Frame::central_panel(&harness.ctx.global_style()).inner_margin;
    let bottom = harness.ctx.content_rect().bottom() - f32::from(panel.bottom);
    let gap = tokens.sizes.card_gap;

    assert!(
        (bottom - card.bottom() - gap).abs() < 0.5,
        "the report's card ends {} above the bottom",
        bottom - card.bottom()
    );
}

fn starts_at_its_top(harness: &Shown) -> bool {
    harness.query_by_label("kernel: line 0").is_some()
}

fn scroll_down(harness: &mut Shown) {
    let first = harness.get_by_label("kernel: line 0").rect();
    wheel_at(harness, first.center(), -1200.0);
}

fn scrolled() -> Shown {
    let mut harness = page(long_report());
    scroll_down(&mut harness);
    assert!(!starts_at_its_top(&harness), "the report did not scroll");
    harness
}

#[test]
fn a_new_search_opens_at_its_first_hit_and_the_whole_report_at_its_top() {
    let mut harness = scrolled();

    "line".clone_into(&mut harness.state_mut().page.query);
    harness.run();
    assert!(starts_at_its_top(&harness), "the hits");

    scroll_down(&mut harness);
    assert!(!starts_at_its_top(&harness), "the hits did not scroll");
    harness.state_mut().page.query.clear();
    harness.run();
    assert!(starts_at_its_top(&harness), "the whole report");
}

/// A space at the end of a search finds the same lines.
#[test]
fn the_same_report_and_search_keep_their_place() {
    let mut harness = scrolled();
    harness.set_size(egui::vec2(900.0, 700.0));
    harness.run();
    assert!(!starts_at_its_top(&harness), "another width");

    " ".clone_into(&mut harness.state_mut().page.query);
    harness.run();
    assert!(!starts_at_its_top(&harness), "a space alone");
}
