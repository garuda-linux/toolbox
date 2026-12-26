//! egui takes each repeat of a held Enter or Space for another press. What
//! opens under the key would be answered before anybody has read it.

use std::sync::Arc;

use egui::{Context, Event, Id, Key};

/// The keys that press a focused button.
const PRESS_KEYS: [Key; 2] = [Key::Enter, Key::Space];

/// Drops the repeats of the press keys that are down now, until each was
/// released. For what opens, or takes the focus with egui's
/// `request_focus`. The kit's own focus handoffs do it themselves.
pub fn wait_for_release(ctx: &Context) {
    let down: Vec<Key> = ctx.input(|input| {
        PRESS_KEYS
            .into_iter()
            .filter(|key| input.key_down(*key))
            .collect()
    });

    if down.is_empty() {
        return;
    }

    let installed = ctx.data_mut(|data| {
        data.insert_temp(waiting_id(), down);

        core::mem::replace(data.get_temp_mut_or_default::<bool>(installed_id()), true)
    });

    if !installed {
        ctx.on_begin_pass("toolbox-held-keys", Arc::new(|ui| drop_repeats(ui.ctx())));
    }
}

fn drop_repeats(ctx: &Context) {
    let waiting = ctx.data(|data| data.get_temp::<Vec<Key>>(waiting_id()));
    let Some(mut waiting) = waiting.filter(|keys| !keys.is_empty()) else {
        return;
    };

    ctx.input_mut(|input| {
        input.events.retain(|event| {
            // The letter a held Space types comes after its key event.
            if let Event::Text(text) = event {
                return text != " " || !waiting.contains(&Key::Space);
            }
            let Event::Key {
                key,
                pressed,
                repeat,
                physical_key: _,
                modifiers: _,
            } = event
            else {
                return true;
            };

            let held = waiting.contains(key);
            if held && *pressed && *repeat {
                return false;
            }

            if held {
                waiting.retain(|waits| waits != key);
            }

            true
        });

        // A window that loses the focus releases its keys without an event.
        waiting.retain(|key| input.key_down(*key));
    });

    ctx.data_mut(|data| data.insert_temp(waiting_id(), waiting));
}

fn waiting_id() -> Id {
    Id::unique("toolbox_gui_kit::held::waiting")
}

fn installed_id() -> Id {
    Id::unique("toolbox_gui_kit::held::installed")
}
