use egui::accesskit::Role;
use egui::{CornerRadius, Frame, Label, Margin, Sense, Stroke, Ui, WidgetInfo};
use toolbox_gui_kit::fonts::{self, BODY, SMALL, Weight};
use toolbox_gui_kit::theme::CARD_RADIUS;
use toolbox_gui_kit::widgets::{empty_state, focus_from_keyboard, highlighted, rich};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_guide::{Hit, Link};

use crate::i18n;
use crate::i18n::Arg;
use crate::pages::search_empty::echoed;

pub(super) fn show(ui: &mut Ui, hits: &[Hit<'_>], query: &str) -> Option<Link> {
    let ctx = ui.ctx().clone();
    if hits.is_empty() {
        let echo = echoed(query);
        let title = i18n::text_with(&ctx, "guide-no-hits", &[("search", Arg::from(&echo))]);
        let body = i18n::text(&ctx, "guide-no-hits-body");
        _ = empty_state(ui, icons::SYSTEM_SEARCH, &title, &body);
        return None;
    }

    let tokens = ui.tokens();
    let count = hits.len();
    let found = i18n::text_with(&ctx, "guide-hits", &[("count", Arg::from(count))]);
    ui.label(rich(ui, &found, Weight::Regular, SMALL, tokens.secondary));
    ui.add_space(tokens.sizes.tight_gap);

    let mut jump = None;
    for (at, hit) in hits.iter().enumerate() {
        ui.push_id(at, |ui| {
            if place(ui, hit, query) {
                jump = Some(Link::Page {
                    file: hit.page.file.clone(),
                    anchor: hit.section.map(|section| section.anchor.to_owned()),
                });
            }
        });
        ui.add_space(tokens.sizes.tight_gap);
    }

    jump
}

fn place(ui: &mut Ui, hit: &Hit<'_>, query: &str) -> bool {
    let tokens = ui.tokens();
    let title = hit.section.map_or_else(
        || hit.page.title.clone(),
        |section| format!("{} › {}", hit.page.title, section.text),
    );

    let shown = Frame::new()
        .fill(tokens.card_glass)
        .stroke(Stroke::new(1.0, tokens.card_edge))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let strong = fonts::font(ui.style(), Weight::SemiBold, BODY);
            let title = highlighted(ui, &title, query, strong, tokens.accent_text);
            ui.add(Label::new(title).wrap());
            let small = fonts::font(ui.style(), Weight::Regular, SMALL);
            let snippet = highlighted(ui, &hit.snippet, query, small, tokens.secondary);
            ui.add(Label::new(snippet).wrap());
        });

    let response = ui.interact(
        shown.response.rect,
        ui.scope_id().with("hit"),
        Sense::click(),
    );

    response.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), &title));
    let edge = if focus_from_keyboard(ui, &response) {
        Some(tokens.decoration_focus)
    } else if response.hovered() {
        Some(tokens.outline)
    } else {
        None
    };

    if let Some(edge) = edge {
        ui.painter().rect_stroke(
            shown.response.rect,
            CornerRadius::same(CARD_RADIUS),
            Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
    }

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
