//! Key presses a test sends.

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
