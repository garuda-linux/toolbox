//! egui lays tooltips out at one width, whatever the window's, and keeps
//! one up over a sheet or a dialog that came between the pointer and what
//! it is about.

#[cfg(test)]
mod tests;

use egui::{Context, Event, LayerId, Memory, Order, Plugin, Pos2, RawInput, Tooltip, Ui};

/// egui's own width.
const WIDEST: f32 = 500.0;

#[derive(Debug)]
struct WithinWindow;

impl Plugin for WithinWindow {
    fn debug_name(&self) -> &'static str {
        "toolbox_gui_kit::tooltip"
    }

    /// egui moves a tooltip that crosses the window's edge back inside, but
    /// cannot help one wider than the window.
    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let style = ctx.global_style();
        let stroke = style.visuals.window_stroke.width;
        let around = 2.0_f32.mul_add(stroke, style.spacing.menu_margin.sum().x);
        let width = (ctx.content_rect().width() - around).clamp(0.0, WIDEST);
        if (style.spacing.tooltip_width - width).abs() > f32::EPSILON {
            ctx.all_styles_mut(|both| both.spacing.tooltip_width = width);
        }
    }
}

/// Takes the pointer out of the window for one frame when another layer
/// comes under it while a tooltip shows. That closes the tooltip, and egui
/// opens one again only for what the pointer is on.
#[derive(Debug, Default)]
struct Covered {
    under: Option<Under>,
    back: Option<Pos2>,
}

/// The layer the pointer is on, and the dialog above all others.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Under {
    layer: Option<LayerId>,
    dialog: Option<LayerId>,
}

impl Under {
    fn at(ctx: &Context, pos: Pos2) -> Self {
        Self {
            layer: ctx.layer_id_at(pos),
            dialog: ctx.memory(Memory::top_modal_layer),
        }
    }

    fn on_a_tooltip(self) -> bool {
        self.layer
            .is_some_and(|layer| layer.order == Order::Tooltip)
    }
}

impl Plugin for Covered {
    fn debug_name(&self) -> &'static str {
        "toolbox_gui_kit::tooltip::covered"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if let Some(pos) = self.back.take() {
            input.events.insert(0, Event::PointerMoved(pos));
            return;
        }

        let Some(pos) = ctx.input(|before| before.pointer.hover_pos()) else {
            return;
        };

        let under = Under::at(ctx, pos);
        let changed = self.under.replace(under).is_some_and(|last| last != under);
        let shows = Tooltip::seconds_since_last_tooltip(ctx) <= 0.0;
        if changed && shows && !under.on_a_tooltip() {
            let moved = input.events.iter().rev().find_map(|event| {
                let Event::PointerMoved(to) = event else {
                    return None;
                };

                Some(*to)
            });

            input.events.push(Event::PointerGone);
            self.back = Some(moved.unwrap_or(pos));
        }
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        if self.back.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

pub fn install(ctx: &Context) {
    ctx.add_plugin(WithinWindow);
    ctx.add_plugin(Covered::default());
}
