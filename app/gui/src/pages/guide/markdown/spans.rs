use egui::accesskit::Role;
use egui::epaint::TextShape;
use egui::{
    CursorIcon, FontFamily, FontId, Label, RichText, Sense, Stroke, TextStyle, Ui, WidgetInfo,
};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{self, BODY, Weight};
use toolbox_guide::Span;

use super::Reader;

/// The height of a line of running text, against its font's size. Long
/// text reads easier with more room than a control's label has.
pub(super) const LEADING: f32 = 1.5;

pub(super) fn show(ui: &mut Ui, spans: &[Span], weight: Weight, reader: &mut Reader<'_>) {
    ui.scope(|ui| {
        // A wrapped row starts as tall as a control, which would push the
        // first line away from the second. The row takes its height from
        // the ui it starts in.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for span in spans {
                one(ui, span, weight, reader);
            }
        });
    });
}

fn one(ui: &mut Ui, span: &Span, weight: Weight, reader: &mut Reader<'_>) {
    let tokens = ui.tokens();

    // The pages name the app's ⋮ buttons. Inter has no U+22EE, the
    // monospace font does.
    let font = if span.text == "⋮" {
        FontId {
            family: FontFamily::Monospace,
            ..fonts::font(ui.style(), weight, BODY)
        }
    } else if span.style.code {
        let size = TextStyle::Monospace.resolve(ui.style()).size;
        FontId::new(size, FontFamily::Monospace)
    } else if span.style.strong {
        fonts::font(ui.style(), Weight::SemiBold, BODY)
    } else {
        fonts::font(ui.style(), weight, BODY)
    };

    let colour = if span.link.is_some() {
        tokens.accent_text
    } else {
        tokens.text
    };

    let leading = font.size * LEADING;
    let mut text = RichText::new(&span.text)
        .font(font)
        .color(colour)
        .line_height(Some(leading));

    if span.style.emphasis {
        text = text.italics();
    }

    // A table's stripes would show a second fill around the chip.
    if span.style.code && !reader.in_table {
        text = text.background_color(tokens.field);
    }

    let Some(link) = &span.link else {
        ui.add(Label::new(text).wrap());
        return;
    };

    if flowing_link(ui, text) {
        reader.jump = Some(link.clone());
    }
}

/// A link that runs on over the lines of its paragraph, and whether it was
/// clicked. egui's own makes each line a widget and names the first only.
/// Here the first line is the link, the others just take clicks for it.
fn flowing_link(ui: &mut Ui, text: RichText) -> bool {
    let (at, galley, label) = Label::new(text).sense(Sense::hover()).layout_in_ui(ui);

    let mut link = label.clone();
    for (row, placed) in galley.rows.iter().enumerate() {
        let area = placed.rect_without_leading_space().translate(at.to_vec2());
        let id = label.id.with(row);
        if row == 0 {
            link = ui.interact(area, id, Sense::click());
        } else {
            link |= ui.interact(area, id, Sense::CLICK);
        }
    }

    link.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), galley.text()));

    let colour = ui.visuals().hyperlink_color;
    let underline = if link.hovered() || link.has_focus() {
        Stroke::new(ui.style().interact(&link).fg_stroke.width, colour)
    } else {
        Stroke::NONE
    };

    if ui.is_rect_visible(label.rect) {
        let words = TextShape::new(at, galley, colour).with_underline(underline);
        ui.painter().add(words);
    }

    link.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
