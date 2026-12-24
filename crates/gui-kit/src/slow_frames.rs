//! Presses and drags that keep their target in a slow frame.
//!
//! egui looks for the widget under the pointer once a frame, at its last
//! position. A press and the moves after it that land in one frame would
//! start the drag of whatever lies where the pointer went by then: a drag
//! of the Console's grip would select text in the terminal below it. A
//! release in the frame of the moves would end the drag before egui starts
//! it.

#[cfg(test)]
mod tests;

use egui::{Context, Event, Plugin, RawInput, Ui, ViewportId};

/// Gives a press, the moves after it and the release a frame each. What is
/// left waits for the next frame.
#[derive(Debug, Default)]
struct OneAtATime {
    held: Vec<Event>,
}

impl Plugin for OneAtATime {
    fn debug_name(&self) -> &'static str {
        "toolbox_gui_kit::slow_frames"
    }

    fn input_hook(&mut self, _ctx: &Context, input: &mut RawInput) {
        if input.viewport_id != ViewportId::ROOT {
            return;
        }

        let arrived = core::mem::take(&mut input.events);
        input.events = core::mem::take(&mut self.held);
        input.events.extend(arrived);
        if let Some(end) = cut(&input.events) {
            self.held = input.events.split_off(end);
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        if !self.held.is_empty() {
            ui.ctx().request_repaint();
        }
    }
}

pub fn install(ctx: &Context) {
    ctx.add_plugin(OneAtATime::default());
}

/// Where the frame ends: after a press the pointer moved on from, or before
/// a release it moved to or the press of the next click.
fn cut(events: &[Event]) -> Option<usize> {
    let mut pressed = None;
    let mut released = false;
    let mut moved = false;
    for (index, event) in events.iter().enumerate() {
        match (event, pressed) {
            (Event::PointerMoved(_), Some(press)) => return Some(press),
            (Event::PointerMoved(_), None) => moved = true,
            (
                Event::PointerButton {
                    pos: _,
                    button: _,
                    pressed: down,
                    modifiers: _,
                },
                _,
            ) => {
                let ends = if *down {
                    released
                } else {
                    moved && pressed.is_none()
                };

                if ends {
                    return Some(index);
                }

                if *down {
                    pressed = Some(index.saturating_add(1));
                } else {
                    released = true;
                }
            }
            _ => {}
        }
    }

    None
}
