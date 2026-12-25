use egui::{
    Align, Color32, CursorIcon, Frame, Layout, Margin, Response, Role, Sense, Shadow, Stroke, Ui,
    UiBuilder, WidgetInfo,
};

use super::card::{RIM, light_rim};
use super::focus::{focus_from_keyboard, ring_inside, tile_line};
use super::press::Pointer;
use crate::theme::CARD_RADIUS;
use crate::tokens;

const PICTURE_SHADOW: Shadow = Shadow {
    offset: [0, 2],
    blur: 12,
    spread: 0,
    color: Color32::TRANSPARENT,
};

#[derive(Clone, Copy, Debug)]
pub enum SurfaceLook {
    /// A card's fill and edge round the content. The fill answers the
    /// pointer and the keyboard.
    Tile { width: f32, padding: Margin },
    /// An outline and a soft shadow close round a picture, which hides any
    /// fill. They keep its edge in sight where it blends into the page.
    Picture,
}

/// A box with the page's own content that takes a click anywhere. Its focus
/// and the pointer show as a [`link_tile`](super::link_tile)'s do, but a
/// picture's focus is a ring, as a line at the foot of a tall one is out of
/// sight.
#[derive(Clone, Copy, Debug)]
pub struct ClickSurface<'a> {
    pub name: &'a str,
    pub role: Role,
    pub cursor: CursorIcon,
    pub look: SurfaceLook,
}

impl ClickSurface<'_> {
    pub fn show(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) -> Response {
        let tokens = tokens::current(ui.ctx());
        let sensed = UiBuilder::new().sense(Sense::click());
        let response = match self.look {
            SurfaceLook::Tile { width, padding } => {
                let column = sensed.layout(Layout::top_down(Align::Min));
                ui.scope_builder(column, |ui| {
                    let pointer = Pointer::of_keyboard(ui, &ui.response());
                    ui.set_width(width);
                    Frame::new()
                        .fill(pointer.fill(&tokens, tokens.card_glass))
                        .stroke(light_rim(tokens.card_edge))
                        .corner_radius(CARD_RADIUS)
                        .inner_margin(padding)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            body(ui);
                        });
                })
            }
            SurfaceLook::Picture => ui.scope_builder(sensed, |ui| {
                let shadow = Shadow {
                    color: tokens.shadow,
                    ..PICTURE_SHADOW
                };

                Frame::new()
                    .stroke(Stroke::new(RIM, tokens.outline))
                    .shadow(shadow)
                    .corner_radius(CARD_RADIUS)
                    .show(ui, body);
            }),
        }
        .response;

        if matches!(self.look, SurfaceLook::Picture) && focus_from_keyboard(ui, &response) {
            ring_inside(ui, response.rect, CARD_RADIUS, tokens.decoration_focus);
        } else {
            tile_line(ui, &response, response.rect);
        }

        response.widget_info(|| WidgetInfo::labeled(self.role, ui.is_enabled(), self.name));
        response.on_hover_cursor(self.cursor)
    }
}
