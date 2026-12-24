use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::sideways_handles;

use super::{page, plain_report, report};

#[test]
fn the_search_keeps_only_the_lines_that_hold_it() {
    let mut harness = page(report());

    harness.get_by_label("Search the report").click();
    harness.run();
    harness.get_by_label("Search the report").type_text("OOPS");
    harness.run();

    assert!(harness.query_by_label("kernel: oops").is_some());
    assert!(harness.query_by_label("kernel: hello").is_none());
}

#[test]
fn a_long_line_wraps_into_rows_that_fit_and_nothing_scrolls_sideways() {
    let harness = page(plain_report(format!("kernel: {}end\n", "x".repeat(400))));
    let report = harness.get_by_role(egui::accesskit::Role::Document).rect();
    let rows: Vec<egui::Rect> = harness
        .query_all_by_label_contains("xxxx")
        .map(|row| row.rect())
        .collect();

    assert!(rows.len() > 1, "the line did not wrap");
    assert!(
        rows.iter().all(|row| row.right() <= report.right()),
        "a wrapped row runs past the report's edge {}: {rows:?}",
        report.right()
    );
}

#[test]
fn the_rows_fold_while_a_report_shows_and_unfold_on_request() {
    let mut harness = page(report());
    assert!(harness.query_by_label("Collect Full report").is_none());

    harness.get_by_label("Collect Another Report").click();
    harness.run();

    assert!(harness.query_by_label("Collect Full report").is_some());
}

#[test]
fn a_long_report_leaves_its_scroll_bar_free_at_every_width() {
    let line = format!("kernel: {}\n", "x".repeat(400));
    for width in (700_u16..=760).step_by(3).map(f32::from) {
        let mut harness = page(plain_report(line.repeat(100)));
        harness.set_size(egui::vec2(width, 768.0));
        harness.run();

        assert_eq!(sideways_handles(&harness), [], "{width} px");
    }
}
