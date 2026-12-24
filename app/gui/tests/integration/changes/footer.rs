//! The footer under the page, as KDE's footer toolbar: the whole page
//! width at the page's bottom, the text at the left, the buttons at the
//! right and the padding of `KCMUtils` footer.

use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable as _;
use toolbox_gui::Setup;
use toolbox_gui_kit::tokens;
use toolbox_services::apply::{ApplyHandle, PlanId, Report};
use toolbox_services::waking::Wake;

use super::{app_with, bar_rect, footer_id, queued};
use crate::common::{installing, launch, pane, press_where_it_lies};

/// Darkly's push button at the test font, its text plus 18 px.
const PUSH_HEIGHT: f32 = 34.0;

/// `KCMUtils` footer padding (`margins`, Breeze's `Layout_ChildMarginWidth`),
/// on every side of the buttons.
const KCM_MARGIN: f32 = 6.0;

/// The page body's side margin, which the footer's row lines up with.
const PAGE_SIDE: f32 = 18.0;

/// The margins above and below the buttons together.
const KCM_MARGINS: f32 = KCM_MARGIN + KCM_MARGIN;

/// A button's frame and its shadow reach a pixel or two past its rect.
const EDGE_SLACK: f32 = 2.0;

#[test]
fn the_footer_spans_the_page_at_its_bottom() {
    let harness = app_with(&["firefox"]);
    let page = pane(&harness, "Page").expect("the page");
    let bar = bar_rect(&harness);

    assert!(
        (bar.left() - page.left()).abs() < 0.5 && (bar.right() - page.right()).abs() < 0.5,
        "the footer {bar:?} is not as wide as the page {page:?}"
    );
    assert!(
        (bar.top() - page.bottom()).abs() < 0.5,
        "the footer {bar:?} does not start where the page {page:?} ends"
    );
}

#[test]
fn the_footer_is_as_tall_as_kcm_draws_it() {
    let harness = app_with(&["firefox"]);
    let sizes = tokens::current(&harness.ctx).sizes;
    let bar = bar_rect(&harness);
    let apply = harness.get_by_role_and_label(Role::Button, "Apply").rect();

    assert!(
        (bar.height() - sizes.changes_chrome - apply.height()).abs() < 0.5,
        "the footer is {} tall",
        bar.height()
    );
    assert!(
        (apply.height() - PUSH_HEIGHT).abs() < 0.5,
        "Apply is {} tall",
        apply.height()
    );
    assert!(
        (bar.height() - (1.0 + KCM_MARGINS + PUSH_HEIGHT)).abs() < 0.5,
        "one separator, the margins and the button make {} px",
        bar.height()
    );
}

#[test]
fn the_text_is_at_the_left_and_the_buttons_at_the_right() {
    let harness = app_with(&["firefox", "vlc"]);
    let bar = bar_rect(&harness);
    let text = harness.get_by_label("2 changes queued").rect();
    let review = harness.get_by_role_and_label(Role::Button, "Review").rect();
    let apply = harness.get_by_role_and_label(Role::Button, "Apply").rect();

    assert!(
        (text.left() - bar.left() - PAGE_SIDE).abs() < EDGE_SLACK,
        "the text at {text:?} is not at the left of {bar:?}"
    );
    assert!(text.right() <= review.left(), "{text:?} over {review:?}");
    assert!(review.right() <= apply.left(), "{review:?} over {apply:?}");
    assert!(
        (bar.right() - apply.right() - PAGE_SIDE).abs() < EDGE_SLACK,
        "Apply at {apply:?} is not {PAGE_SIDE} from the right of {bar:?}"
    );
    assert!(
        (bar.bottom() - apply.bottom() - KCM_MARGIN).abs() < EDGE_SLACK,
        "Apply at {apply:?} is not {KCM_MARGIN} from the bottom of {bar:?}"
    );
}

#[test]
fn the_footer_opens_the_console_from_a_button_beside_the_count() {
    let mut harness = app_with(&["firefox"]);
    let opener = harness.get_by_role_and_label(Role::Button, "Show the Console");
    let count = harness.get_by_label("1 change queued").rect();

    assert!(opener.rect().left() >= count.right());
    assert!(harness.query_by_label("Hide the Console").is_none());

    opener.click();
    harness.run();

    assert!(harness.query_by_label("Hide the Console").is_some());
}

/// With no queue the footer has no area, so the page keeps its whole height
/// and no bar is drawn.
#[test]
fn an_empty_queue_has_no_footer_area() {
    let without = app_with(&[]);

    assert!(
        without
            .ctx
            .memory(|memory| memory.area_rect(footer_id()))
            .is_none()
    );
}

/// A switch at the page's bottom queues a change, and the footer comes in
/// over it. A second click there must not press what came in.
#[test]
fn a_footer_that_comes_in_under_the_pointer_takes_no_click_until_it_moves() {
    let mut harness = app_with(&["firefox"]);
    let at = harness.get_by_label("Review").rect().center();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    harness.run();
    assert!(harness.query_by_label("Hide the Console").is_some());
    harness.hover_at(at);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::J);
    harness.run();
    assert!(harness.query_by_label("Hide the Console").is_none());

    press_where_it_lies(&mut harness, at);
    assert!(
        harness.query_by_label("Queued Changes").is_none(),
        "the click pressed Review"
    );

    harness.hover_at(at + vec2(20.0, 0.0));
    harness.run();
    press_where_it_lies(&mut harness, at + vec2(20.0, 0.0));
    assert!(harness.query_by_label("Queued Changes").is_some());
}

/// The sidebar opened again in a narrow window leaves the footer less than
/// its count and its buttons take together, also while a plan runs and Show
/// stands before Apply.
#[test]
fn the_count_gives_way_to_apply_in_a_narrow_window() {
    for (language, runs) in [
        ("en-US", false),
        ("en-US", true),
        ("de-DE", false),
        ("de-DE", true),
    ] {
        for width in (480_u16..=700).step_by(20).map(f32::from) {
            let (reports, handle) = ApplyHandle::feeding(Wake::none());
            let mut harness = launch(Setup {
                apply: Some(handle),
                ..queued(installing(&["firefox", "vlc"]))
            });

            harness.set_size(vec2(width, 700.0));
            harness.run();
            if let Some(rail) = harness.query_by_label("Expand sidebar") {
                rail.click();
            }

            if runs {
                reports.send(Report::PlanStarted {
                    plan: PlanId::new(1),
                    steps: Vec::new(),
                });
            }

            toolbox_gui::i18n::set_language(&harness.ctx, &language.parse().unwrap());
            harness.run_steps(40);

            let text = |id| toolbox_gui::i18n::text(&harness.ctx, id);
            let show = text("changes-show-console");
            let show = harness.query_by_role_and_label(Role::Button, &show);
            assert!(show.is_some() || !runs, "the plan has begun");

            let apply = text("changes-apply");
            let apply = harness.get_by_role_and_label(Role::Button, &apply).rect();
            assert!(
                apply.right() <= width,
                "{language}, {width} px, runs {runs}: Apply ends at {apply:?}"
            );
        }
    }
}
