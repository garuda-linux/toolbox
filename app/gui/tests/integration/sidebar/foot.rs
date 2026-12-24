use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::theme::SIDEBAR_WIDTH;
use toolbox_plan::protocol::Mode;
use toolbox_services::page::{Group, PageId};

use super::{app, entry_name, foot_top, sidebar_pages};
use crate::common::HEIGHT;

/// The app's own pages at the foot keep the list's right edge, which the
/// list's scroll strip sets, so their highlights do not overhang it.
#[test]
fn the_foot_entries_end_where_the_list_entries_do() {
    let mut harness = app(HEIGHT, Mode::Run);
    harness.run();

    let home = entry_name(&harness, PageId::Home);
    let settings = entry_name(&harness, PageId::Settings);
    let list = harness.get_by_role_and_label(Role::Tab, &home).rect();
    let foot = harness.get_by_role_and_label(Role::Tab, &settings).rect();

    assert!(
        (foot.right() - list.right()).abs() < 0.5,
        "the foot ends at {} and the list at {}",
        foot.right(),
        list.right()
    );
}

/// The painted entries of the list stop where the foot starts, also in a
/// window a tiling desktop makes far shorter than the app asks for.
#[test]
fn the_list_ends_above_the_foot_in_the_shortest_window() {
    for height in (200_u16..=480).step_by(20).map(f32::from) {
        let harness = app(height, Mode::DryRun);
        let foot = foot_top(&harness);
        let below: Vec<String> = sidebar_pages()
            .filter(|page| page.group() != Group::App)
            .map(|page| entry_name(&harness, page))
            .filter(|name| {
                harness.output().shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == name)
                        && shape.clip_rect.bottom() > foot + 0.5
                        && shape.clip_rect.right() <= SIDEBAR_WIDTH
                })
            })
            .collect();

        assert!(below.is_empty(), "{height} px tall: {below:?} past {foot}");
    }
}
