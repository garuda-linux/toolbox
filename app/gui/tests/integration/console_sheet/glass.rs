//! The Console sheet under the glass: with the desktop blur on, the sheet
//! draws no fill of its own. Over the live blur the page under it is cut
//! out. Without that blur the sheet veils the page with the glass layer, as
//! the page header does. Either way the page's words never show bare.

use egui::{Color32, Pos2, Shape, vec2};
use egui_kittest::{Harness, HarnessBuilder};
use toolbox_gui::{App, Setup};
use toolbox_gui_kit::{frost, tokens};

use super::HEIGHT;
use crate::common::{WIDTH, launch_with, open_console, window};

fn glass_app(builder: HarnessBuilder<App>) -> Harness<'static, App> {
    launch_with(
        builder.with_max_steps(120),
        Setup::default(),
        |setup, ctx| {
            toolbox_gui_kit::theme::set_translucent(ctx, true);
            setup
        },
    )
}

/// Whether a `fill` covers `point` with a rect narrower than the window,
/// so the window's own panel fill does not count.
fn veiled_at(harness: &Harness<'static, App>, fill: Color32, point: Pos2) -> bool {
    toolbox_gui_kit::testing::filled_rects(harness, fill)
        .into_iter()
        .any(|rect| rect.width() < WIDTH && rect.contains(point))
}

fn clears(shape: &Shape, point: Pos2) -> bool {
    if let Shape::Vec(parts) = shape {
        return parts.iter().any(|part| clears(part, point));
    }

    matches!(shape, Shape::Clear(rect) if rect.contains(point))
}

#[test]
fn the_page_is_cut_out_under_the_sheets_live_blur() {
    let mut harness = glass_app(window(HEIGHT));
    let sheet = open_console(&mut harness);
    assert!(frost::live(&harness.ctx));

    assert!(
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| clears(&clipped.shape, sheet.center())),
        "the page stays under the sheet at {sheet:?}"
    );
}

#[test]
fn the_sheet_veils_the_page_when_no_live_blur_runs_under_it() {
    let builder = Harness::builder().with_size(vec2(WIDTH, HEIGHT));
    let mut harness = glass_app(builder);
    let sheet = open_console(&mut harness);
    assert!(!frost::live(&harness.ctx));

    let veil = tokens::current(&harness.ctx).window_glass;
    assert!(
        veiled_at(&harness, veil, sheet.center()),
        "no {veil:?} veil over the sheet at {sheet:?}"
    );
}
