//! Input typed or clicked ahead. A slow frame hands over a shortcut or a
//! click together with what the user did right after it, before the page,
//! dialog or focus it brings is there. What follows waits for that.

#[cfg(test)]
mod tests;

use egui::{Context, Event, Id, Key, Plugin, PointerButton, RawInput, Ui};

#[derive(Debug, Default)]
struct Ahead {
    held: Vec<Event>,
    /// The last frame ended at a turn. A dialog that closes still holds the
    /// keyboard in the frame after it, so that one brings nothing.
    turned: bool,
    /// A frame can take several passes, and only its first brings input.
    frame: Option<u64>,
}

impl Plugin for Ahead {
    fn debug_name(&self) -> &'static str {
        "typed ahead"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let frame = ctx.cumulative_frame_nr();
        if self.frame.replace(frame) == Some(frame) {
            return;
        }

        let settling = ctx
            .data_mut(|data| data.remove_temp::<bool>(asked_id()))
            .is_some();

        self.pass(&mut input.events, settling);
    }

    /// A repaint asked for in the hook would count as this frame.
    fn on_end_pass(&mut self, ui: &mut Ui) {
        if !self.held.is_empty() {
            ui.ctx().request_repaint();
        }
    }
}

impl Ahead {
    /// Leaves in `events` what this frame may see.
    fn pass(&mut self, events: &mut Vec<Event>, settling: bool) {
        self.held.append(events);
        let waits = settling || core::mem::take(&mut self.turned);
        let end = if waits && self.held.iter().any(acts) {
            0
        } else {
            first_turn(&self.held)
        };

        let later = self.held.split_off(end);
        self.turned = end > 0 && !later.is_empty();
        *events = core::mem::replace(&mut self.held, later);
    }
}

pub fn install(ctx: &Context) {
    ctx.add_plugin(Ahead::default());
}

/// Holds the next frame's input back by one frame, as what this frame asked
/// for shows only then.
pub fn settle(ctx: &Context) {
    ctx.data_mut(|data| data.insert_temp(asked_id(), true));
}

/// Where the input ends that goes together: after the first event that may
/// change what the next one meets, if the user did more after it.
fn first_turn(events: &[Event]) -> usize {
    let turn = events.iter().position(turns).map(|at| at + 1);
    turn.filter(|&at| events.iter().skip(at).any(acts))
        .unwrap_or(events.len())
}

/// Whether `event` may open, close or focus something.
const fn turns(event: &Event) -> bool {
    if let Event::PointerButton {
        button: PointerButton::Primary,
        pressed: false,
        pos: _,
        modifiers: _,
    } = event
    {
        return true;
    }

    let Event::Key {
        key,
        pressed: true,
        modifiers,
        physical_key: _,
        repeat: _,
    } = event
    else {
        return false;
    };

    modifiers.command || modifiers.alt || opens(*key)
}

const fn opens(key: Key) -> bool {
    matches!(
        key,
        Key::Enter | Key::Escape | Key::Tab | Key::F1 | Key::F5 | Key::F10
    )
}

/// Whether the user did something with `event`, unlike letting go of a key
/// or moving the pointer.
const fn acts(event: &Event) -> bool {
    matches!(
        event,
        Event::Text(_)
            | Event::Paste(_)
            | Event::Key {
                pressed: true,
                key: _,
                physical_key: _,
                repeat: _,
                modifiers: _,
            }
            | Event::PointerButton {
                pressed: true,
                button: _,
                pos: _,
                modifiers: _,
            }
    )
}

fn asked_id() -> Id {
    Id::unique("toolbox_gui::ahead::settle")
}
