//! A page that hides the queue takes no command that acts on it, as nothing
//! there shows what the command would do.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::App;

use super::{JAVA, app, succeeding_script, wait_for};
use crate::common::{button, palette, press_ctrl};

const PALETTE_APPLY: &str = "Apply Changes";
const PALETTE_REVIEW: &str = "Review Changes";

fn palette_offers(harness: &mut Harness<'static, App>, command: &str) -> bool {
    palette(harness, command);
    let offered = harness
        .query_all_by_label_contains(command)
        .next()
        .is_some();

    harness.key_press(Key::Escape);
    harness.run();
    offered
}

fn menu_offers_review(harness: &mut Harness<'static, App>) -> bool {
    button(harness, "Menu").click();
    harness.run();
    let review = harness.get_by_label("Review and Apply…");
    let offered = !review.accesskit_node().is_disabled();
    harness.key_press(Key::Escape);
    harness.run();
    offered
}

#[test]
fn on_the_setup_assistant_no_command_applies_or_reviews_the_queue() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    assert!(palette_offers(&mut harness, PALETTE_APPLY));
    assert!(palette_offers(&mut harness, PALETTE_REVIEW));
    assert!(menu_offers_review(&mut harness));
    open_page(&mut harness, "Setup Assistant");

    press_ctrl(&mut harness, Key::Enter);
    assert!(harness.query_by_label("Console output").is_none());
    assert!(!palette_offers(&mut harness, PALETTE_APPLY));
    assert!(!palette_offers(&mut harness, PALETTE_REVIEW));
    assert!(!menu_offers_review(&mut harness));

    open_page(&mut harness, "Home");
    press_ctrl(&mut harness, Key::Enter);
    wait_for(&mut harness, "All changes applied");
}

fn open_page(harness: &mut Harness<'static, App>, name: &str) {
    harness.get_by_role_and_label(Role::Tab, name).click();
    harness.run();
}
