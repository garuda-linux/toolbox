//! One palette row: its tile, its name, and its detail or its shortcut
//! as keycaps. The marked row shows as selected.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{
    Atom, AtomExt as _, Atoms, Button, Color32, CornerRadius, Response, Stroke, StrokeKind, Ui,
    vec2,
};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::theme::SMALL_TILE_RADIUS;
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{
    ICON_EDGE, line, paint_icon, paint_letter_tile, paint_marked_icon, rich,
};

use super::found::{Look, Row};
use crate::pages::rows::found_picture;
use crate::pictures::Pictures;

/// The part of a row a long name may take from its detail.
const NAME_SHARE: f32 = 0.6;

const CAP_PADDING: f32 = 5.0;
const CAP_RADIUS: u8 = 4;

pub fn show(
    ui: &mut Ui,
    pictures: Option<&Pictures>,
    row: &Row,
    marked: bool,
    width: f32,
) -> Response {
    // The marked row's detail and keys take the colour of selected text.
    let selected = ui.visuals().selection.stroke.color;
    let colour = if marked {
        selected
    } else {
        ui.visuals().weak_text_color()
    };

    let picture = tile(row, marked.then_some(selected), pictures);
    let mut name = Atom::from(row.name.as_str());
    if !row.detail.is_empty() {
        name = name.atom_max_width(width * NAME_SHARE);
    }

    let mut button = Button::selectable(marked, (picture, name))
        .min_size(vec2(width, 0.0))
        .truncate();

    // egui joins the name and an empty detail with a space, which a
    // screen reader then reads out.
    if !row.detail.is_empty() {
        let detail = rich(ui, &row.detail, Weight::Plain, BODY, colour);
        button = button.right_text(detail.atom_shrink(true));
    }

    if let Some(shortcut) = &row.shortcut {
        button = button.right_text(keycaps(ui, shortcut, colour));
    }

    let response = ui.add(button);

    // An option of the field's list, not a button that stays pressed.
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::ListBoxOption);
        node.clear_toggled();
        node.set_selected(marked);
    });

    // The caps are painted, so the accessible name carries the shortcut.
    match &row.shortcut {
        Some(shortcut) => response.accessible_name(format!("{} {shortcut}", row.name)),
        None => response,
    }
}

/// `marked` is the text colour of the marked row.
fn tile<'row>(
    row: &'row Row,
    marked: Option<Color32>,
    pictures: Option<&'row Pictures>,
) -> Atom<'row> {
    let edge = ICON_EDGE;
    let size = vec2(edge, edge);
    match &row.look {
        Look::Glyph(glyph) => {
            let icon = glyph.for_row();
            Atom::paint(size, move |painting, args| {
                let centre = args.rect.center();
                match marked {
                    Some(ink) => paint_marked_icon(painting, centre, icon, ink),
                    None => paint_icon(painting, centre, icon),
                }
            })
        }
        Look::App { package, hue } => Atom::paint(size, move |painting, args| {
            if !found_picture(painting, pictures, package.as_ref(), args.rect) {
                paint_letter_tile(painting, args.rect, SMALL_TILE_RADIUS, &row.name, hue);
            }
        }),
    }
}

/// One cap per key of `shortcut`, as the platform writes it ("Ctrl+K").
fn keycaps<'row>(ui: &Ui, shortcut: &str, ink: Color32) -> Atoms<'row> {
    let edge = Stroke::new(1.0, tokens::current(ui.ctx()).outline);
    let mut caps = Atoms::default();
    for key in shortcut.split('+').filter(|key| !key.is_empty()) {
        let galley = line(ui, key, Weight::Plain, SMALL, ink);
        let room = galley.size() + vec2(CAP_PADDING * 2.0, CAP_PADDING);
        let size = vec2(room.x.max(room.y), room.y);
        caps.push_right(Atom::paint(size, move |painting, args| {
            let painter = painting.painter();
            painter.rect_stroke(
                args.rect,
                CornerRadius::same(CAP_RADIUS),
                edge,
                StrokeKind::Inside,
            );
            let at = args.rect.center() - galley.size() / 2.0;
            painter.galley(at, Arc::clone(&galley), ink);
        }));
    }

    caps
}
