//! What slides and what jumps: the pointer's changes move, a shortcut's
//! land at once.

use core::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Pos2, Tooltip};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui::{App, Setup};
use toolbox_gui_kit::theme;

use crate::common::{HEIGHT, drag, open_console, palette, pane, window};

/// About the sheet's height when first opened.
const SHEET: f32 = 300.0;
/// The collapsed sidebar's width, its margins included.
const COLLAPSED: f32 = toolbox_gui::testing::COLLAPSED_SIDEBAR;

/// The app at sixty frames a second with egui's own motion on, which the
/// harness turns off.
fn app() -> Harness<'static, App> {
    let mut harness = window(HEIGHT)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(120)
        .build_eframe(|cc| App::new(cc, Setup::default()));

    harness.ctx.all_styles_mut(|style| {
        style.animation_time = theme::ANIMATION_TIME;
    });
    harness.run();
    harness
}

fn a_moment(harness: &mut Harness<'static, App>) {
    for _ in 0..3_u8 {
        harness.step();
    }
}

/// Frames as eframe draws them. Both passes of a frame have one time, and
/// another frame comes only for a request of the last pass, not for one from
/// a pass that was thrown away.
fn frames_asked_for(harness: &mut Harness<'static, App>) {
    let passes = Arc::new(AtomicU64::new(0));
    let asked = Arc::clone(&passes);
    harness.ctx.set_request_repaint_callback(move |info| {
        if info.delay.is_zero() {
            asked.store(info.current_cumulative_pass_nr + 1, Ordering::Relaxed);
        }
    });

    loop {
        let before = harness.ctx.input(|input| input.time);
        harness.input_mut().time = Some(before + 1.0_f64 / 60.0_f64);
        harness.step();

        if passes.load(Ordering::Relaxed) < harness.ctx.cumulative_pass_nr() {
            break;
        }
    }

    harness.input_mut().time = None;
}

fn assert_open_in_place(harness: &Harness<'static, App>) {
    let open = pane(harness, "Console").expect("open");
    assert!(open.height() >= SHEET, "{open:?}");
    assert!(open.bottom() <= HEIGHT + 0.5, "in place: {open:?}");
}

#[test]
fn home_shows_after_a_click_with_the_pointer_still() {
    let mut harness = app();
    harness
        .get_by_role_and_label(Role::Tab, "Maintenance")
        .click();
    harness.run();

    // The pointer rests on the entry first, or its hover fades ask for the
    // frames the page needs.
    harness.get_by_role_and_label(Role::Tab, "Home").hover();
    harness.run_steps(60);

    harness.get_by_role_and_label(Role::Tab, "Home").click();
    frames_asked_for(&mut harness);
    let shown = first_link(&harness);

    harness.run_steps(60);
    let rest = first_link(&harness);
    assert!((shown - rest).abs() < 0.5, "stopped at {shown}, not {rest}");
}

/// The top of Home's highest link, which rises with the page.
fn first_link(harness: &Harness<'static, App>) -> f32 {
    harness
        .query_all_by_role(Role::Link)
        .map(|link| link.rect().top())
        .reduce(f32::min)
        .expect("a link on Home")
}

#[test]
fn ctrl_j_opens_and_closes_the_console_at_once() {
    let mut harness = app();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    a_moment(&mut harness);
    assert_open_in_place(&harness);

    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    a_moment(&mut harness);
    assert!(pane(&harness, "Console").is_none());
}

#[test]
fn a_click_slides_the_console_away() {
    let mut harness = app();
    let open = open_console(&mut harness);

    harness
        .get_by_role_and_label(Role::Button, "Hide the Console")
        .click();
    a_moment(&mut harness);

    // It leaves slowly at first, so a few frames in it has only begun.
    let sliding = pane(&harness, "Console").expect("still sliding");
    assert!(sliding.top() > open.top(), "{sliding:?} {open:?}");

    harness.run();
    assert!(pane(&harness, "Console").is_none());
}

#[test]
fn with_less_motion_a_click_closes_the_console_at_once() {
    let mut harness = app();
    theme::set_reduced_motion(&harness.ctx, true);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Hide the Console")
        .click();
    a_moment(&mut harness);

    assert!(pane(&harness, "Console").is_none());
}

#[test]
fn ctrl_b_collapses_the_sidebar_at_once() {
    let mut harness = app();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::B);
    a_moment(&mut harness);

    let sidebar = pane(&harness, "Pages").expect("sidebar");
    assert!(sidebar.width() <= COLLAPSED + 0.5, "{sidebar:?}");
}

#[test]
fn a_click_slides_the_sidebar_shut() {
    let mut harness = app();

    harness
        .get_by_role_and_label(Role::Button, "Collapse sidebar")
        .click();
    a_moment(&mut harness);
    let sliding = pane(&harness, "Pages").expect("sidebar");
    assert!(sliding.width() > COLLAPSED + 0.5, "{sliding:?}");

    harness.run();
    let shut = pane(&harness, "Pages").expect("sidebar");
    assert!(shut.width() <= COLLAPSED + 0.5, "{shut:?}");
}

