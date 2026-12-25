//! The tags: a chip that takes no click, for a state beside a title or for
//! a parameter.

use egui::{Color32, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use super::super::text::cut;
use super::super::{line, rich};
use super::{CHIP_HEIGHT, CHIP_PADDING_X, ChipLook, Tone, paint_chip};
use crate::fonts::{BODY, SMALL, Weight};
use crate::tokens;

/// A tag a parameter stands on, as tall as a chip.
pub(in crate::widgets) const TAG_HEIGHT: f32 = CHIP_HEIGHT;
/// A tag that tells a state beside a title. It is lower than the title's
/// line, so it stays clear of the text below.
const STATE_HEIGHT: f32 = 20.0;
const TAG_PADDING_X: f32 = CHIP_PADDING_X;
pub(in crate::widgets) const TAG_SCALE: f32 = BODY;

const STATE: TagSize = TagSize {
    height: STATE_HEIGHT,
    scale: SMALL,
};

const PARAMETER: TagSize = TagSize {
    height: TAG_HEIGHT,
    scale: TAG_SCALE,
};

/// The share of the words' colour in the frame of a tag on a row, so it
/// shows on the hover fill too, where a neutral chip's frame fades.
const ROW_FRAME: f32 = 0.5;

/// How tall a tag is and how large its words are.
#[derive(Clone, Copy, Debug)]
struct TagSize {
    height: f32,
    scale: f32,
}

/// A Kirigami.Chip that takes no click. A tone other than Neutral marks
/// the chip as a checked one marks it, in the tone's colour. One wider than
/// a whole line is cut to it, with the text on hover.
pub fn tag(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let tokens = tokens::current(ui.ctx());
    let line = ui.max_rect().width();
    let ink = match tone {
        Tone::Neutral => tokens.secondary,
        Tone::Accent | Tone::Warning | Tone::Success | Tone::Error => tokens.text,
    };

    let response = painted_tag(ui, (text, line), ink, (tone.look(&tokens), STATE));

    whole_on_hover(ui, response, (text, line))
}

/// A neutral [`tag`] in the rest of its line, cut there with the whole text
/// on hover, so it never pushes what stands beside the line.
pub fn tag_in_line(ui: &mut Ui, text: &str) -> Response {
    tag_on_row(ui, text, false)
}

/// A [`tag_in_line`], or on a selected row, where the selection fill is
/// behind it, one whose words and frame take the selection text.
pub fn tag_on_row(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let room = ui.available_width();
    let response = if selected {
        let ink = tokens::current(ui.ctx()).selection_text;
        painted_tag(
            ui,
            (text, room),
            ink,
            (
                ChipLook {
                    fill: Color32::TRANSPARENT,
                    frame: ink,
                },
                STATE,
            ),
        )
    } else {
        let tokens = tokens::current(ui.ctx());
        let look = ChipLook {
            fill: Color32::TRANSPARENT,
            frame: tokens.secondary.gamma_multiply(ROW_FRAME),
        };

        painted_tag(ui, (text, room), tokens.secondary, (look, STATE))
    };

    whole_on_hover(ui, response, (text, room))
}

/// The whole `text` of a tag that `room` cut.
fn whole_on_hover(ui: &Ui, tag: Response, (text, room): (&str, f32)) -> Response {
    if tag_width(ui, text) > room {
        tag.on_hover_text(text)
    } else {
        tag
    }
}

/// A parameter's tag at most `room` wide, cut there.
pub(in crate::widgets) fn cut_tag(ui: &mut Ui, text: &str, room: f32) -> Response {
    let tokens = tokens::current(ui.ctx());
    painted_tag(
        ui,
        (text, room),
        tokens.text,
        (Tone::Neutral.look(&tokens), PARAMETER),
    )
}

/// How wide a [`tag`] of `text` is, for what stands before it on the line.
pub fn tag_width(ui: &Ui, text: &str) -> f32 {
    sized_width(ui, text, STATE)
}

/// How wide the tag of a parameter is, uncut.
pub(in crate::widgets) fn parameter_width(ui: &Ui, text: &str) -> f32 {
    sized_width(ui, text, PARAMETER)
}

fn sized_width(ui: &Ui, text: &str, size: TagSize) -> f32 {
    let words = line(ui, text, Weight::Regular, size.scale, Color32::PLACEHOLDER);
    TAG_PADDING_X.mul_add(2.0, words.size().x)
}

/// Where a tag's words start so they share the baseline of the small
/// words a status dot centres on `middle`. The tag's larger words
/// centred alone would sit lower.
fn words_top(ui: &Ui, middle: f32, scale: f32) -> f32 {
    let capital = |weight, size| {
        let galley = line(ui, "H", weight, size, Color32::PLACEHOLDER);
        (galley.size().y, galley.mesh_bounds.bottom())
    };

    let (beside_height, beside_baseline) = capital(Weight::Medium, SMALL);
    let (_, own_baseline) = capital(Weight::Regular, scale);
    middle - beside_height / 2.0 + beside_baseline - own_baseline
}

/// A tag with `text` in `ink`, at most `room` wide.
fn painted_tag(
    ui: &mut Ui,
    (text, room): (&str, f32),
    ink: Color32,
    (look, size): (ChipLook, TagSize),
) -> Response {
    let whole = sized_width(ui, text, size);
    let width = whole.min(room);

    // The pill sits on the line's middle, as a status dot's words do. On
    // a shorter line it takes only the line's height, since growing the
    // line would move the middle of what is already on it.
    let slot = size.height.min(ui.spacing().interact_size.y);
    let (id, taken) = ui.allocate_space(vec2(width, slot));
    let rect = Rect::from_center_size(taken.center(), vec2(width, size.height));

    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), text));

    if ui.is_rect_visible(rect) {
        let galley = if width < whole {
            let words = rich(ui, text, Weight::Regular, size.scale, ink);
            cut(ui, words, TAG_PADDING_X.mul_add(-2.0, width))
        } else {
            line(ui, text, Weight::Regular, size.scale, ink)
        };

        paint_chip(ui, rect, look);
        let left = rect.center().x - galley.size().x / 2.0;
        let position = pos2(left, words_top(ui, rect.center().y, size.scale));
        ui.painter().galley(position, galley, ink);
    }

    response
}
