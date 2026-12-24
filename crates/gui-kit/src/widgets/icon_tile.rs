//! A row's or a status's icon, drawn plain: a colour icon in its own
//! colours, a glyph in the text colour, on no tile as KDE draws them.

use egui::{Color32, Image, Pos2, Rect, Ui, vec2};

use crate::icons::{Icon, theme_in_use};
use crate::tokens;

/// Kirigami's smallMedium icon, the edge of a row's and a status's icon in
/// points. The desktop's icon sizes do not follow the body font.
pub const ICON_EDGE: f32 = 22.0;

pub fn paint_icon(ui: &Ui, centre: Pos2, icon: Icon) {
    let tint = tokens::current(ui.ctx()).text;
    let theme = theme_in_use(ui.ctx());
    paint_image(ui, centre, icon.image(ui.ctx(), theme.as_deref(), tint));
}

/// [`paint_icon`] on the fill of a marked row, whose text is `ink`.
pub fn paint_marked_icon(ui: &Ui, centre: Pos2, icon: Icon, ink: Color32) {
    let theme = theme_in_use(ui.ctx());
    paint_image(
        ui,
        centre,
        icon.marked_image(ui.ctx(), theme.as_deref(), ink),
    );
}

fn paint_image(ui: &Ui, centre: Pos2, image: Image<'_>) {
    let size = vec2(ICON_EDGE, ICON_EDGE);
    image
        .fit_to_exact_size(size)
        .paint_at(ui, Rect::from_center_size(centre, size));
}