/// How far the Console is out, from its top against `open`, its top when
/// fully out. None once it is gone.
fn sheet_out(harness: &Harness<'static, App>, open: f32) -> Option<f32> {
    pane(harness, "Console").map(|rect| (HEIGHT - rect.top()) / (HEIGHT - open))
}

fn moving(harness: &mut Harness<'static, App>, open: f32) -> Vec<f32> {
    let mut shares = Vec::new();
    for _ in 0..60_u8 {
        harness.step();
        match sheet_out(harness, open) {
            Some(share) if share > 0.001 && share < 0.999 => shares.push(share),
            _ => {}
        }
    }

    shares
}

fn open_from_the_palette(harness: &mut Harness<'static, App>) {
    palette(harness, "console");

    // The row's name ends in its shortcut, and it is drawn over the page.
    harness
        .query_all_by_label_contains("Toggle Console")
        .last()
        .expect("the palette's row")
        .click();
}

#[test]
fn enter_in_the_palette_opens_the_console_at_once() {
    let mut harness = app();
    palette(&mut harness, "console");

    harness.key_press(Key::Enter);
    a_moment(&mut harness);

    assert_open_in_place(&harness);
}

fn open_top(harness: &mut Harness<'static, App>) -> f32 {
    let top = open_console(harness).top();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    harness.run();
    top
}

#[test]
fn the_console_slides_open_fast_first_and_ends_fully_out() {
    let mut harness = app();
    let top = open_top(&mut harness);

    open_from_the_palette(&mut harness);
    let shares = moving(&mut harness, top);

    assert!(shares.len() >= 3, "it moves: {shares:?}");
    let middle = shares[shares.len() / 2];
    assert!(middle > 0.6, "eases out: {shares:?}");
    let rest = sheet_out(&harness, top).expect("open");
    assert!((rest - 1.0).abs() < 0.01, "{rest}");
}

#[test]
fn the_console_slides_away_slow_first_and_ends_gone() {
    let mut harness = app();
    let top = open_console(&mut harness).top();

    harness
        .get_by_role_and_label(Role::Button, "Hide the Console")
        .click();
    let shares = moving(&mut harness, top);

    assert!(shares.len() >= 3, "it moves: {shares:?}");
    let middle = shares[shares.len() / 2];
    assert!(
        middle > 0.6,
        "eases in, above the straight line: {shares:?}"
    );
    assert!(pane(&harness, "Console").is_none());
}

#[test]
fn with_less_motion_the_console_opens_at_once() {
    let mut harness = app();
    theme::set_reduced_motion(&harness.ctx, true);

    open_from_the_palette(&mut harness);
    a_moment(&mut harness);

    assert_open_in_place(&harness);
}

#[test]
fn dragging_the_grip_down_closes_the_console() {
    let mut harness = app();
    let open = open_console(&mut harness);

    // The panel's edge lies above the sheet's top margin.
    let edge = Pos2::new(open.center().x, open.top() - 10.0);

    drag(&mut harness, edge, Pos2::new(edge.x, HEIGHT - 2.0));
    harness.run();
    assert!(pane(&harness, "Console").is_none(), "closed");

    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    harness.run();
    assert!(
        pane(&harness, "Console").is_some(),
        "the next Ctrl+J opens it"
    );
}

#[test]
fn the_console_opens_again_at_the_height_it_was_dragged_to() {
    let mut harness = app();
    let open = open_console(&mut harness);
    let edge = Pos2::new(open.center().x, open.top() - 10.0);

    drag(&mut harness, edge, Pos2::new(edge.x, edge.y - 100.0));
    harness.run();
    let taller = pane(&harness, "Console").expect("open").top();
    assert!(taller < open.top() - 50.0, "{taller} {open:?}");

    harness
        .get_by_role_and_label(Role::Button, "Hide the Console")
        .click();
    harness.run();
    open_from_the_palette(&mut harness);
    let shares = moving(&mut harness, taller);

    // It slides to the dragged height, not to a guess it jumps from.
    let last = shares.last().copied().unwrap_or_default();
    assert!(last > 0.95, "{shares:?}");
    let again = pane(&harness, "Console").expect("open").top();
    assert!((again - taller).abs() < 1.0, "{again} {taller}");
}

#[test]
fn a_tooltip_leaves_as_ctrl_j_opens_the_console_over_its_row() {
    let mut fixture = crate::configs::configs();
    let harness = fixture.harness();
    let tooltip_shows = |ctx: &egui::Context| Tooltip::seconds_since_last_tooltip(ctx) <= 0.0;

    let row = harness.query_all_by_label("Hostname").last();
    row.expect("a row").hover();
    harness.run_steps(8);
    assert!(tooltip_shows(&harness.ctx), "no tooltip to begin with");

    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    frames_asked_for(harness);
    assert!(pane(harness, "Console").is_some());
    assert!(
        !tooltip_shows(&harness.ctx),
        "the tooltip stays on the Console"
    );
}
