//! Key presses a test sends.

use egui_kittest::kittest::Queryable as _;

/// How many keys a test presses to reach a widget before it gives up.
const REACH_LIMIT: usize = 60;

/// Puts presses of all `keys` in one frame and draws it, as a frame that
/// took long collects them.
pub fn keys_in_one_frame<State>(
    harness: &mut egui_kittest::Harness<'_, State>,
    keys: &[egui::Key],
) {
    for &key in keys {
        harness.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }

    harness.run();
}

/// Presses Tab until a widget of `role` holds the focus, and tells whether
/// one did within the presses. A list takes one Tab stop, so this is how a
/// keyboard user gets into one.
pub fn tab_into<State>(
    harness: &mut egui_kittest::Harness<'_, State>,
    role: egui::accesskit::Role,
) -> bool {
    for _ in 0..REACH_LIMIT {
        let held = harness
            .query_all(egui_kittest::kittest::by().role(role))
            .any(|node| node.is_focused());

        if held {
            return true;
        }

        harness.key_press(egui::Key::Tab);
        harness.run();
    }

    false
}

/// Presses `key` until the widget `label` of `role` holds the focus, and
/// tells whether it did within the presses. The arrow keys move a list's
/// Tab stop to a row this way.
pub fn press_until<State>(
    harness: &mut egui_kittest::Harness<'_, State>,
    key: egui::Key,
    role: egui::accesskit::Role,
    label: &str,
) -> bool {
    for _ in 0..REACH_LIMIT {
        if harness.get_by_role_and_label(role, label).is_focused() {
            return true;
        }

        harness.key_press(key);
        harness.run();
    }

    false
}
